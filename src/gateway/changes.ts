// Gateway: Working changes: status, diffs, staging, commit, the commit plan.
import { invoke } from "@tauri-apps/api/core";
import type { Profile } from "./accounts";
import type { Answer, Since } from "./saved";
import type { Stash } from "./sync";
import type { LineCount, Section } from "./history";
import type { Receipt, StepConflict } from "./rewrite";

export interface FileStatus {
  path: string;
  oldPath: string | null;
  index: string;
  worktree: string;
  untracked: boolean;
  conflicted: boolean;
  staged: "none" | "partial" | "all";
  lines: LineCount | null;
}

export interface FileDiff {
  path: string;
  staged: Section;
  unstaged: Section;
  untracked: boolean;
  /** A large new file that was not read; its size in bytes. */
  askFirst: number | null;
  lineStaging: boolean;
}

/** One version of a file. */
export interface FileSide {
  /** Git's name for the contents; null for the file on disk. */
  blob: string | null;
  size: number;
  /** Kept in Git LFS, and not on this computer. */
  lfsMissing: boolean;
  tooLarge: boolean;
}

/** A file before and after a change; a side is null when the file was not there. */
export interface FileSides {
  old: FileSide | null;
  new: FileSide | null;
}

export interface Selection {
  hunk: number;
  id: string;
  lines: number[];
  /** All of the hunk, also lines not shown yet. */
  whole?: boolean;
}

export interface Suggestion {
  summary: string;
  description: string;
}

/** A changed line of a block; `id` is empty when the block only moves as a whole. */
export interface BlockLine {
  id: string;
  kind: "+" | "-";
  text: string;
  oldNo: number | null;
  newNo: number | null;
}

export type BlockKind = "dependency" | "code" | "config" | "test" | "format" | "comment" | "docs";

/** One block of the changes: one symbol's lines, imports, a file's top level, or a whole file. */
export interface Block {
  id: string;
  path: string;
  status: "added" | "deleted" | "modified";
  /** Only movable as a whole: binary, mode change, lock file, very large. */
  whole: boolean;
  /** "highlightMatch", "imports", "top level", "new file". */
  symbol: string;
  /** "highlightMatch (new)", "lines 12-18". */
  label: string;
  kind: BlockKind;
  lines: BlockLine[];
  moreLines: number;
  added: number;
  removed: number;
  defines: string[];
  /** Names this block uses that other blocks define, with those blocks' ids. */
  uses: { name: string; by: string[] }[];
  /** Why it is in its proposed commit, or why it was left uncommitted. */
  reason: string;
}

/** A branch commits of the plan go to. The checked-out branch is always the first lane. */
export interface Lane {
  branch: string;
  kind: "current" | "existing" | "new";
  /** A new branch: where it starts. */
  start: string | null;
  /** A new branch: the parent branch it goes under. */
  parent: string | null;
  reason: string;
}

/** What clicking Commit would do. */
export interface CommitPlan {
  /** Made from what is staged; otherwise from every uncommitted change. */
  staged: boolean;
  units: Block[];
  commits: { summary: string; description: string; units: string[]; lane: number }[];
  lanes: Lane[];
  /** One commit on the checked-out branch with nothing left out: no review needed. */
  direct: boolean;
  /** Commit time of HEAD, the earliest a staggered date may be; null before the first commit. */
  headTime: number | null;
}

export interface PlanOptions {
  /** The message typed in the commit box; its summary goes to the largest commit. */
  message?: string;
  /** The layout protects the checked-out branch. */
  protected?: boolean;
  /** Where the layout starts new branches. */
  startFrom?: string | null;
  /** Keep every commit on the checked-out branch. */
  noBranching?: boolean;
  /** Everything staged as one commit; only its branch is picked. */
  oneCommit?: boolean;
}

/** One commit to write. `units`: block ids (whole blocks) and line ids (single lines). `lane`:
 * index into the lanes. `time` and `offset`: a staggered date (Unix seconds, minutes east of UTC). */
export interface PlannedCommit {
  message: string;
  units: string[];
  lane: number;
  time?: number;
  offset?: number;
}

export type LaneChoice = Omit<Lane, "reason">;

/** The commits to make and where they go, as Confirm sends them. Only lanes that get commits matter. */
export interface ReviewedPlan {
  commits: PlannedCommit[];
  lanes: LaneChoice[];
  /** Merge the new branches back into the checked-out one. */
  mergeBack: boolean;
}

export interface BranchSuggestion {
  name: string;
  /** Oldest first. */
  commits: string[];
}

/** What looks off about what is staged (M42); all of it empty when nothing does. */
export interface CommitReceipt {
  /** Git's author is not who the profiles say; `expected`: the profile of the account in use. */
  author: { name: string; email: string; expected: Profile | null } | null;
  lineEndings: string[];
  whitespace: string[];
  large: { path: string; size: number }[];
  generated: string[];
  /** `both`: the other name is still tracked too. */
  caseOnly: { from: string; to: string; both: boolean }[];
}

