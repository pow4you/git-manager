// Gateway: Rewriting history: move, copy, revert, reset, reshape, resplit, merge, redate, the operation bar.
import { invoke } from "@tauri-apps/api/core";
import type { Answer, Since } from "./saved";

export type ResetMode = "soft" | "mixed" | "hard";

export interface PlanCommit {
  hash: string;
  subject: string;
  message: string;
  author: string;
  time: number;
}

export interface Plan {
  branch: string;
  base: string;
  baseSubject: string;
  /** Oldest first. */
  commits: PlanCommit[];
  /** The hashes of those that are on a remote. */
  pushed: string[];
  /** Why there are no earlier commits to show. */
  stops: "merge" | "first" | null;
  /** Why the commit asked for is not here. */
  missing: "merge" | "first" | "otherBranch" | null;
  /** Where to go instead, when it is not here or there is nothing to change. */
  branches: { name: string; merged: boolean }[];
}

export type StepAction = "pick" | "reword" | "squash" | "split" | "drop";

export interface Step {
  hash: string;
  action: StepAction;
  message: string | null;
}

/** A step that would stop on a conflict, from the conflict check before acting (M23). */
export interface StepConflict {
  hash: string;
  subject: string;
  files: string[];
}

/** What a rebase does to one commit; see `Fate` in the backend's `receipt.rs`. */
export type Fate = "rewritten" | "squashed" | "split" | "dropped" | "present" | "merge";

/** What a rebase or reshape would rewrite, before it runs (M42). */
export interface Receipt {
  /** The checked-out branch, the only ref that moves. */
  branch: string;
  /** The commit the new ones go on top of. */
  onto: string;
  ontoSubject: string;
  /** Commits that stay as they are. */
  kept: number;
  /** The others, oldest first. */
  commits: { hash: string; subject: string; fate: Fate }[];
  /** How many of `commits` are on a remote. */
  pushed: number;
  /** Other local branches and tags that keep the old commits. */
  leftBehind: string[];
}

/** Another branch that changes files the checked-out one changes too. */
export interface Overlap {
  branch: string;
  remote: boolean;
  author: string;
  time: number;
  /** How many files both change. */
  shared: number;
  /** Files that would conflict; empty when a merge would be clean. */
  conflicts: string[];
}

/** The conflict radar: a prediction, nothing is merged. */
export interface Radar {
  branch: string;
  compared: number;
  leftOut: number;
  overlaps: Overlap[];
}

/** An old commit and the new one it became; `gone` has no new one, `new` no old one. */
export interface PatchPair {
  change: "same" | "changed" | "gone" | "new";
  old: string | null;
  new: string | null;
  /** The branch the new commit is on. */
  branch: string | null;
  subject: string;
  /** The difference between the two patches; a line's first character says which one has it. */
  diff: string;
}

export interface PatchChanges {
  /** The operation, as Undo names it. */
  label: string;
  pairs: PatchPair[];
}

/** What bringing a version of a change back would do. */
export interface RestoreOutlook {
  /** The branch that moves. */
  branch: string;
  /** Commits after it that are rewritten too. */
  later: number;
  /** How many of the rewritten commits a remote has. */
  pushed: number;
  /** Why it cannot be done, if so. */
  refusal: string | null;
}

/** What moving or copying one commit would run into, per target branch. */
export interface CommitTargetCheck {
  targets: { target: string; files: string[] }[];
  /** Move only: a later commit of the checked-out branch that would no longer apply. */
  replay: StepConflict | null;
  /** Move only: why the move refuses whatever the target (a merge follows the commit). */
  refusal: string | null;
}

export interface SplitInfo {
  hash: string;
  subject: string;
  message: string;
}

/** A file of the step in progress that git resolved as it was done before (M49). */
export interface Resolved {
  path: string;
  /** When that was recorded. */
  recorded: number;
  /** Changed since git resolved it. */
  edited: boolean;
}

/** A recorded conflict resolution. */
export interface Recording {
  id: string;
  /** The file it was made in; null when the app was not there. */
  path: string | null;
  recorded: number;
  /** From the conflict to its resolution, as the lines of a diff. */
  diff: string[];
  more: number;
}

export interface OperationState {
  kind: "none" | "rebase" | "merge" | "cherry-pick" | "revert";
  branch: string | null;
  conflicted: string[];
  /** Files of this step that were resolved from a recording, ticked since or not. */
  recorded: Resolved[];
  split: SplitInfo | null;
  done: number;
  total: number;
  trackedChanges: number;
  untracked: number;
  undo: string | null;
  /** The undone operation Redo would apply again, while it can. */
  redo: string | null;
  /** The id of the newest operation when it rewrote commits, so there are patches to compare. */
  rewrote: string | null;
}

export interface RedateCommit {
  hash: string;
  subject: string;
  authorTime: number;
  commitTime: number;
  merge: boolean;
}

export interface RedateSource {
  branch: string;
  base: string | null;
  baseTime: number | null;
  commits: RedateCommit[];
  checkedOut: boolean;
}

export interface NewDate {
  hash: string;
  time: number;
  /** Minutes east of UTC. */
  offset: number;
}

