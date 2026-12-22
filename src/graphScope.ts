// Which branches the graph leaves out (the history view-model's `scope`). A local branch and the
// one of the same name it follows on a remote are hidden and shown together: hiding one of the two
// would leave the commits where they are.
import type { Branch } from "@/gateway/branches";

/** What is known by one name: `feature`, with `origin/feature`. */
export interface HiddenBranch {
  /** The local name, or the remote's (`origin/x`) when only that is hidden. */
  name: string;
  refs: string[];
}

const pairs = (local: Branch, remote: Branch) =>
  local.kind === "local" && remote.kind === "remote" && local.upstream === remote.name && local.branch === remote.branch;

/** The full names of the refs that hiding or showing `b` is about; the checked-out branch is never one. */
export function refsOf(b: Branch, all: readonly Branch[]): string[] {
  return all.filter((x) => !x.isHead && (x.fullRef === b.fullRef || pairs(b, x) || pairs(x, b))).map((x) => x.fullRef);
}

/** The branches that are hidden now: those that exist and are not checked out. */
export function hiddenBranches(hidden: readonly string[], all: readonly Branch[]): HiddenBranch[] {
  const set = new Set(hidden);
  const left = all.filter((b) => set.has(b.fullRef) && !b.isHead);
  const locals = left.filter((b) => b.kind === "local");
  const remotes = left.filter((b) => b.kind === "remote" && !locals.some((l) => pairs(l, b)));
  return [...locals, ...remotes].map((b) => ({ name: b.name, refs: refsOf(b, left) })).sort((a, b) => a.name.localeCompare(b.name));
}
