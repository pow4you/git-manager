import { defineStore } from "pinia";
import { ref } from "vue";
import type { GitCall } from "@/gateway/app";
import { usePersisted } from "@/persisted";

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
 * the last 1,000), and the view's filters and folds. Plain state; the app view-model reads the
 * list again while the view is open.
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

  return { calls, thisRepo, changesOnly, query, open, focused };
});