export interface ResplitSource {
  branch: string;
  baseRef: string;
  base: string;
  baseSubject: string;
  commits: PlanCommit[];
  /** A branch name per commit by the repository's naming rule. */
  names: string[];
  checkedOut: boolean;
}

export interface ResplitGroup {
  name: string;
  commits: string[];
}

export interface GroupPreview {
  name: string;
  problem: string | null;
  conflict: { hash: string; subject: string; files: string[] } | null;
}

export interface MergePreview {
  source: string;
  target: string;
  commits: number;
  alreadyMerged: boolean;
  conflicts: string[];
  targetCheckedOut: boolean;
  message: string;
}

/** What the commit menu needs to know about a commit. */
export interface CommitContext {
  branch: string | null;
  onHead: boolean;
  isHead: boolean;
  onDefault: boolean;
  merge: boolean;
  root: boolean;
}

export const rewriteApi = {
  /** Since the commit `from` (null: the branch's own), and `earlier` more before them. */
  reshapeLoad: (repo: string, from: string | null, earlier = 0) => invoke<Plan>("reshape_load", { repo, from, earlier }),
  reshapeApply: (repo: string, branch: string, base: string, steps: Step[], label: string) =>
    invoke<OperationState>("reshape_apply", { repo, branch, base, steps, label }),
  operationState: (repo: string, since?: Since) => invoke<Answer<OperationState>>("operation_state", { repo, since }),
  operationContinue: (repo: string) => invoke<OperationState>("operation_continue", { repo }),
  operationAbort: (repo: string) => invoke<OperationState>("operation_abort", { repo }),
  /** Bring the conflict back and forget its recording. */
  undoRecorded: (repo: string, path: string) => invoke<OperationState>("undo_recorded", { repo, path }),
  listRecordings: (repo: string) => invoke<Recording[]>("list_recordings", { repo }),
  forgetRecordings: (repo: string, ids: string[]) => invoke<void>("forget_recordings", { repo, ids }),
  commitContext: (repo: string, hash: string) => invoke<CommitContext>("commit_context", { repo, hash }),
  moveCommit: (repo: string, hash: string, target: string) => invoke<string>("move_commit", { repo, hash, target }),
  /** With `sameChange` the copy keeps the change ID. */
  copyCommit: (repo: string, hash: string, target: string, sameChange = false) =>
    invoke<OperationState>("copy_commit", { repo, hash, target, sameChange }),
  /** `now`: the commit that is the change now; no `files`: all of the version. */
  checkRestoreVersion: (repo: string, now: string, version: string, files: string[]) =>
    invoke<RestoreOutlook>("check_restore_version", { repo, now, version, files }),
  restoreVersion: (repo: string, now: string, version: string, files: string[], pushedToo: boolean) =>
    invoke<string>("restore_version", { repo, now, version, files, pushedToo }),
  checkCommitTargets: (repo: string, hash: string, targets: string[], moving: boolean) =>
    invoke<CommitTargetCheck>("check_commit_targets", { repo, hash, targets, moving }),
  checkRevert: (repo: string, hash: string) => invoke<string[]>("check_revert", { repo, hash }),
  checkReshape: (repo: string, base: string, steps: Step[]) =>
    invoke<StepConflict | null>("check_reshape", { repo, base, steps }),
  reshapeReceipt: (repo: string, base: string, steps: Step[]) => invoke<Receipt>("reshape_receipt", { repo, base, steps }),
  /** The newest operation's old and new commits, with what changed in each patch. */
  patchChanges: (repo: string) => invoke<PatchChanges>("patch_changes", { repo }),
  revertCommit: (repo: string, hash: string) => invoke<OperationState>("revert_commit", { repo, hash }),
  resetTo: (repo: string, hash: string, mode: ResetMode) => invoke<string>("reset_to", { repo, hash, mode }),
  checkoutCommit: (repo: string, hash: string) => invoke<string>("checkout_commit", { repo, hash }),
  redateLoad: (repo: string, branch: string) => invoke<RedateSource>("redate_load", { repo, branch }),
  redateApply: (repo: string, branch: string, dates: NewDate[]) => invoke<string>("redate_apply", { repo, branch, dates }),
  resplitLoad: (repo: string, branch: string, base: string | null) =>
    invoke<ResplitSource>("resplit_load", { repo, branch, base }),
  resplitPreview: (repo: string, branch: string, baseRef: string, groups: ResplitGroup[]) =>
    invoke<GroupPreview[]>("resplit_preview", { repo, branch, baseRef, groups }),
  resplitCreate: (
    repo: string,
    branch: string,
    baseRef: string,
    base: string,
    groups: ResplitGroup[],
    deleteSource: boolean,
    mergeInto: string | null = null,
    moveOff = false,
    intoChildren = false,
  ) => invoke<string>("resplit_create", { repo, branch, baseRef, base, groups, deleteSource, mergeInto, moveOff, intoChildren }),
  mergePreview: (repo: string, source: string, target: string) =>
    invoke<MergePreview>("merge_preview", { repo, source, target }),
  /** Where the checked-out branch would conflict with others; takes a few seconds with many. */
  conflictRadar: (repo: string) => invoke<Radar>("conflict_radar", { repo }),
  mergeBranch: (repo: string, source: string, target: string, message: string) =>
    invoke<OperationState>("merge_branch", { repo, source, target, message }),
};
