// Gateway: The graph, commit detail, file diffs of a commit, search.
import { invoke } from "@tauri-apps/api/core";
import type { Answer, Since } from "./saved";

/** Graph search: the matching commits, in no order. */
export interface GraphSearch {
  hashes: string[];
  /** More commits matched than were asked for. */
  truncated: boolean;
}

/** A commit found by `searchCommits`. */
export interface CommitHit {
  hash: string;
  subject: string;
  author: string;
  /** Committer date, unix seconds. */
  date: number;
}

export interface RefLabel {
  name: string;
  kind: "head" | "local" | "remote" | "tag";
  /** On a commit inside a folded merge; shown on the merge row, greyed. */
  folded?: boolean;
}

export type Segment = [number, number];

export interface Row {
  hash: string;
  parents: string[];
  author: string;
  email: string;
  time: number;
  subject: string;
  /** The message has more than its subject line. */
  hasBody: boolean;
  col: number;
  top: Segment[];
  bottom: Segment[];
  /** Columns whose line in the top or bottom half is dotted (a stash's line to its base). */
  dottedTop: number[];
  dottedBottom: number[];
  refs: RefLabel[];
  /** A folded merge: how many commits it hides. */
  folded: number | null;
  /** A stash shown as a row above the commit it was made on. */
  stash: { name: string; branch: string | null } | null;
  /** Another worktree with uncommitted changes, shown as a row above the commit it has checked out. */
  worktree?: WorktreeRow | null;
  /** A shallow clone's history stops at this commit: its parents were not downloaded. */
  shallow?: boolean;
}

/** Another worktree with uncommitted changes, as a row of the graph. */
export interface WorktreeRow {
  path: string;
  name: string;
  /** Null when detached. */
  branch: string | null;
  /** The commit it has checked out. */
  head: string;
  changes: number;
}

/** Which branches and worktrees the graph shows. */
export interface GraphShows {
  /** Full names of the refs left out. */
  hidden: string[];
  /** Only the checked-out branch, what it was made from and the default branch. */
  only: boolean;
  worktrees: WorktreeRow[];
}

/** What is known of the commits of the checked-out branch (`marks::Marks`). */
export interface GraphMarks {
  /** Commits no remote branch has. */
  unpushed: string[];
  /** Commits whose change is in another commit by now, by hash. */
  replaced: Record<string, { how: "landed" | "rewritten"; on: string; by: string | null }>;
}

/** The change a commit is a version of (`versions::ChangeId`). */
export interface ChangeId {
  id: string;
  /** Which version the commit is, from 1. */
  number: number;
  versions: number;
  /** Two versions that did not come from each other are on branches. */
  diverged: boolean;
  /** It was split, copied or squashed, or came from that. */
  linked: boolean;
}

/** One version of a change. */
export interface ChangeVersion {
  hash: string;
  number: number;
  /** The version it was rewritten from. */
  from: string | null;
  /** What made it, as Undo or the reflog calls it; empty for the first. */
  how: string;
  /** Unix seconds. */
  at: number;
  subject: string;
  /** Full names of the branches that have it. */
  on: string[];
  /** Git no longer has it. */
  gone: boolean;
  patchChanged: boolean;
  messageChanged: boolean;
  diverged: boolean;
}

/** Another change this one came from (`cameFrom`) or went into. */
export interface LinkedChange {
  kind: "split" | "copied" | "squashed";
  cameFrom: boolean;
  id: string;
  hash: string;
  subject: string;
}

export interface ChangeHistory {
  id: string;
  /** Newest first. */
  versions: ChangeVersion[];
  links: LinkedChange[];
}

/** Text of git's, cut where it gets long. */
export interface ShownText {
  text: string;
  moreLines: number;
}

export interface Graph {
  rows: Row[];
  maxCols: number;
  truncated: boolean;
}

/** What a graph request holds and asks for. */
export interface GraphRequest {
  /** Rows wanted in all. */
  want: number;
  /** The rows held: while their key still holds, only rows after them come back. */
  have?: { key: string; rows: number } | null;
  /** Load until one of these commits is a row (plus some rows below it). */
  until?: string[];
}

/** Rows of the graph from `from` on: keep the rows held before `from`, drop the rest. */
export interface GraphPage {
  /** Names what the rows were laid out from (ref tips, HEAD, uncommitted changes, folds, stashes). */
  key: string;
  from: number;
  rows: Row[];
  maxCols: number;
  /** Older commits exist below the last row. */
  truncated: boolean;
}

