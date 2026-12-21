// Gateway: Branches: list, create, rename, delete, parents, naming, Clean up.
import { invoke } from "@tauri-apps/api/core";
import type { Answer, Since } from "./saved";

export interface Branch {
  name: string;
  fullRef: string;
  kind: "local" | "remote";
  remote: string | null;
  branch: string;
  hash: string;
  upstream: string | null;
  ahead: number;
  behind: number;
  upstreamGone: boolean;
  isHead: boolean;
  /** All of it is in the default branch or in its parent branch. */
  merged: boolean;
  /** The parent branch, when only that has all of it. */
  mergedParent: string | null;
  lastCommit: number;
}

export interface BranchInfo {
  branches: Branch[];
  defaultBranch: string | null;
  /** Which rule found the default branch; empty when there is none. */
  defaultSource: "setting" | "origin/HEAD" | "github" | "init.defaultBranch" | "name" | "";
  defaultRemoteBranch: string | null;
  head: string | null;
  headHash: string | null;
  /** On a detached HEAD: commits no branch, tag or remote has; kept under a hidden ref. */
  detachedWork: number;
  /** Local branch to its parent branch, to any depth. */
  parents: Record<string, string>;
  /** Local branches whose commits are offered a child branch. */
  branchOff: string[];
  /** Local branches in the order they were last checked out, newest first. */
  recent: string[];
  /** Tags, newest first. */
  tags: Tag[];
}

export interface Tag {
  name: string;
  /** The commit it points at (annotated tags are peeled). */
  hash: string;
  /** Creation date, unix seconds. */
  date: number;
  annotated: boolean;
}

export interface Target {
  kind: "local" | "remote";
  remote: string | null;
  branch: string;
  hash: string;
}

export interface Candidate {
  target: Target;
  name: string;
  reason: "merged" | "stale";
  /** The parent branch, when it is merged into that and not into the default branch. */
  mergedParent: string | null;
  lastCommit: number;
  preselect: boolean;
}

export interface Candidates {
  candidates: Candidate[];
  mergedInto: string | null;
}

export interface Outcome {
  target: Target;
  ok: boolean;
  message: string;
}

export const branchesApi = {
  listBranches: (repo: string, since?: Since) => invoke<Answer<BranchInfo>>("list_branches", { repo, since }),
  cleanupCandidates: (repo: string, staleDays: number) =>
    invoke<Candidates>("cleanup_candidates", { repo, staleDays }),
  deleteBranches: (repo: string, targets: Target[]) =>
    invoke<Outcome[]>("delete_branches", { repo, targets }),
  restoreBranch: (repo: string, target: Target) =>
    invoke<string>("restore_branch", { repo, target }),
  /** The name a new branch for this subject gets, unique among the local branches. */
  branchNameFor: (repo: string, subject: string) => invoke<string>("branch_name_for", { repo, subject }),
  branchNamePreview: (pattern: string, words: number, subjects: string[]) =>
    invoke<string[]>("branch_name_preview", { pattern, words, subjects }),
  /** Branches whose commits fall into several independent groups, with the count. */
  branchGroups: (repo: string, branches: string[]) => invoke<[string, number][]>("branch_groups", { repo, branches }),
  branchNameProblem: (repo: string, name: string, except: string | null) =>
    invoke<string | null>("branch_name_problem", { repo, name, except }),
  /** The same for new branches made together, which also cannot clash with each other. */
  branchNameProblems: (repo: string, names: string[]) => invoke<(string | null)[]>("branch_name_problems", { repo, names }),
  createBranch: (repo: string, name: string, start: string, switchTo: boolean, parent: string | null = null) =>
    invoke<string>("create_branch", { repo, name, start, switch: switchTo, parent }),
  setBranchParent: (repo: string, branch: string, parent: string | null) =>
    invoke<null>("set_branch_parent", { repo, branch, parent }),
  /** Whether the auto brancher picks the branch for commits on it; null goes back to on. */
  setBranchOff: (repo: string, branch: string, on: boolean | null) => invoke<null>("set_branch_off", { repo, branch, on }),
  renameBranch: (repo: string, old: string, name: string) => invoke<string>("rename_branch", { repo, old, new: name }),
  deleteBranch: (repo: string, name: string) => invoke<string>("delete_branch", { repo, name }),
  switchBranch: (repo: string, branch: string) => invoke<null>("switch_branch", { repo, branch }),
};
