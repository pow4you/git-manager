// The rows of the repository picker: each repository with its worktrees under it. A search also
// finds a repository by the name or branch of one of its worktrees, and then shows those only.
import type { LinkedWorktree, RepoDetails, RepoEntry } from "@/gateway/repositories";
import { fuzzyFind } from "@/fuzzy";

/** A worktree under its repository. */
export interface WorktreeEntry {
  worktree: LinkedWorktree;
  /** Positions of the letters of its name that the search matched. */
  positions: readonly number[];
}

export interface FoundRepo {
  repo: RepoEntry;
  positions: readonly number[];
  worktrees: WorktreeEntry[];
}

/** Git writes a folder with other slashes than Windows does. */
const folder = (path: string) => path.replace(/\\/g, "/").toLowerCase();

/** `sorted` in its order while nothing is typed, else the best matches first. */
export function findRepos(
  query: string,
  sorted: readonly RepoEntry[],
  details: Readonly<Record<string, RepoDetails | undefined>>,
  boost: (r: RepoEntry) => number,
): FoundRepo[] {
  // A worktree that is in the list as a repository of its own has its own row.
  const listed = new Set(sorted.map((r) => folder(r.path)));
  // Details kept by an older version have no worktrees.
  const linked = sorted.flatMap((repo) =>
    (details[repo.path]?.worktrees ?? []).filter((w) => !listed.has(folder(w.path))).map((worktree) => ({ repo, worktree })),
  );
  const names = fuzzyFind(query, sorted, { text: (r) => r.name, boost });
  const inside = fuzzyFind(query, linked, { text: (l) => `${l.worktree.name} ${l.worktree.branch ?? ""}`, boost: (l) => boost(l.repo) });

  const found = new Map<string, FoundRepo & { score: number }>();
  for (const m of names) found.set(m.item.path, { repo: m.item, positions: m.positions, worktrees: [], score: m.score });
  for (const m of inside) {
    const { repo, worktree } = m.item;
    const row = found.get(repo.path) ?? { repo, positions: [], worktrees: [], score: m.score };
    row.score = Math.max(row.score, m.score);
    row.worktrees.push({ worktree, positions: m.positions.filter((p) => p < worktree.name.length) });
    found.set(repo.path, row);
  }
  return [...found.values()].sort((a, b) => b.score - a.score).map(({ repo, positions, worktrees }) => ({ repo, positions, worktrees }));
}
