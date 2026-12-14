import { defineStore } from "pinia";
import { computed, ref } from "vue";
import type { GitCall } from "@/api";
import { api } from "@/api";
import { usePersisted } from "@/persisted";
import { useNoticesStore } from "./notices";
import { useReposStore } from "./repos";
import { useUiStore } from "./ui";

const windows = typeof navigator !== "undefined" && /Win/.test(navigator.platform);

/** Same folder, whatever the slashes, and whatever the case on Windows. */
export function samePath(a: string, b: string): boolean {
  const norm = (p: string) => {
    const s = p.replace(/\\/g, "/").replace(/\/+$/, "");
    return windows ? s.toLowerCase() : s;
  };
  return norm(a) === norm(b);
}

/** A call's key: folder, start, duration and arguments; two calls agreeing on all four are alike. */
export const callKey = (c: GitCall) => `${c.repo}\u0000${c.startedMs}\u0000${c.durationMs}\u0000${c.args}`;

/**
 * The Git log (M23): the git commands the backend ran this session, as it logged them (masked,
 * the last 1,000). The list is read again while the view is open; nothing is kept here that the
 * backend does not already have.
 */
export const useGitLogStore = defineStore("gitLog", () => {
  const calls = ref<GitCall[]>([]);
  const thisRepo = usePersisted<boolean>("git-log-this-repo", true);
  const changesOnly = usePersisted<boolean>("git-log-changes-only", false);
  const query = ref("");
  /** Calls whose output is unfolded. */
  const open = ref(new Set<string>());
  /** The call a failure link pointed to, marked and scrolled to once. */
  const focused = ref<string | null>(null);

  /** Read the list again; `quiet` keeps a failure out of the error bar (the error bar calls it). */
  async function load(quiet = false) {
    try {
      // The backend appends calls as they finish; the view orders them by when they started.
      calls.value = (await api.gitLog()).sort((a, b) => a.startedMs - b.startedMs);
    } catch (e) {
      if (!quiet) useNoticesStore().fail(e);
    }
  }

  /** Newest first, after the filters. */
  const shown = computed(() => {
    const repo = useReposStore().current?.path;
    const q = query.value.trim().toLowerCase();
    return calls.value
      .filter((c) => !thisRepo.value || !repo || samePath(c.repo, repo))
      .filter((c) => !changesOnly.value || c.changes || c.exitCode !== 0)
      .filter((c) => !q || c.args.toLowerCase().includes(q) || c.output.toLowerCase().includes(q))
      .reverse();
  });

  function toggle(c: GitCall) {
    const k = callKey(c);
    const next = new Set(open.value);
    if (!next.delete(k)) next.add(k);
    open.value = next;
  }

  /**
   * The git command behind an error shown at `at` (ms): the last command that changes something
   * and failed, ending within a few seconds before it. Reads are left out, since many of them fail
   * on purpose (`config --get` of an unset key); errors the app raises itself have none.
   */
  function failureAt(at: number): GitCall | null {
    const repo = useReposStore().current?.path;
    for (let i = calls.value.length - 1; i >= 0; i--) {
      const c = calls.value[i];
      const end = c.startedMs + c.durationMs;
      if (end > at + 1_000) continue;
      if (end < at - 5_000) return null;
      if (c.exitCode !== 0 && c.changes && (!repo || samePath(c.repo, repo))) return c;
    }
    return null;
  }

  /** Open the log on one call, unfolded, with the filters cleared so it shows. */
  function showCall(c: GitCall) {
    query.value = "";
    const repo = useReposStore().current?.path;
    if (repo && !samePath(c.repo, repo)) thisRepo.value = false;
    if (!c.changes) changesOnly.value = false;
    focused.value = callKey(c);
    open.value = new Set([...open.value, callKey(c)]);
    useUiStore().show("log");
  }

  return { calls, thisRepo, changesOnly, query, open, focused, shown, load, toggle, failureAt, showCall };
});
