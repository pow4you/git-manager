// Gateway: Worktrees.
import { invoke } from "@tauri-apps/api/core";

/** One worktree of the repository (`git worktree list`). */
export interface Worktree {
  path: string;
  /** The folder's name. */
  name: string;
  /** The checked-out branch; null when detached or bare. */
  branch: string | null;
  head: string | null;
  /** The repository's own folder; cannot be removed. */
  main: boolean;
  /** The worktree open in the app. */
  current: boolean;
  bare: boolean;
  /** Locked with `git worktree lock`: the reason, empty when none was given. */
  locked: string | null;
  /** The folder is gone. */
  missing: boolean;
  /** Uncommitted changes; null when the folder could not be read. */
  changes: number | null;
}

export const worktreesApi = {
  listWorktrees: (repo: string) => invoke<Worktree[]>("list_worktrees", { repo }),
  /** `git status` lines of a worktree, shown before removing it; ignored files last, as `!! path`. */
  worktreeChanges: (path: string) => invoke<string[]>("worktree_changes", { path }),
  worktreeDefaultPath: (repo: string, name: string) => invoke<string>("worktree_default_path", { repo, name }),
  addWorktree: (repo: string, path: string, start: string, newBranch: string | null) =>
    invoke<string>("add_worktree", { repo, path, start, newBranch }),
  /** `seen`: the changes the user was shown; removal stops if they differ now. */
  removeWorktree: (repo: string, path: string, force: boolean, seen: string[] = []) =>
    invoke<string>("remove_worktree", { repo, path, force, seen }),
  pruneWorktrees: (repo: string) => invoke<string>("prune_worktrees", { repo }),
};
