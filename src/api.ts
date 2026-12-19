import { invoke } from "@tauri-apps/api/core";
import { t } from "@/i18n";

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

/** One worktree of the repository (`git worktree list`). */
export interface Worktree {
  path: string;
  /** The folder's name. */
  name: string;
  /** The checked-out branch; null when detached or bare. */
  branch: string | null;
  head: string | null;
  /** The repository's own folder; cannot be removed. */
  main: boolean;
  /** The worktree open in the app. */
  current: boolean;
  bare: boolean;
  /** Locked with `git worktree lock`: the reason, empty when none was given. */
  locked: string | null;
  /** The folder is gone. */
  missing: boolean;
  /** Uncommitted changes; null when the folder could not be read. */
  changes: number | null;
}

/** What tags the remotes had when last asked (`git ls-remote --tags`), and the local ones. */
export interface RemoteTags {
  /** Remote name to tag name to object. */
  remotes: Record<string, Record<string, string>>;
  /** Local tag name to object. */
  local: Record<string, string>;
  /** When the remotes were asked, unix seconds; 0 when never. */
  checked: number;
  /** Remotes that could not be reached on the last check. */
  errors: Record<string, string>;
}

/** A commit found by `searchCommits`. */
/** Graph search: the matching commits, in no order. */
export interface GraphSearch {
  hashes: string[];
  /** More commits matched than were asked for. */
  truncated: boolean;
}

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
  /** A shallow clone's history stops at this commit: its parents were not downloaded. */
  shallow?: boolean;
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
}

export type ResetMode = "soft" | "mixed" | "hard";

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

export interface DiffLine {
  kind: " " | "+" | "-";
  text: string;
  oldNo: number | null;
  newNo: number | null;
  noNewline: boolean;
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
}

export interface CommitFileDiff {
  path: string;
  section: Section;
  tooLarge: boolean;
  text: boolean;
  /** Set for merge commits: the parent the diff is against. */
  firstParent: string | null;
}

export interface FileDiff {
  path: string;
  staged: Section;
  unstaged: Section;
  untracked: boolean;
  tooLarge: boolean;
  lineStaging: boolean;
}

export interface Selection {
  hunk: number;
  id: string;
  lines: number[];
}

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
  commits: PlanCommit[];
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

/** What moving or copying one commit would run into, per target branch. */
export interface CommitTargetCheck {
  targets: { target: string; files: string[] }[];
  /** Move only: a later commit of the checked-out branch that would no longer apply. */
  replay: StepConflict | null;
  /** Move only: why the move refuses whatever the target (a merge follows the commit). */
  refusal: string | null;
}

/** One git command the app ran, as the backend logged it (masked). */
export interface GitCall {
  /** Milliseconds since the Unix epoch. */
  startedMs: number;
  durationMs: number;
  repo: string;
  args: string;
  /** null when git could not start or was killed. */
  exitCode: number | null;
  /** Changes refs, the index, the work tree or config; false for plain reads. */
  changes: boolean;
  output: string;
}

export interface SplitInfo {
  hash: string;
  subject: string;
  message: string;
}

