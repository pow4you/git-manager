import { invoke } from "@tauri-apps/api/core";

export interface RepoEntry {
  path: string;
  name: string;
}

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
  merged: boolean;
  lastCommit: number;
}

export interface BranchInfo {
  branches: Branch[];
  defaultBranch: string | null;
  defaultRemoteBranch: string | null;
  head: string | null;
  headHash: string | null;
}

export interface RefLabel {
  name: string;
  kind: "head" | "local" | "remote" | "tag";
}

export type Segment = [number, number];

export interface Row {
  hash: string;
  parents: string[];
  author: string;
  time: number;
  subject: string;
  col: number;
  top: Segment[];
  bottom: Segment[];
  refs: RefLabel[];
}

export interface Graph {
  rows: Row[];
  maxCols: number;
  truncated: boolean;
}

export interface FileChange {
  status: string;
  path: string;
  oldPath: string | null;
}

export interface CommitDetail {
  hash: string;
  parents: string[];
  author: string;
  email: string;
  time: number;
  committer: string;
  commitTime: number;
  message: string;
  files: FileChange[];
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

export const api = {
  listRepos: () => invoke<RepoEntry[]>("list_repos"),
  addRepo: (path: string) => invoke<RepoEntry[]>("add_repo", { path }),
  removeRepo: (path: string) => invoke<RepoEntry[]>("remove_repo", { path }),
  listBranches: (repo: string) => invoke<BranchInfo>("list_branches", { repo }),
  loadGraph: (repo: string, limit?: number) => invoke<Graph>("load_graph", { repo, limit }),
  commitDetail: (repo: string, hash: string) =>
    invoke<CommitDetail>("commit_detail", { repo, hash }),
  cleanupCandidates: (repo: string, staleDays: number) =>
    invoke<Candidates>("cleanup_candidates", { repo, staleDays }),
  deleteBranches: (repo: string, targets: Target[]) =>
    invoke<Outcome[]>("delete_branches", { repo, targets }),
  restoreBranch: (repo: string, target: Target) =>
    invoke<string>("restore_branch", { repo, target }),
  fetchAll: (repo: string) => invoke<string>("fetch_all", { repo }),
  openInWebStorm: (repo: string, file?: string) =>
    invoke<void>("open_in_webstorm", { repo, file: file ?? null }),
};

/** The git command a deletion runs, shown before the user confirms. */
export function describeDeletion(t: Target): string {
  return t.kind === "remote"
    ? `git push ${t.remote} --delete ${t.branch}`
    : `git branch -D ${t.branch}`;
}

export function relativeTime(unix: number): string {
  const s = Math.max(0, Date.now() / 1000 - unix);
  const steps: [number, string][] = [
    [60, "second"],
    [60, "minute"],
    [24, "hour"],
    [30, "day"],
    [12, "month"],
    [Infinity, "year"],
  ];
  let value = s;
  for (const [size, unit] of steps) {
    if (value < size) {
      const n = Math.floor(value);
      if (unit === "second") return "just now";
      return `${n} ${unit}${n === 1 ? "" : "s"} ago`;
    }
    value /= size;
  }
  return "";
}

export function formatDate(unix: number): string {
  return new Date(unix * 1000).toLocaleString(undefined, {
    year: "numeric",
    month: "short",
    day: "numeric",
    hour: "2-digit",
    minute: "2-digit",
  });
}

export function errorText(e: unknown): string {
  return typeof e === "string" ? e : e instanceof Error ? e.message : JSON.stringify(e);
}
