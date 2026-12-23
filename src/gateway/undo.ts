// Gateway: Undo, redo and the Archive.
import { invoke } from "@tauri-apps/api/core";
import type { Graph } from "./history";

/** Something the Archive keeps: a deleted branch, a dropped stash, or detached work. */
export interface Archived {
  /** `remote`: a remote branch deleted from here. */
  kind: "branch" | "remote" | "stash" | "detached";
  /** Branch name (`origin/feat` for a remote one), the stash's message, or the short hash. */
  name: string;
  /** The hidden ref that keeps it. */
  refName: string;
  hash: string;
  subject: string;
  /** When it was archived, unix seconds. */
  time: number;
}

/** Where HEAD is; `branch` null when detached. */
export interface Head {
  branch: string | null;
  hash: string;
}

/** One moment on the timeline. */
export interface Point {
  id: string;
  /** Unix seconds. */
  time: number;
  /** What was done; empty when `kind` says it all. */
  label: string;
  /** `remote`: only remote branches or tags moved. `work`: only uncommitted changes. */
  kind: "start" | "app" | "outside" | "remote" | "work";
  head: Head;
  /** How many files had uncommitted changes. */
  files: number;
  /** Changed files that were too large to keep. */
  leftOut: string[];
  /** How many branches and tags moved. */
  moved: number;
  /** The one that moved, when it is one. */
  only: string | null;
  /** Undo takes this back next. */
  next: boolean;
  /** It was undone and can be redone. */
  undone: boolean;
}

export interface Timeline {
  /** Snapshots have the untracked files too. */
  untracked: boolean;
  /** Newest first. */
  points: Point[];
}

/** A local branch at a moment and now; null when it is not there. */
export interface BranchThen {
  name: string;
  then: string | null;
  now: string | null;
  /** The other worktree that has it checked out: it stays as it is. */
  elsewhere: string | null;
}

/** What the repository was like at a moment. */
export interface Then {
  id: string;
  head: Head;
  graph: Graph;
  /** The ones that are different now first. */
  branches: BranchThen[];
  /** How many tags are different now. */
  tags: number;
  /** Files with uncommitted changes. */
  files: string[];
  leftOut: string[];
  /** Everything is like that now. */
  same: boolean;
}

/** Commits that no branch has any more, by the newest of them; or a stash. */
export interface Lost {
  kind: "commit" | "stash";
  hash: string;
  subject: string;
  author: string;
  time: number;
  /** How many commits come back with it, itself included. */
  count: number;
  /** All of them have a newer version on a branch. */
  replaced: boolean;
}

export const undoApi = {
  undoLast: (repo: string) => invoke<string>("undo_last", { repo }),
  redoLast: (repo: string) => invoke<string>("redo_last", { repo }),
  /** The Archive, newest first; prunes entries older than `keepDays` (0 keeps them). */
  archiveList: (repo: string, keepDays: number) => invoke<Archived[]>("archive_list", { repo, keepDays }),
  archiveRestore: (repo: string, refName: string) => invoke<string>("archive_restore", { repo, refName }),
  archiveForget: (repo: string, refName: string) => invoke<string>("archive_forget", { repo, refName }),
  timelineList: (repo: string) => invoke<Timeline>("timeline_list", { repo }),
  timelineAt: (repo: string, id: string) => invoke<Then>("timeline_at", { repo, id }),
  /** Everything as it was: branches, tags, HEAD and files. */
  timelineRestore: (repo: string, id: string) => invoke<string>("timeline_restore", { repo, id }),
  timelineRestoreBranch: (repo: string, id: string, name: string) =>
    invoke<string>("timeline_restore_branch", { repo, id, name }),
  timelineRestoreWork: (repo: string, id: string) => invoke<string>("timeline_restore_work", { repo, id }),
  /** Whether this repository's snapshots have the untracked files too. */
  timelineUntracked: (repo: string, on: boolean) => invoke<void>("timeline_untracked", { repo, on }),
  /** `deep`: also what nothing points to at all (`git fsck`). */
  lostList: (repo: string, deep: boolean) => invoke<Lost[]>("lost_list", { repo, deep }),
  /** Puts a lost stash back on the list. */
  lostRestore: (repo: string, hash: string) => invoke<string>("lost_restore", { repo, hash }),
};
