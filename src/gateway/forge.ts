// Gateway: GitHub and GitLab: requests, pipelines, releases, avatars, author logins.
import { invoke } from "@tauri-apps/api/core";
import { listen } from "@tauri-apps/api/event";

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
  /** Who CODEOWNERS names for the changed files, those with the most first. */
  reviewers: Reviewer[];
}

/** Someone who can be asked to review a request. */
export interface Reviewer {
  /** The login, or `organization/team`. */
  name: string;
  /** A GitHub team rather than a person. */
  team: boolean;
  /** How many of the changed files they own. */
  files: number;
}

/** A commit author's account, for the picture. */
export interface Author {
  host: string;
  login: string;
}

/** A release's title and notes as the forge has them now. */
export interface ReleaseText {
  name: string;
  notes: string;
  /** GitHub only. */
  prerelease: boolean;
}

/** A release's new title and notes. */
export interface EditRelease extends ReleaseText {
  /** GitHub's id; 0 on GitLab, where the tag names the release. */
  id: number;
  tag: string;
}

export interface OutCommit {
  hash: string;
  subject: string;
  author: string;
}

/** Something in the lines that go out that looks like a credential; the value itself is masked. */
export interface Finding {
  /** What dismissing it remembers. */
  id: string;
  kind: string;
  path: string;
  line: number;
  commit: string;
  excerpt: string;
}

/** The lines around a finding, with the value in the clear. */
export interface SecretLines {
  above: string[];
  before: string;
  value: string;
  after: string;
  below: string[];
}

/** What a push would do, before it does (M42). */
export interface PushReceipt {
  branch: string;
  remote: string;
  remoteBranch: string;
  url: string;
  /** Where the remote is fetched from, when that is another place. */
  fetchUrl: string | null;
  login: string | null;
  newBranch: boolean;
  commits: OutCommit[];
  total: number;
  /** Only on the remote: a force push takes them off, a plain push is refused because of them. */
  theirs: OutCommit[];
  theirsTotal: number;
  /** The commit a force push insists the remote branch is still at. */
  lease: string | null;
  /** Large and binary files. */
  files: { path: string; size: number; binary: boolean; large: boolean }[];
  findings: Finding[];
  newCommits: number;
  scanned: number;
}

export const forgeApi = {
  forgeAvatar: (login: string, host?: string) => invoke<string | null>("forge_avatar", { login, host }),
  /** Accounts of the authors of these rows (`[hash, email]`), keyed by lower-case email. */
  authorLogins: (repo: string, rows: [string, string][]) =>
    invoke<Record<string, Author>>("author_logins", { repo, rows }),
  forgeStatus: (repo: string) => invoke<ForgeStatus>("forge_status", { repo }),
  cachedForgeStatus: (repo: string) => invoke<ForgeStatus | null>("cached_forge_status", { repo }),
  forgeSignInAgain: (repo: string) => invoke<null>("forge_sign_in_again", { repo }),
  /** Signs in as the repository's login; Git Credential Manager shows its window when it has to. */
  forgeSignIn: (repo: string) => invoke<null>("forge_sign_in", { repo }),
  /** What pushing a branch would do; `force`: replacing its upstream. */
  pushReceipt: (repo: string, branch: string, force: boolean) => invoke<PushReceipt>("push_receipt", { repo, branch, force }),
  /** Shows a finding of the receipt, unmasked. */
  secretLines: (repo: string, f: Finding) =>
    invoke<SecretLines>("secret_lines", { repo, commit: f.commit, path: f.path, line: f.line, id: f.id }),
  /** Whether the forge protects the branch it goes to; null when it cannot say. */
  branchProtected: (repo: string, branch: string, force: boolean) => invoke<boolean | null>("branch_protected", { repo, branch, force }),
  /** With `lease` it replaces the remote branch, only if that is still at this commit. */
  pushBranch: (repo: string, branch: string, lease: string | null = null) => invoke<string>("push_branch", { repo, branch, lease }),
  prDraft: (repo: string, head: string, base: string) => invoke<PrDraft>("pr_draft", { repo, head, base }),
  createPr: (repo: string, head: string, base: string, title: string, body: string, draft: boolean) =>
    invoke<PullRequest>("create_pr", { repo, head, base, title, body, draft }),
  /** Asks people (and GitHub teams, `organization/team`) to review a request. */
  askReviewers: (repo: string, number: number, names: string[]) => invoke<null>("ask_reviewers", { repo, number, names }),
  fetchRequestHead: (repo: string, number: number) => invoke<string>("fetch_request_head", { repo, number }),
  checkOutForkRequest: (repo: string, number: number) => invoke<string>("check_out_fork_request", { repo, number }),
  runPipelineAgain: (repo: string, id: number) => invoke<string>("run_pipeline_again", { repo, id }),
  pipelineChoices: (repo: string) => invoke<RunChoices>("pipeline_choices", { repo }),
  runPipeline: (repo: string, workflow: string | null, branch: string) => invoke<string>("run_pipeline", { repo, workflow, branch }),
  /** A pipeline file from a starter (GitHub: a workflow called `name`); its path in the work tree. */
  createWorkflow: (repo: string, name: string) => invoke<string>("create_workflow", { repo, name }),
  releaseDraft: (repo: string, tag: string) => invoke<ReleaseDraft>("release_draft", { repo, tag }),
  createRelease: (repo: string, release: NewRelease) => invoke<Release>("create_release", { repo, release }),
  releaseText: (repo: string, id: number, tag: string) => invoke<ReleaseText>("release_text", { repo, id, tag }),
  editRelease: (repo: string, edit: EditRelease) => invoke<Release>("edit_release", { repo, edit }),
  publishRelease: (repo: string, id: number) => invoke<Release>("publish_release", { repo, id }),
  deleteReleaseDraft: (repo: string, id: number) => invoke<null>("delete_release_draft", { repo, id }),
  attachReleaseFiles: (repo: string, attach: AttachFiles) => invoke<Release>("attach_release_files", { repo, attach }),
  checkReleaseFiles: (repo: string, tag: string, paths: string[]) =>
    invoke<AttachCheck>("check_release_files", { repo, tag, paths }),
  cancelReleaseUpload: () => invoke<null>("cancel_release_upload"),
  deleteReleaseFile: (repo: string, id: number, file: number) => invoke<Release>("delete_release_file", { repo, id, file }),
};

export const forgeEvents = {
  /** How far an upload to a release is. Resolves to the function that stops listening. */
  upload: (handler: (progress: UploadProgress) => void) => listen<UploadProgress>("release-upload", (e) => handler(e.payload)),
};