/** What discarding would do. */
export interface DiscardPreview {
  tracked: FileStatus[];
  /** Deleted; git has no copy of them. */
  untracked: FileStatus[];
  /** Repositories inside this one, which stay. */
  kept: string[];
}

/** What absorbing may go past; each is off unless ticked (M49). */
export interface AbsorbAllow {
  pushed: boolean;
  merges: boolean;
  authors: boolean;
}

/** Why the walk down the branch stopped. */
export type AbsorbStop = "pushed" | "merge" | "author";

/** A commit that can take staged changes; a merge takes none. */
export interface AbsorbTarget {
  hash: string;
  subject: string;
  author: string;
  time: number;
  merge: boolean;
}

/** Where everything that is staged would go. */
export interface AbsorbPlan {
  branch: string;
  /** The branch's tip; a plan for another one is refused. */
  head: string;
  /** Newest first. */
  commits: AbsorbTarget[];
  units: Block[];
  /** The commit of each block; null stays staged. */
  targets: (string | null)[];
  stopped: { why: AbsorbStop; at: AbsorbTarget } | null;
}

/** The blocks and lines for one commit. */
export interface AbsorbGroup {
  commit: string;
  units: string[];
}

/** What absorbing would do. Without a conflict the branch ends with the same files as a commit on top. */
export interface AbsorbCheck {
  receipt: Receipt;
  conflict: StepConflict | null;
}

export const changesApi = {
  workingStatus: (repo: string, since?: Since) => invoke<Answer<FileStatus[]>>("working_status", { repo, since }),
  /** The first `lines` lines of each section; a large new file is only read with `big`. */
  fileDiff: (repo: string, path: string, untracked: boolean, lines?: number, big?: boolean) =>
    invoke<FileDiff>("file_diff", { repo, path, untracked, lines, big }),
  fileSides: (repo: string, hash: string | null, path: string, oldPath: string | null) =>
    invoke<FileSides>("file_sides", { repo, hash, path, oldPath }),
  fileBytes: (repo: string, path: string, blob: string | null) => invoke<ArrayBuffer>("file_bytes", { repo, path, blob }),
  applyLines: (repo: string, path: string, untracked: boolean, section: "staged" | "unstaged", selections: Selection[]) =>
    invoke<void>("apply_lines", { repo, path, untracked, section, selections }),
  stageFiles: (repo: string, paths: string[]) => invoke<void>("stage_files", { repo, paths }),
  unstageFiles: (repo: string, paths: string[]) => invoke<void>("unstage_files", { repo, paths }),
  commitReceipt: (repo: string) => invoke<CommitReceipt>("commit_receipt", { repo }),
  /** What discarding these files, or every change when there are none, would do. */
  discardPreview: (repo: string, paths: string[]) => invoke<DiscardPreview>("discard_preview", { repo, paths }),
  /** Discards them; the stash that keeps them is in the Archive. */
  discard: (repo: string, paths: string[]) => invoke<Stash>("discard_changes", { repo, paths }),
  commit: (repo: string, message: string) => invoke<string>("commit", { repo, message }),
  // In a partial clone the suggestions fail with NOT_DOWNLOADED and a count, unless `download`.
  suggestMessage: (repo: string, download = false) => invoke<Suggestion>("suggest_message", { repo, download }),
  /** What Commit would do with what is staged, or with every change when nothing is. */
  commitPlan: (repo: string, options: PlanOptions, download = false) =>
    invoke<CommitPlan>("commit_plan", { repo, options, download }),
  /** Stage only the first commit the split suggests (from every change). */
  commitPlanStage: (repo: string, download = false) => invoke<void>("commit_plan_stage", { repo, download }),
  commitPlanMessage: (repo: string, units: string[]) => invoke<Suggestion>("commit_plan_message", { repo, units }),
  /** Write the commits and branches in one undoable step. */
  commitPlanApply: (repo: string, plan: ReviewedPlan) => invoke<string>("commit_plan_apply", { repo, ...plan }),
  absorbPlan: (repo: string, allow: AbsorbAllow, download = false) => invoke<AbsorbPlan>("absorb_plan", { repo, allow, download }),
  absorbCheck: (repo: string, head: string, groups: AbsorbGroup[], allow: AbsorbAllow) =>
    invoke<AbsorbCheck>("absorb_check", { repo, head, groups, allow }),
  /** One undoable step; returns what happened, for a notice. */
  absorbApply: (repo: string, head: string, groups: AbsorbGroup[], allow: AbsorbAllow) =>
    invoke<string>("absorb_apply", { repo, head, groups, allow }),
  suggestBranches: (repo: string, commits: string[], download = false) =>
    invoke<BranchSuggestion[]>("suggest_branches", { repo, commits, download }),
  removeLock: (repo: string, lock: string) => invoke<null>("remove_lock", { repo, lock }),
};
