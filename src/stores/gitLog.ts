import { defineStore } from "pinia";
import { computed, ref } from "vue";
import type { GitCall } from "@/api";
import { api } from "@/api";
import { usePersisted } from "@/persisted";
import { useNoticesStore } from "./notices";
import { useReposStore } from "./repos";
import { useUiStore } from "./ui";

/** Same folder, whatever the slashes and case on Windows. */
const samePath = (a: string, b: string) => a.replace(/\\/g, "/").toLowerCase() === b.replace(/\\/g, "/").toLowerCase();

/** A call's key: when it started plus its arguments, unique enough within one session. */
export const callKey = (c: GitCall) => `${c.startedMs}:${c.args}`;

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

  async function load() {
    try {
      calls.value = await api.gitLog();
    } catch (e) {
      useNoticesStore().fail(e);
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
    for (let i = calls.value.length - 1; i >= 0; i--) {
      const c = calls.value[i];
      const end = c.startedMs + c.durationMs;
      if (end > at + 1_000) continue;
      if (end < at - 5_000) return null;
      if (c.exitCode !== 0 && c.changes) return c;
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
