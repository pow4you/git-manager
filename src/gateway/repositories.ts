// Gateway: Repository list, new, clone and publish.
import { invoke } from "@tauri-apps/api/core";
import { listen } from "@tauri-apps/api/event";
import type { ForgeKind, ForgeRepo } from "./forge";

export interface RepoEntry {
  path: string;
  name: string;
}

/** Someone with commits in a repository. */
export interface Contributor {
  name: string;
  email: string;
  /** Login, for the picture, when it is known. */
  login: string | null;
  /** The host the login is on; github.com when not given. */
  host: string | null;
}

/** What the repository picker shows of a repository besides its name (`details::RepoDetails`). */
export interface RepoDetails {
  /** Where it is published; null when it is not. */
  forge: ForgeRepo | null;
  /** The three with the most commits. */
  contributors: Contributor[];
  contributorCount: number;
  /** The newest commit or uncommitted change, in unix seconds. */
  edited: number | null;
  /** Its other worktrees; missing in details kept by an older version. */
  worktrees?: LinkedWorktree[];
}

/** Another worktree of a repository in the picker (`details::LinkedWorktree`). */
export interface LinkedWorktree {
  path: string;
  name: string;
  /** Null when detached. */
  branch: string | null;
}

export interface AddedRepo {
  repos: RepoEntry[];
  entry: RepoEntry;
}

export interface RemoteRepo {
  host: string;
  fullName: string;
  cloneUrl: string;
  description: string;
  private: boolean;
  fork: boolean;
  pushedAt: string;
  /** Signed-in account that lists it; used to clone it. */
  account: string;
  /** About what a full clone downloads, in bytes, when the forge says. */
  size?: number | null;
}

export interface RemoteRepoList {
  repos: RemoteRepo[];
  errors: string[];
}

/** The clone dialog's options; all unset is everything, as plain `git clone` (`cloning::Options`). */
export interface CloneOptions {
  /** Only the last N commits of each branch (`--depth`). */
  depth: number | null;
  /** Only commits since this date, `YYYY-MM-DD` (`--shallow-since`). */
  since: string | null;
  /** File contents downloaded when needed (`--filter=blob:none`). */
  blobless: boolean;
  /** Only this branch (`--single-branch --branch`). */
  branch: string | null;
  /** Top-level files only at first; folders picked next (`--sparse`). */
  sparse: boolean;
  /** Submodules too (`--recurse-submodules`). */
  submodules: boolean;
}

/** The branches of a repository before cloning it. */
export interface RemoteHeads {
  default: string | null;
  /** The default first, then by name. */
  branches: string[];
}

/** Top-level folders with file counts, and which are checked out now. */
export interface CloneFolders {
  rootFiles: number;
  folders: { name: string; files: number }[];
  /** Picked folders checked out now; null when every folder is. */
  chosen: string[] | null;
}

/** What a clone holds less of than the whole repository; all null for a full clone. */
export interface CloneState {
  remote: string;
  /** History stops at this date (`YYYY-MM-DD`). */
  shallowSince: string | null;
  /** File contents are downloaded when needed (the partial clone filter, e.g. `blob:none`). */
  filter: string | null;
  /** Only this branch is fetched. */
  singleBranch: string | null;
  /** Picked folders are checked out; null when every folder is. */
  folders: string[] | null;
}

/** A file or folder of the checked-out commit, with its size. */
export interface Weight {
  path: string;
  bytes: number;
}

/** A repository's size and shape, and what keeps it fast (`health::Health`). */
export interface Health {
  size: number;
  loose: number;
  packs: number;
  branches: number;
  remoteBranches: number;
  tags: number;
  files: number;
  largestFiles: Weight[];
  largestFolders: Weight[];
  /** Files a partial clone has not downloaded: their sizes are not known. */
  unknown: number;
  commitGraph: boolean;
  fsmonitor: boolean;
  /** `git maintenance` runs on a schedule here. */
  scheduled: boolean;
  /** Maintenance would pay off. */
  untidy: boolean;
  clone: CloneState;
}