export interface OperationState {
  kind: "none" | "rebase" | "merge" | "cherry-pick" | "revert";
  branch: string | null;
  conflicted: string[];
  split: SplitInfo | null;
  done: number;
  total: number;
  trackedChanges: number;
  untracked: number;
  undo: string | null;
  /** The undone operation Redo would apply again, while it can. */
  redo: string | null;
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

export interface BranchSuggestion {
  name: string;
  /** Oldest first. */
  commits: string[];
}

export type QueueAction =
  | { type: "Push"; branch: string; remote: string; expect: string; commit: string | null }
  | { type: "Commit"; branch: string; message: string; tree: string; parent: string | null };

export interface QueueItem {
  id: string;
  repo: string;
  label: string;
  action: QueueAction;
  /** Unix seconds. */
  due: number;
  created: number;
  state: "pending" | "running" | "done" | "failed";
  message: string | null;
  started: number | null;
  finished: number | null;
  group: string | null;
  step: number | null;
  steps: number | null;
}

export interface QueueState {
  items: QueueItem[];
  scheduler: { supported: boolean; active: boolean; error: string | null };
}

export interface QueueOutcome {
  id: string;
  repo: string;
  label: string;
  ok: boolean;
  message: string;
}

export interface DripSource {
  branch: string;
  remote: string;
  commits: { hash: string; subject: string; time: number }[];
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

export interface Profile {
  id: string;
  label: string;
  name: string;
  email: string;
  login: string;
  /** The host the login is on, e.g. github.com or gitlab.com. */
  host: string;
}

export interface Setting {
  value: string | null;
  scope: string | null;
}

export interface Identity {
  name: Setting;
  email: Setting;
  login: Setting;
  /** The host whose login is read: the repository's forge, else github.com. */
  host: string;
  profile: string | null;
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

/** A GitHub or GitLab account that was just signed in to, before it becomes a profile. */
export interface NewAccount {
  host: string;
  login: string;
  name: string;
  noreply: string;
  emails: string[];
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
  owners: string[];
  name: string;
  branch: string;
  remote: string;
}

/** Hash of the graph's pseudo row for uncommitted changes. */
export const WORK_TREE = "worktree";

export type ForgeKind = "github" | "gitlab";

/** The repository on GitHub or GitLab that a remote points to. */
export interface ForgeRepo {
  kind: ForgeKind;
  host: string;
  /** User or organization; on GitLab the namespace, which may hold subgroups. */
  owner: string;
  name: string;
  remote: string;
  webUrl: string;
}

export interface PullRequest {
  number: number;
  title: string;
  url: string;
  head: string;
  headSha: string;
  base: string;
  draft: boolean;
  author: string;
  /** The head branch lives in a fork; it is fetched as `pull/<n>/head` to show or check out. */
  fork: boolean;
  /** Where review stands. */
  review: ReviewState;
}

/** `changes`: changes requested; `waiting`: reviewers asked, no verdict yet. */
export type ReviewState = "approved" | "changes" | "waiting" | "none";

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

/** A GitHub workflow that can be started by hand (`workflow_dispatch`). */
export interface Workflow {
  /** Its file in .github/workflows, the API's id for it. */
  file: string;
  name: string;
}

/** What a new pipeline run can use: GitHub's manual workflows (none on GitLab), the forge's branches. */
export interface RunChoices {
  workflows: Workflow[];
  branches: string[];
  /** GitLab: .gitlab-ci.yml exists. */
  ciFile: boolean;
}

/** One pipeline run: a GitHub Actions workflow run or a GitLab pipeline. */
export interface Pipeline {
  id: number;
  number: number;
  /** The workflow's name (GitLab: the pipeline's name, else what started it). */
  name: string;
  branch: string;
  sha: string;
  state: PipelineState;
  url: string;
  /** ISO 8601. */
  startedAt: string;
  /** ISO 8601; its end once it has finished. */
  updatedAt: string;
}

export type PipelineState = "queued" | "running" | "waiting" | "success" | "failure" | "canceled" | "skipped";

export interface Release {
  /** GitHub's id; 0 on GitLab, where the tag names the release. */
  id: number;
  tag: string;
  name: string;
  draft: boolean;
  prerelease: boolean;
  /** Published, or made for a draft (ISO 8601). */
  date: string;
  url: string;
  /** The files handed out with it, without the forge's own source archives. */
  files: ReleaseFile[];
  /** Workflow runs or pipelines its tag started, newest first; read for drafts and the newest
   * release only. */
  runs: Pipeline[];
}

/** One file of a release: a GitHub asset or a GitLab asset link. */
export interface ReleaseFile {
  id: number;
  name: string;
  /** Bytes; null on GitLab, whose links do not say. */
  size: number | null;
  /** Downloads so far; null on GitLab. */
  downloads: number | null;
  url: string;
}

/** Files from this computer to attach to a draft release. */
export interface AttachFiles {
  /** The release (GitHub's id). */
  id: number;
  paths: string[];
  /** Replace files of the same name; otherwise such a name is refused. */
  replace: boolean;
  /** Add a SHA256SUMS file listing the files sent. */
  checksums: boolean;
}

/** A file picked to attach, as the attach check sees it. */
export interface LocalFile {
  path: string;
  name: string;
  size: number;
  /** Last changed before the tag's commit was made. */
  older: boolean;
}

/** Whether picked files can be built from the tag: HEAD is its commit, nothing tracked changed. */
export interface AttachCheck {
  headIsTag: boolean;
  dirty: boolean;
  files: LocalFile[];
}

/** How far an upload is (the `release-upload` event). */
export interface UploadProgress {
  file: string;
  /** Its place among the files (from 0), and how many there are. */
  index: number;
  count: number;
  sent: number;
  total: number;
}

export interface ReleaseDraft {
  previous: string | null;
  notes: string;
  commits: number;
  /** The forge remote has the tag; when not, it is pushed first. */
  onRemote: boolean;
  remote: string;
  /** GitHub keeps new releases as drafts; GitLab publishes them right away. */
  drafts: boolean;
}

export interface NewRelease {
  tag: string;
  name: string;
  notes: string;
  prerelease: boolean;
  publish: boolean;
  /** GitLab: files sent to the package registry before the release is made, then linked. */
  files?: string[];
  checksums?: boolean;
}

export interface Checks {
  state: "success" | "failure" | "pending" | "none";
  passed: number;
  failed: number;
  pending: number;
  url: string | null;
}

export interface BranchChecks {
  branch: string;
  sha: string;
  checks: Checks;
}

export interface ForgeStatus {
  repo: ForgeRepo | null;
  login: string | null;
  prs: PullRequest[];
  checks: BranchChecks[];
  /** The repository's default branch on the forge. */
  defaultBranch: string | null;
  error: string | null;
  /** When requests and checks were read (Unix seconds). */
  fetchedAt: number | null;
  /** They come from the copy saved on disk, not from the forge just now. */
  stale: boolean;
  /** Recent runs on the checked-out and the default branch, newest first. */
  pipelines?: Pipeline[];
  /** Releases, newest first. */
  releases?: Release[];
  /** Why pipelines or releases could not be loaded. */
  extrasError?: string | null;
}

export interface PrDraft {
  title: string;
  body: string;
  commits: number;
  unpushed: number;
  onRemote: boolean;
  remote: string;
}

export type IdeKind = "jetBrains" | "vsCode" | "zed" | "sublime" | "custom";

export interface Ide {
  id: string;
  name: string;
  kind: IdeKind;
  version: string | null;
  path: string;
}

export interface IdeChoice {
  id: string;
  name: string;
  path: string | null;
  command: string | null;
}

/** The `repo-changed` event: what changed in the open repository outside the app. */
export interface RepoChange {
  repo: string;
  /** Branches, HEAD or an operation's state: reload everything. */
  refs: boolean;
  /** Files or the index: reload the changes only. */
  worktree: boolean;
}

export type ThemePref = "system" | "light" | "dark";
/** The colour palette (src/palettes.css); "classic" is the one the app started with. */
export type PalettePref = "classic" | "graphite" | "paper" | "harbor" | "violet";

export interface Settings {
  staleDays: number;
  refreshOnFocus: boolean;
  githubOnFocus: boolean;
  /** Fetch every remote this often while the window has focus; 0 turns automatic fetching off. */
  fetchMinutes: number;
  /** Days deleted branches and dropped stashes stay in the Archive; 0 keeps them. */
  archiveDays: number;
  theme: ThemePref;
  palette: PalettePref;
  ide: IdeChoice | null;
  repoIde: Record<string, IdeChoice>;
  /** Default branch, naming and layout per repository, keyed by its path. */
  repoBranching: Record<string, RepoBranching>;
  /** Authors' GitHub pictures in the graph; initials only when off. */
  authorPictures: boolean;
  /** Stashes as rows of their own in the graph. */
  graphStashes: boolean;
  /** How much goes into the log files; empty means the build's default. */
  logLevel: LogLevel;
  /** Hosts other than github.com and gitlab.com, and what runs there. */
  forgeHosts: Record<string, ForgeKind>;
  /** Offer to report crashes and uncaught errors; nothing is sent without the user seeing it. */
  offerReports: boolean;
  /** Look for newer versions of Git Manager and git now and then. */
  checkUpdates: boolean;
  /** At start, offer to install missing tools and newer versions found. */
  askAtStartup: boolean;
  /** Which releases the update check offers: pre-releases too, full ones only, or "" for the build's default. */
  releaseChannel: "" | "pre" | "stable";
  /** The whole window's zoom, 1 for 100 %. */
  zoom: number;
}

/** A tool Git Manager runs (Settings › Updates). */
export interface Tool {
  id: "git" | "gcm";
  name: string;
  purpose: string;
  /** Null when it is missing. */
  version: string | null;
  path: string | null;
  latest: string | null;
  outdated: boolean;
  /** git is GitHub Desktop's own copy: installing Git is offered. */
  desktopCopy: boolean;
  /** Git Manager can install or update it itself. */
  canInstall: boolean;
  /** Where to get it by hand. */
  page: string;
}

/** This build's version and the newest release. */
export interface AppVersion {
  version: string;
  latest: string | null;
  outdated: boolean;
  url: string | null;
  error: string | null;
}

export interface UpdateStatus {
  tools: Tool[];
  app: AppVersion;
}

export type LogLevel = "" | "error" | "warn" | "info" | "debug" | "trace";

export type LayoutKind = "" | "simple" | "environments" | "timeboxed" | "custom";
export type Period = "" | "day" | "week" | "sprint";

/** The long-lived branches of a repository; which fields count depends on `kind`. */
export interface BranchLayout {
  kind: LayoutKind;
  /** Where feature branches merge; empty means the default branch. */
  integration: string;
  testing: string;
  production: string;
  period: Period;
  sprintDays: number;
  /** First day of sprint 1, YYYY-MM-DD. */
  sprintStart: string;
}

export interface RepoBranching {
  /** Chosen by hand; empty means detect. */
  defaultBranch: string;
  /** `{type}` and `{name}` are filled in; empty means `{type}/{name}`. */
  pattern: string;
  /** Words kept in `{name}`; 0 means 4. */
  words: number;
  layout: BranchLayout;
}

export interface ResolvedIde {
  choice: IdeChoice | null;
  source: "repo" | "default" | "detected" | "none";
}

export interface AboutInfo {
  version: string;
  gitVersion: string;
  configDir: string;
  /** Where the log files are. */
  logDir: string;
}

/** A panic of the backend, recorded by the panic hook and offered for a report at the next start. */
export interface Crash {
  /** ISO 8601 UTC. */
  at: string;
  version: string;
  os: string;
  thread: string;
  location: string;
  message: string;
  backtrace: string;
}

/** What a report can say about the app and the computer; `log` is masked and empty unless asked for. */
export interface ReportContext {
  version: string;
  os: string;
  gitVersion: string;
  log: string;
}

/** An issue filed from the feedback dialog. */
export interface SentReport {
  number: number;
  url: string;
}

/** The start of the error of a read that needs file contents a partial clone has not downloaded (`git::NOT_DOWNLOADED`). */
export const NOT_DOWNLOADED = "not-downloaded";

export const api = {
  listRepos: () => invoke<RepoEntry[]>("list_repos"),
  addRepo: (path: string) => invoke<RepoEntry[]>("add_repo", { path }),
  removeRepo: (path: string) => invoke<RepoEntry[]>("remove_repo", { path }),
  listBranches: (repo: string) => invoke<BranchInfo>("list_branches", { repo }),
  listWorktrees: (repo: string) => invoke<Worktree[]>("list_worktrees", { repo }),
  /** `git status` lines of a worktree, shown before removing it; ignored files last, as `!! path`. */
  worktreeChanges: (path: string) => invoke<string[]>("worktree_changes", { path }),
  worktreeDefaultPath: (repo: string, name: string) => invoke<string>("worktree_default_path", { repo, name }),
  addWorktree: (repo: string, path: string, start: string, newBranch: string | null) =>
    invoke<string>("add_worktree", { repo, path, start, newBranch }),
  /** `seen`: the changes the user was shown; removal stops if they differ now. */
  removeWorktree: (repo: string, path: string, force: boolean, seen: string[] = []) =>
    invoke<string>("remove_worktree", { repo, path, force, seen }),
  pruneWorktrees: (repo: string) => invoke<string>("prune_worktrees", { repo }),
  /** The cached answer of the remotes; no network. */
  remoteTags: (repo: string) => invoke<RemoteTags>("remote_tags", { repo }),
  /** Asks every remote for its tags. */
  refreshRemoteTags: (repo: string) => invoke<RemoteTags>("refresh_remote_tags", { repo }),
  tagNameProblem: (repo: string, name: string) => invoke<string | null>("tag_name_problem", { repo, name }),
  createTag: (repo: string, name: string, target: string, message: string) =>
    invoke<string>("create_tag", { repo, name, target, message }),
  deleteTag: (repo: string, name: string) => invoke<string>("delete_tag", { repo, name }),
  pushTag: (repo: string, remote: string, name: string) => invoke<string>("push_tag", { repo, remote, name }),
  pushAllTags: (repo: string, remote: string) => invoke<string>("push_all_tags", { repo, remote }),
  deleteRemoteTag: (repo: string, remote: string, name: string) => invoke<string>("delete_remote_tag", { repo, remote, name }),
  /** A page of the graph; see `GraphRequest` and `GraphPage`. */
  loadGraph: (repo: string, req: GraphRequest, folded: string[], stashes: boolean) =>
    invoke<GraphPage>("load_graph", {
      repo,
      want: req.want,
      haveKey: req.have?.key ?? null,
      haveRows: req.have?.rows ?? null,
      until: req.until ?? null,
      folded,
      stashes,
    }),
  /** Commits whose message or author contains the text, or that it names by SHA; newest first. */
  searchCommits: (repo: string, query: string, limit?: number) =>
    invoke<CommitHit[]>("search_commits", { repo, query, limit }),
  /** Files tracked in the index, repository-relative. */
  listFiles: (repo: string) => invoke<string[]>("list_files", { repo }),
  graphSearch: (repo: string, query: string, diffs: boolean, limit?: number) =>
    invoke<GraphSearch>("graph_search", { repo, query, diffs, limit }),
  commitDetail: (repo: string, hash: string) =>
    invoke<CommitDetail>("commit_detail", { repo, hash }),
  cleanupCandidates: (repo: string, staleDays: number) =>
    invoke<Candidates>("cleanup_candidates", { repo, staleDays }),
  deleteBranches: (repo: string, targets: Target[]) =>
    invoke<Outcome[]>("delete_branches", { repo, targets }),
  restoreBranch: (repo: string, target: Target) =>
    invoke<string>("restore_branch", { repo, target }),
  fetchAll: (repo: string) => invoke<string>("fetch_all", { repo }),
  /**
   * Fetches without being asked: every remote with `full`, else only remotes whose branches moved
   * (a quick `ls-remote` first). True when a remote-tracking branch changed. Skips quietly while
   * an operation, `index.lock` or another fetch is in the way.
   */
  backgroundFetch: (repo: string, full: boolean) => invoke<boolean>("background_fetch", { repo, full }),
  /** Watches the repository for outside changes; `repo-changed` events follow. */
  watchRepo: (repo: string) => invoke<void>("watch_repo", { repo }),
  unwatchRepo: () => invoke<void>("unwatch_repo"),
  workingStatus: (repo: string) => invoke<FileStatus[]>("working_status", { repo }),
  /** Fails with an error starting with `NOT_DOWNLOADED` in a partial clone that lacks the contents, unless `download`. */
  commitFileDiff: (repo: string, hash: string, path: string, oldPath: string | null, download = false) =>
    invoke<CommitFileDiff>("commit_file_diff", { repo, hash, path, oldPath, download }),
  fileDiff: (repo: string, path: string, untracked: boolean) =>
    invoke<FileDiff>("file_diff", { repo, path, untracked }),
  applyLines: (repo: string, path: string, untracked: boolean, section: "staged" | "unstaged", selections: Selection[]) =>
    invoke<void>("apply_lines", { repo, path, untracked, section, selections }),
  stageFiles: (repo: string, paths: string[]) => invoke<void>("stage_files", { repo, paths }),
  unstageFiles: (repo: string, paths: string[]) => invoke<void>("unstage_files", { repo, paths }),
  commit: (repo: string, message: string) => invoke<string>("commit", { repo, message }),
  /** The name a new branch for this subject gets, unique among the local branches. */
  branchNameFor: (repo: string, subject: string) => invoke<string>("branch_name_for", { repo, subject }),
  branchNamePreview: (pattern: string, words: number, subjects: string[]) =>
    invoke<string[]>("branch_name_preview", { pattern, words, subjects }),
  /** Branches whose commits fall into several independent groups, with the count. */
  branchGroups: (repo: string, branches: string[]) => invoke<[string, number][]>("branch_groups", { repo, branches }),
  reshapeLoad: (repo: string, base: string | null) => invoke<Plan>("reshape_load", { repo, base }),
  reshapeApply: (repo: string, branch: string, base: string, steps: Step[], label: string) =>
    invoke<OperationState>("reshape_apply", { repo, branch, base, steps, label }),
  operationState: (repo: string) => invoke<OperationState>("operation_state", { repo }),
  operationContinue: (repo: string) => invoke<OperationState>("operation_continue", { repo }),
  operationAbort: (repo: string) => invoke<OperationState>("operation_abort", { repo }),
  undoLast: (repo: string) => invoke<string>("undo_last", { repo }),
  redoLast: (repo: string) => invoke<string>("redo_last", { repo }),
  /** The Archive, newest first; prunes entries older than `keepDays` (0 keeps them). */
  archiveList: (repo: string, keepDays: number) => invoke<Archived[]>("archive_list", { repo, keepDays }),
  archiveRestore: (repo: string, refName: string) => invoke<string>("archive_restore", { repo, refName }),
  archiveForget: (repo: string, refName: string) => invoke<string>("archive_forget", { repo, refName }),
  branchNameProblem: (repo: string, name: string, except: string | null) =>
    invoke<string | null>("branch_name_problem", { repo, name, except }),
  createBranch: (repo: string, name: string, start: string, switchTo: boolean, parent: string | null = null) =>
    invoke<string>("create_branch", { repo, name, start, switch: switchTo, parent }),
  setBranchParent: (repo: string, branch: string, parent: string | null) =>
    invoke<null>("set_branch_parent", { repo, branch, parent }),
  /** Whether the auto brancher picks the branch for commits on it; null goes back to on. */
  setBranchOff: (repo: string, branch: string, on: boolean | null) => invoke<null>("set_branch_off", { repo, branch, on }),
  renameBranch: (repo: string, old: string, name: string) => invoke<string>("rename_branch", { repo, old, new: name }),
  deleteBranch: (repo: string, name: string) => invoke<string>("delete_branch", { repo, name }),
  commitContext: (repo: string, hash: string) => invoke<CommitContext>("commit_context", { repo, hash }),
  moveCommit: (repo: string, hash: string, target: string) => invoke<string>("move_commit", { repo, hash, target }),
  copyCommit: (repo: string, hash: string, target: string) =>
    invoke<OperationState>("copy_commit", { repo, hash, target }),
  checkCommitTargets: (repo: string, hash: string, targets: string[], moving: boolean) =>
    invoke<CommitTargetCheck>("check_commit_targets", { repo, hash, targets, moving }),
  checkRevert: (repo: string, hash: string) => invoke<string[]>("check_revert", { repo, hash }),
  checkReshape: (repo: string, base: string, steps: Step[]) =>
    invoke<StepConflict | null>("check_reshape", { repo, base, steps }),
  revertCommit: (repo: string, hash: string) => invoke<OperationState>("revert_commit", { repo, hash }),
  resetTo: (repo: string, hash: string, mode: ResetMode) => invoke<string>("reset_to", { repo, hash, mode }),
  checkoutCommit: (repo: string, hash: string) => invoke<string>("checkout_commit", { repo, hash }),
  addForgeAccount: (host: string, login: string) => invoke<NewAccount>("add_forge_account", { host, login }),
  forgeAvatar: (login: string, host?: string) => invoke<string | null>("forge_avatar", { login, host }),
  /** GitHub logins for the authors of these rows (`[hash, email]`), keyed by lower-case email. */
  authorLogins: (repo: string, rows: [string, string][]) =>
    invoke<Record<string, string>>("author_logins", { repo, rows }),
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
  publishInfo: (repo: string, login: string) => invoke<PublishInfo>("publish_info", { repo, login }),
  publishRepo: (repo: string, login: string, owner: string, name: string, description: string, isPrivate: boolean) =>
    invoke<{ message: string; url: string }>("publish_repo", { repo, login, owner, name, description, private: isPrivate }),
  pullCheck: (repo: string) => invoke<Divergence>("pull_check", { repo }),
  pull: (repo: string, mode: "ff" | "merge" | "rebase") => invoke<string>("pull", { repo, mode }),
  /** Fast-forward a branch that is not checked out to its upstream, without switching. */
  pullBranch: (repo: string, branch: string) => invoke<string>("pull_branch", { repo, branch }),
  updateCheck: (repo: string, base: string) => invoke<Divergence>("update_check", { repo, base }),
  updateFrom: (repo: string, base: string, mode: "merge" | "rebase") => invoke<string>("update_from", { repo, base, mode }),
  stashList: (repo: string) => invoke<Stash[]>("stash_list", { repo }),
  stashSave: (repo: string, message: string, untracked: boolean) => invoke<Stash>("stash_save", { repo, message, untracked }),
  stashApply: (repo: string, hash: string, pop: boolean) => invoke<string>("stash_apply", { repo, hash, pop }),
  stashDrop: (repo: string, hash: string) => invoke<Stash>("stash_drop", { repo, hash }),
  stashRestore: (repo: string, hash: string, message: string, branch: string | null) =>
    invoke<string>("stash_restore", { repo, hash, message, branch }),
  queueList: () => invoke<QueueState>("queue_list"),
  queuePush: (repo: string, branch: string, due: number) => invoke<QueueState>("queue_push", { repo, branch, due }),
  dripSource: (repo: string, branch: string) => invoke<DripSource>("drip_source", { repo, branch }),
  queueDrip: (repo: string, branch: string, dues: number[]) => invoke<QueueState>("queue_drip", { repo, branch, dues }),
  queueCommit: (repo: string, message: string, due: number) => invoke<QueueState>("queue_commit", { repo, message, due }),
  queueCancel: (id: string, rest: boolean) => invoke<QueueState>("queue_cancel", { id, rest }),
  queueRunNow: (id: string) => invoke<QueueOutcome[]>("queue_run_now", { id }),
  queueClearFinished: () => invoke<QueueState>("queue_clear_finished"),
  redateLoad: (repo: string, branch: string) => invoke<RedateSource>("redate_load", { repo, branch }),
  redateApply: (repo: string, branch: string, dates: NewDate[]) => invoke<string>("redate_apply", { repo, branch, dates }),
  suggestMessage: (repo: string) => invoke<Suggestion>("suggest_message", { repo }),
  /** What Commit would do with what is staged, or with every change when nothing is. */
  commitPlan: (repo: string, options: PlanOptions) => invoke<CommitPlan>("commit_plan", { repo, options }),
  /** Stage only the first commit the split suggests (from every change); returns its message. */
  commitPlanStage: (repo: string) => invoke<Suggestion>("commit_plan_stage", { repo }),
  commitPlanMessage: (repo: string, units: string[]) => invoke<Suggestion>("commit_plan_message", { repo, units }),
  /** Write the commits and branches in one undoable step. Only lanes that get commits matter. */
  commitPlanApply: (repo: string, commits: PlannedCommit[], lanes: LaneChoice[], mergeBack: boolean) =>
    invoke<string>("commit_plan_apply", { repo, commits, lanes, mergeBack }),
  suggestBranches: (repo: string, commits: string[]) => invoke<BranchSuggestion[]>("suggest_branches", { repo, commits }),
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
  mergeBranch: (repo: string, source: string, target: string, message: string) =>
    invoke<OperationState>("merge_branch", { repo, source, target, message }),
  switchBranch: (repo: string, branch: string) => invoke<null>("switch_branch", { repo, branch }),
  listProfiles: () => invoke<Profile[]>("list_profiles"),
  saveProfile: (profile: Profile) => invoke<Profile[]>("save_profile", { profile }),
  deleteProfile: (id: string) => invoke<Profile[]>("delete_profile", { id }),
  repoIdentity: (repo: string) => invoke<Identity>("repo_identity", { repo }),
  useProfile: (repo: string, id: string) => invoke<Identity>("use_profile", { repo, id }),
  forgeStatus: (repo: string) => invoke<ForgeStatus>("forge_status", { repo }),
  cachedForgeStatus: (repo: string) => invoke<ForgeStatus | null>("cached_forge_status", { repo }),
  forgeSignInAgain: (repo: string) => invoke<null>("forge_sign_in_again", { repo }),
  /** Signs in as the repository's login; Git Credential Manager shows its window when it has to. */
  forgeSignIn: (repo: string) => invoke<null>("forge_sign_in", { repo }),
  removeLock: (repo: string, lock: string) => invoke<null>("remove_lock", { repo, lock }),
  pushBranch: (repo: string, branch: string) => invoke<string>("push_branch", { repo, branch }),
  prDraft: (repo: string, head: string, base: string) => invoke<PrDraft>("pr_draft", { repo, head, base }),
  createPr: (repo: string, head: string, base: string, title: string, body: string, draft: boolean) =>
    invoke<PullRequest>("create_pr", { repo, head, base, title, body, draft }),
  fetchRequestHead: (repo: string, number: number) => invoke<string>("fetch_request_head", { repo, number }),
  checkOutForkRequest: (repo: string, number: number) => invoke<string>("check_out_fork_request", { repo, number }),
  runPipelineAgain: (repo: string, id: number) => invoke<string>("run_pipeline_again", { repo, id }),
  pipelineChoices: (repo: string) => invoke<RunChoices>("pipeline_choices", { repo }),
  runPipeline: (repo: string, workflow: string | null, branch: string) => invoke<string>("run_pipeline", { repo, workflow, branch }),
  /** A pipeline file from a starter (GitHub: a workflow called `name`); its path in the work tree. */
  createWorkflow: (repo: string, name: string) => invoke<string>("create_workflow", { repo, name }),
  releaseDraft: (repo: string, tag: string) => invoke<ReleaseDraft>("release_draft", { repo, tag }),
  createRelease: (repo: string, release: NewRelease) => invoke<Release>("create_release", { repo, release }),
  publishRelease: (repo: string, id: number) => invoke<Release>("publish_release", { repo, id }),
  deleteReleaseDraft: (repo: string, id: number) => invoke<null>("delete_release_draft", { repo, id }),
  attachReleaseFiles: (repo: string, attach: AttachFiles) => invoke<Release>("attach_release_files", { repo, attach }),
  checkReleaseFiles: (repo: string, tag: string, paths: string[]) =>
    invoke<AttachCheck>("check_release_files", { repo, tag, paths }),
  cancelReleaseUpload: () => invoke<null>("cancel_release_upload"),
  deleteReleaseFile: (repo: string, id: number, file: number) => invoke<Release>("delete_release_file", { repo, id, file }),
  getSettings: () => invoke<Settings>("get_settings"),
  saveSettings: (settings: Settings) => invoke<Settings>("save_settings", { settings }),
  detectIdes: (rescan = false) => invoke<Ide[]>("detect_ides", { rescan }),
  resolveIde: (repo: string) => invoke<ResolvedIde>("resolve_ide", { repo }),
  testIde: (repo: string, choice: IdeChoice) => invoke<null>("test_ide", { repo, choice }),
  aboutInfo: () => invoke<AboutInfo>("about_info"),
  /** The tools and, `online`, newer versions; `force` asks GitHub again. */
  updateStatus: (online: boolean, force = false) => invoke<UpdateStatus>("update_status", { online, force }),
  /** Installs or updates a tool; returns what happened. */
  installTool: (id: Tool["id"]) => invoke<string>("install_tool", { id }),
  /** Writes a line to the backend's log file. Never throws. */
  gitLog: () => invoke<GitCall[]>("git_log"),
  openLogFolder: () => invoke<void>("open_log_folder"),
  logFrontend: (level: "error" | "warn" | "info", message: string) =>
    invoke<void>("log_frontend", { level, message }).catch(() => undefined),
  takeCrashReports: () => invoke<Crash[]>("take_crash_reports"),
  reportContext: (logLines: number) => invoke<ReportContext>("report_context", { logLines }),
  sendFeedback: (login: string, title: string, body: string) =>
    invoke<SentReport>("send_feedback", { login, title, body }),
  openInIde: (repo: string, file?: string, line?: number) =>
    invoke<null>("open_in_ide", { repo, file: file ?? null, line: line ?? null }),
};

/** The git command a deletion runs, shown before the user confirms. */
export function describeDeletion(x: Target): string {
  return x.kind === "remote" ? `git push ${x.remote} --delete ${x.branch}` : `git branch -D ${x.branch}`;
}

/** "just now", "5 minutes ago", "2 years ago". */
export function relativeTime(unix: number): string {
  const s = Math.max(0, Date.now() / 1000 - unix);
  const steps: [number, "second" | "minute" | "hour" | "day" | "month" | "year"][] = [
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
      if (unit === "second") return t("time.justNow");
      return t(`time.unitsAgo.${unit}`, n);
    }
    value /= size;
  }
  return "";
}

/** Date and time in the locale's short form, for the graph's date column. */
export function shortDateTime(unix: number): string {
  return new Date(unix * 1000).toLocaleString(undefined, { dateStyle: "short", timeStyle: "short" });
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

/** The start of the error of a request whose account has no stored sign-in (`auth::NOT_SIGNED_IN`). */
export const NOT_SIGNED_IN = "not-signed-in: ";

/** Whether `err` says the account is not signed in; Sign in is offered next to it. */
export const notSignedIn = (err: string | null | undefined) => !!err?.startsWith(NOT_SIGNED_IN);

/** The start of the line naming a lock file a git program that stopped left behind (`git::LOCKED`). */
export const LOCKED = "locked: ";

/** The lock file `err` names as left behind; Remove lock file is offered next to it. */
export const lockedFile = (err: string | null | undefined) =>
  err?.split("\n").find((l) => l.startsWith(LOCKED))?.slice(LOCKED.length).trim() || null;

/** An error as shown: without the marker of a missing sign-in (which may follow an account's
 * name), and without the line naming a lock file left behind (shown by RemoveLockButton). */
export const shownError = (err: string) =>
  err
    .replace(NOT_SIGNED_IN, "")
    .split("\n")
    .filter((l) => !l.startsWith(LOCKED))
    .join("\n");

export function errorText(e: unknown): string {
  return typeof e === "string" ? e : e instanceof Error ? e.message : JSON.stringify(e);
}
