// Gateway: Undo, redo and the Archive.
import { invoke } from "@tauri-apps/api/core";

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

export const undoApi = {
  undoLast: (repo: string) => invoke<string>("undo_last", { repo }),
  redoLast: (repo: string) => invoke<string>("redo_last", { repo }),
  /** The Archive, newest first; prunes entries older than `keepDays` (0 keeps them). */
  archiveList: (repo: string, keepDays: number) => invoke<Archived[]>("archive_list", { repo, keepDays }),
  archiveRestore: (repo: string, refName: string) => invoke<string>("archive_restore", { repo, refName }),
  archiveForget: (repo: string, refName: string) => invoke<string>("archive_forget", { repo, refName }),
};