export interface Timing {
  read: "status" | "history" | "branches";
  ms: number;
}

/** How long the app's reads took before and after maintenance. */
export interface Maintained {
  before: Timing[];
  after: Timing[];
}

/** How much more history a shallow clone fetches. */
export type MoreHistory = "year" | "commits" | "all";

/** What completes a clone in the This clone part. */
export type CloneAction = "history" | "files" | "branches";

/** About what Download all files fetches: the forge's size of the whole repository, and the clone's. */
export interface SizeEstimate {
  full: number | null;
  local: number;
}

export interface CloneProgress {
  phase: string;
  percent: number;
  overall: number;
}

export interface PublishInfo {
  /** What runs on the account's host. */
  kind: ForgeKind;
  /** The account, then its organizations (GitLab: groups). */
  owners: string[];
  name: string;
  branch: string;
  remote: string;
}

/** The new repository Publish makes. */
export interface Publish {
  host: string;
  login: string;
  owner: string;
  name: string;
  description: string;
  private: boolean;
}

export const repositoriesApi = {
  listRepos: () => invoke<RepoEntry[]>("list_repos"),
  addRepo: (path: string) => invoke<RepoEntry[]>("add_repo", { path }),
  removeRepo: (path: string) => invoke<RepoEntry[]>("remove_repo", { path }),
  /** With `pictures`, the forge may be asked for contributors' logins. */
  repoDetails: (repo: string, pictures: boolean) => invoke<RepoDetails>("repo_details", { repo, pictures }),
  gitignoreTemplates: () => invoke<string[]>("gitignore_templates"),
  createRepo: (parent: string, name: string, gitignore: string | null, readme: boolean, profile: string | null) =>
    invoke<AddedRepo>("create_repo", { parent, name, gitignore, readme, profile }),
  remoteRepos: () => invoke<RemoteRepoList>("remote_repos"),
  cloneRepo: (url: string, parent: string, folder: string, login: string | null, options: CloneOptions) =>
    invoke<AddedRepo>("clone_repo", { url, parent, folder, login, options }),
  /** Stops the clone, or This clone's fetch, that runs; a stopped clone's folder is removed. */
  cancelClone: () => invoke<void>("cancel_clone"),
  remoteHeads: (url: string, login: string | null) => invoke<RemoteHeads>("remote_heads", { url, login }),
  cloneFolders: (repo: string) => invoke<CloneFolders>("clone_folders", { repo }),
  /** Check out these top-level folders only; null: every folder. */
  setCloneFolders: (repo: string, folders: string[] | null) => invoke<void>("set_clone_folders", { repo, folders }),
  cloneState: (repo: string) => invoke<CloneState>("clone_state", { repo }),
  cloneSize: (repo: string) => invoke<SizeEstimate>("clone_size", { repo }),
  completeClone: (repo: string, action: CloneAction, more?: MoreHistory) =>
    invoke<void>("complete_clone", { repo, action, more: more ?? null }),
  repoHealth: (repo: string) => invoke<Health>("repo_health", { repo }),
  runMaintenance: (repo: string) => invoke<Maintained>("run_maintenance", { repo }),
  scheduleMaintenance: (repo: string, on: boolean) => invoke<void>("schedule_maintenance", { repo, on }),
  publishInfo: (repo: string, host: string, login: string) => invoke<PublishInfo>("publish_info", { repo, host, login }),
  publishRepo: (repo: string, publish: Publish) => invoke<{ message: string; url: string }>("publish_repo", { repo, publish }),
};

export const repositoriesEvents = {
  /** How far a clone, or This clone's fetch, is. Resolves to the function that stops listening. */
  cloneProgress: (handler: (progress: CloneProgress) => void) => listen<CloneProgress>("clone-progress", (e) => handler(e.payload)),
};
