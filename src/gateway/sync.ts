// Gateway: Fetch, pull, update from, stash, the watcher.
import { invoke } from "@tauri-apps/api/core";
import { listen } from "@tauri-apps/api/event";
import type { Answer, Looked, Since, StateChange } from "./saved";

/** How the checked-out branch relates to its upstream or the default branch. */
export interface Divergence {
  branch: string;
  other: string;
  ahead: number;
  behind: number;
  /** Files a merge would conflict in. */
  conflicts: string[];
}

export interface Stash {
  hash: string;
  name: string;
  message: string;
  branch: string | null;
  time: number;
}

export const syncApi = {
  fetchAll: (repo: string) => invoke<string>("fetch_all", { repo }),
  /**
   * Fetches without being asked: every remote with `full`, else only remotes whose branches moved
   * (a quick `ls-remote` first). True when a remote-tracking branch changed. Skips quietly while
   * an operation, `index.lock` or another fetch is in the way.
   */
  backgroundFetch: (repo: string, full: boolean) => invoke<boolean>("background_fetch", { repo, full }),
  /**
   * The window shows this repository: `state-changed` events follow whenever the app or something
   * else changed it. Fails when its files cannot be watched; the app's own changes still count.
   */
  /** Says what is watched: without the files, the window looks at them on focus. */
  watchRepo: (repo: string) => invoke<"everything" | "gitOnly">("watch_repo", { repo }),
  unwatchRepo: () => invoke<void>("unwatch_repo"),
  /** Asks git about every part now. */
  lookAgain: (repo: string) => invoke<Looked>("look_again", { repo }),
  /** The latest look, once it covers everything the app did before this call. */
  settled: (repo: string) => invoke<Looked>("settled", { repo }),
  pullCheck: (repo: string) => invoke<Divergence>("pull_check", { repo }),
  pull: (repo: string, mode: "ff" | "merge" | "rebase") => invoke<string>("pull", { repo, mode }),
  /** Fast-forward a branch that is not checked out to its upstream, without switching. */
  pullBranch: (repo: string, branch: string) => invoke<string>("pull_branch", { repo, branch }),
  updateCheck: (repo: string, base: string) => invoke<Divergence>("update_check", { repo, base }),
  updateFrom: (repo: string, base: string, mode: "merge" | "rebase") => invoke<string>("update_from", { repo, base, mode }),
  stashList: (repo: string, since?: Since) => invoke<Answer<Stash[]>>("stash_list", { repo, since }),
  stashSave: (repo: string, message: string, untracked: boolean) => invoke<Stash>("stash_save", { repo, message, untracked }),
  stashApply: (repo: string, hash: string, pop: boolean) => invoke<string>("stash_apply", { repo, hash, pop }),
  stashDrop: (repo: string, hash: string) => invoke<Stash>("stash_drop", { repo, hash }),
  stashRestore: (repo: string, hash: string, message: string, branch: string | null) =>
    invoke<string>("stash_restore", { repo, hash, message, branch }),
};

export const syncEvents = {
  /** The open repository was looked at again. Resolves to the function that stops listening. */
  stateChanged: (handler: (change: StateChange) => void) => listen<StateChange>("state-changed", (e) => handler(e.payload)),
};