/** Added and deleted lines of one file; binary files have no counts. */
export interface LineCount {
  added: number;
  deleted: number;
  binary: boolean;
  /** Stopped at a limit (very large untracked files). */
  capped: boolean;
}

export interface FileChange {
  status: string;
  path: string;
  oldPath: string | null;
  lines: LineCount | null;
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
  /** Versions of files a partial clone has not downloaded: no line counts or renames without them. */
  missing: number;
}

export interface DiffLine {
  kind: " " | "+" | "-";
  text: string;
  oldNo: number | null;
  newNo: number | null;
  noNewline: boolean;
  /** Characters left out at the end of a very long line. */
  cut?: number;
}

export interface Hunk {
  id: string;
  header: string;
  oldStart: number;
  oldCount: number;
  newStart: number;
  newCount: number;
  lines: DiffLine[];
}

export interface Section {
  hunks: Hunk[];
  binary: boolean;
  /** Lines left out at the end; the last hunk may be cut short. */
  moreLines: number;
}

export interface CommitFileDiff {
  path: string;
  section: Section;
  text: boolean;
  /** Set for merge commits: the parent the diff is against. */
  firstParent: string | null;
}

/** Hash of the graph's pseudo row for uncommitted changes. */
export const WORK_TREE = "worktree";
/** The start of the hash of another worktree's row; its path follows (`graph::WORKTREE_PREFIX`). */
export const WORKTREE_PREFIX = "worktree:";

/** The start of the error of a read that needs file contents a partial clone has not downloaded (`git::NOT_DOWNLOADED`). */
export const NOT_DOWNLOADED = "not-downloaded";

export const historyApi = {
  /** A page of the graph; see `GraphRequest` and `GraphPage`. */
  loadGraph: (repo: string, req: GraphRequest, shows: GraphShows & { folded: string[]; stashes: boolean }, since?: Since) =>
    invoke<Answer<GraphPage>>("load_graph", {
      repo,
      want: req.want,
      haveKey: req.have?.key ?? null,
      haveRows: req.have?.rows ?? null,
      until: req.until ?? null,
      ...shows,
      since,
    }),
  /** Which commits of the checked-out branch are unpushed, landed or rewritten. */
  graphMarks: (repo: string) => invoke<GraphMarks>("graph_marks", { repo }),
  /** The change a commit is a version of. */
  changeOf: (repo: string, hash: string) => invoke<ChangeId>("change_of", { repo, hash }),
  changeHistory: (repo: string, hash: string) => invoke<ChangeHistory>("change_history", { repo, hash }),
  /** The difference between two versions' patches; empty when only their place differs. */
  versionDifference: (repo: string, old: string, now: string) => invoke<ShownText>("version_difference", { repo, old, new: now }),
  versionPatch: (repo: string, hash: string) => invoke<ShownText>("version_patch", { repo, hash }),
  /** Commits that are one of several versions of a change that went different ways. */
  divergedChanges: (repo: string) => invoke<string[]>("diverged_changes", { repo }),
  /** Commits whose message or author contains the text, or that it names by SHA; newest first. */
  searchCommits: (repo: string, query: string, limit?: number) =>
    invoke<CommitHit[]>("search_commits", { repo, query, limit }),
  /** Files tracked in the index, repository-relative. */
  listFiles: (repo: string) => invoke<string[]>("list_files", { repo }),
  /** Searches the commits the graph shows. */
  graphSearch: (repo: string, query: string, diffs: boolean, limit: number, shows: Pick<GraphShows, "hidden" | "only">) =>
    invoke<GraphSearch>("graph_search", { repo, query, diffs, limit, hidden: shows.hidden, only: shows.only }),
  /** With `download`, contents a partial clone is missing are fetched first, in one go. */
  commitDetail: (repo: string, hash: string, download = false) =>
    invoke<CommitDetail>("commit_detail", { repo, hash, download }),
  /** The first `lines` lines. Fails with an error starting with `NOT_DOWNLOADED` in a partial clone that lacks the contents, unless `download`. */
  commitFileDiff: (repo: string, hash: string, path: string, oldPath: string | null, download = false, lines?: number) =>
    invoke<CommitFileDiff>("commit_file_diff", { repo, hash, path, oldPath, download, lines }),
};
