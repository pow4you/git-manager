// How branches are ordered in the branch picker and the sidebar: favourites first, then by the
// chosen sort. Default branches start as favourites. Pure functions; the branches store holds
// the state.
import type { Branch, BranchInfo } from "./api";

export const SORT_MODES = ["recent", "committed", "name"] as const;
/** Recently used (checked out), recently committed, or by name. */
export type SortMode = (typeof SORT_MODES)[number];

/** What the user changed from the default favourites, by branch name (`main`, `origin/main`). */
export interface Favourites {
  starred: string[];
  unstarred: string[];
}

export const NO_FAVOURITES: Favourites = { starred: [], unstarred: [] };

/** Names that are favourites from the start wherever they exist, locally and on remotes. */
const DEFAULT_NAMES = ["main", "master", "develop"];

/** Whether a branch is one of the repository's default branches (starred from the start). */
export function isDefaultBranch(b: Branch, info: BranchInfo): boolean {
  if (b.kind === "remote") return b.name === info.defaultRemoteBranch || DEFAULT_NAMES.includes(b.branch);
  return b.branch === info.defaultBranch || DEFAULT_NAMES.includes(b.branch);
}

export function isFavourite(b: Branch, info: BranchInfo, fav: Favourites): boolean {
  if (fav.starred.includes(b.name)) return true;
  return isDefaultBranch(b, info) && !fav.unstarred.includes(b.name);
}

/** `fav` with the star of `b` flipped. Only differences from the defaults are kept. */
export function toggleFavourite(b: Branch, info: BranchInfo, fav: Favourites): Favourites {
  const on = !isFavourite(b, info, fav);
  const starred = fav.starred.filter((n) => n !== b.name);
  const unstarred = fav.unstarred.filter((n) => n !== b.name);
  const byDefault = isDefaultBranch(b, info);
  if (on && !byDefault) starred.push(b.name);
  if (!on && byDefault) unstarred.push(b.name);
  return { starred, unstarred };
}

const byName = (a: Branch, b: Branch) => a.name.localeCompare(b.name, undefined, { numeric: true, sensitivity: "base" });

/**
 * Orders branches: favourites first, then by `mode`. Recently used follows the checkout order in
 * `recent` (local branch names, newest first); branches never checked out follow by last commit.
 */
export function branchComparator(
  mode: SortMode,
  favourite: (b: Branch) => boolean,
  recent: readonly string[],
): (a: Branch, b: Branch) => number {
  const rank = new Map(recent.map((name, i) => [name, i]));
  const used = (b: Branch) => (b.kind === "local" ? rank.get(b.branch) ?? Infinity : Infinity);
  return (a, b) => {
    const fav = Number(favourite(b)) - Number(favourite(a));
    if (fav) return fav;
    if (mode === "name") return byName(a, b);
    if (mode === "recent") {
      const ua = used(a);
      const ub = used(b);
      if (ua !== ub) return ua < ub ? -1 : 1;
    }
    return b.lastCommit - a.lastCommit || byName(a, b);
  };
}

/** The checked-out branch, then the most recently checked-out local branches, `limit` in all. */
export function recentBranches(info: BranchInfo, limit = 5): Branch[] {
  const locals = new Map(info.branches.filter((b) => b.kind === "local").map((b) => [b.branch, b]));
  const names = [info.head, ...info.recent].filter((n): n is string => !!n && locals.has(n));
  return [...new Set(names)].slice(0, limit).map((n) => locals.get(n)!);
}
