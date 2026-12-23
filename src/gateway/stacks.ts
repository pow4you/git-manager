// Gateway: Stacks. Branches on top of each other: the trial rebase, syncing, a request per branch.
import { invoke } from "@tauri-apps/api/core";
import type { CommitCheck } from "./runs";
import type { Receipt } from "./rewrite";

/** How a branch would come out of a rebase onto the branch its stack starts from. */
export interface StackFit {
  branch: string;
  base: string;
  /** `waits`: a branch below it conflicts. `untried`: too many commits. */
  state: "current" | "clean" | "landed" | "conflicts" | "waits" | "untried";
  /** For `conflicts`: the commit that would not apply, and the files. */
  subject: string;
  files: string[];
  /** For `waits`: the branch that conflicts. */
  below: string | null;
}

export interface StackCommit {
  hash: string;
  subject: string;
  /** The lowest branch of the stack that has it. */
  branch: string;
}

/** Results of checked commits by hash, and the unchecked commits of the same stacks. */
export interface StackChecks {
  checks: Record<string, CommitCheck>;
  untested: string[];
}

/** What a sync does to one branch. */
export interface BranchPlan {
  branch: string;
  /** The branch below it from then on. */
  onto: string;
  plan: "current" | "rebased" | "landed" | "conflicts" | "waits" | "elsewhere" | "behind";
  receipt: Receipt | null;
  /** For `conflicts`: the commit that stops it. */
  subject: string;
  /** For `conflicts` the files, for `elsewhere` the worktree, for `behind` the remote branch. */
  because: string[];
  /** For `waits`: the branch that stays. */
  below: string | null;
  checkedOut: boolean;
  /** The remote branch it replaces when pushed. */
  push: string | null;
  request: number | null;
  /** Where its request should merge into, when that changes. */
  requestBase: string | null;
}

export interface SyncStackPreview {
  base: string;
  onto: string;
  /** Commits the local base branch gets. */
  pulled: number;
  baseDiverged: boolean;
  branches: BranchPlan[];
  /** Names the state this was made from. */
  basis: string;
  /** Why the remote could not be asked. */
  offline: string | null;
}

/** An outcome, and what did not work after it. */
export interface StackOutcome {
  message: string;
  problems: string[];
}

export interface StackRequest {
  branch: string;
  base: string;
  number: number | null;
  url: string | null;
  /** Its request merges into this branch now, not into `base`. */
  baseNow: string | null;
  title: string;
  body: string;
  commits: number;
  /** It is pushed first. */
  push: boolean;
}

export interface StackRequests {
  kind: "github" | "gitlab";
  /** Lowest branch first. */
  requests: StackRequest[];
  problem: string | null;
}

/** `keep`: the protected branches, which stacks start from. */
export const stacksApi = {
  stackFits: (repo: string, keep: string[]) => invoke<StackFit[]>("stack_fits", { repo, keep }),
  stackCommits: (repo: string, branch: string, keep: string[]) => invoke<StackCommit[]>("stack_commits", { repo, branch, keep }),
  stackChecks: (repo: string, keep: string[]) => invoke<StackChecks>("stack_checks", { repo, keep }),
  /** Fetches, and moves no local branch. */
  syncStackPreview: (repo: string, branch: string, keep: string[]) => invoke<SyncStackPreview>("sync_stack_preview", { repo, branch, keep }),
  /** Does what the preview with this `basis` showed. */
  syncStack: (repo: string, branch: string, keep: string[], basis: string, archived: string[], push: boolean) =>
    invoke<StackOutcome>("sync_stack", { repo, branch, keep, basis, archived, push }),
  stackRequests: (repo: string, branch: string, keep: string[]) => invoke<StackRequests>("stack_requests", { repo, branch, keep }),
  openStackRequests: (
    repo: string,
    branch: string,
    keep: string[],
    texts: { branch: string; title: string; body: string }[],
    draft: boolean,
    link: boolean,
  ) => invoke<StackOutcome>("open_stack_requests", { repo, branch, keep, texts, draft, link }),
};
