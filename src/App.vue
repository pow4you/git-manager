<script setup lang="ts">
import { computed, onBeforeUnmount, onMounted, ref, watch } from "vue";
import { open as openDialog } from "@tauri-apps/plugin-dialog";
import { openUrl } from "@tauri-apps/plugin-opener";
import { getCurrentWebview } from "@tauri-apps/api/webview";
import { listen } from "@tauri-apps/api/event";
import type { DropDetail } from "./drag";
import DragGhost from "./components/DragGhost.vue";
import type {
  Branch,
  BranchInfo,
  CommitDetail as Detail,
  FileStatus,
  GithubStatus,
  Graph,
  Identity,
  OperationState,
  PullRequest,
  FileChange,
  AddedRepo,
  Divergence,
  RefLabel,
  RepoEntry,
  Stash,
  Row,
  Settings,
  StepAction,
} from "./api";
import { api, errorText, WORK_TREE } from "./api";
import type { QueueOutcome, QueueState } from "./api";
import ContextMenu from "./components/ContextMenu.vue";
import BranchDialog from "./components/BranchDialog.vue";
import CommitTargetDialog from "./components/CommitTargetDialog.vue";
import ConfirmDialog from "./components/ConfirmDialog.vue";
import WorkTreeDetail from "./components/WorkTreeDetail.vue";
import SyncDialog from "./components/SyncDialog.vue";
import StashDialog from "./components/StashDialog.vue";
import AvatarImg from "./components/AvatarImg.vue";
import NewRepoDialog from "./components/NewRepoDialog.vue";
import CloneDialog from "./components/CloneDialog.vue";
import PublishDialog from "./components/PublishDialog.vue";
import type { MenuEntry } from "./menus";
import { branchItems, commitItems, dropCommitItems } from "./menus";
import RepoSwitcher from "./components/RepoSwitcher.vue";
import BranchSidebar from "./components/BranchSidebar.vue";
import GraphView from "./components/GraphView.vue";
import CommitDetail from "./components/CommitDetail.vue";
import CleanupDialog from "./components/CleanupDialog.vue";
import ChangesView from "./components/ChangesView.vue";
import ReshapeDialog from "./components/ReshapeDialog.vue";
import ResplitDialog from "./components/ResplitDialog.vue";
import ParentDialog from "./components/ParentDialog.vue";
import SplitDialog from "./components/SplitDialog.vue";
import QueueView from "./components/QueueView.vue";
import ScheduleDialog from "./components/ScheduleDialog.vue";
import RedateDialog from "./components/RedateDialog.vue";
import MergeDialog from "./components/MergeDialog.vue";
import { SettingsIcon } from "lucide-vue-next";
import SettingsView from "./components/SettingsView.vue";
import DiffView from "./components/DiffView.vue";
import type { CommitFileRef } from "./components/DiffView.vue";
import type { SettingsSection } from "./components/SettingsView.vue";
import { ideName } from "./ide";
import { setTheme } from "./theme";
import { useEscapeLayer } from "./layers";
import CreatePrDialog from "./components/CreatePrDialog.vue";
import { branchingFor, resolveRoles } from "./layout";

const repos = ref<RepoEntry[]>([]);
const current = ref<RepoEntry | null>(null);
const branchInfo = ref<BranchInfo | null>(null);
const graph = ref<Graph | null>(null);
const selected = ref<string | null>(null);
const detail = ref<Detail | null>(null);
const detailLoading = ref(false);
const loading = ref(false);
const fetching = ref(false);
const error = ref<string | null>(null);
const showCleanup = ref(false);
const settings = ref<Settings>({
  staleDays: 90,
  refreshOnFocus: true,
  githubOnFocus: true,
  theme: (localStorage.getItem("theme") as Settings["theme"] | null) ?? "system",
  ide: null,
  repoIde: {},
  repoBranching: {},
});
const staleDays = computed(() => settings.value.staleDays);
const settingsSection = ref<SettingsSection>("general");
const graphView = ref<InstanceType<typeof GraphView> | null>(null);
const files = ref<FileStatus[]>([]);
type View = "changes" | "history" | "queue" | "settings";
const savedView = localStorage.getItem("view");
const view = ref<View>(savedView === "changes" || savedView === "queue" ? savedView : "history");
// Bumped on every refresh so the open diff reloads too.
const version = ref(0);
const op = ref<OperationState | null>(null);
const opBusy = ref(false);
// `undefined` = closed; `null` = branch since it left the default branch; a revision = from there.
const reshapeBase = ref<string | null | undefined>(undefined);
const resplitBranch = ref<string | null>(null);
/** How the resplit board opens: from a base other than the default, with "Move the commits off". */
const resplitOpts = ref<{ base?: string | null; moveOff?: boolean; intoChildren?: boolean }>({});
function openResplit(branch: string, opts: { base?: string | null; moveOff?: boolean; intoChildren?: boolean } = {}) {
  resplitOpts.value = opts;
  resplitBranch.value = branch;
}
/** HEAD when the splitter opened, so its commits can be moved to branches afterwards. */
let splitBase: string | null = null;
const splitOpen = ref(false);
const schedule = ref<{ mode: "push" | "drip" | "commit"; branch: string; message?: string } | null>(null);
const redateBranch = ref<string | null>(null);
const queue = ref<QueueState | null>(null);
const queueCount = computed(() => queue.value?.items.filter((i) => i.state !== "done").length ?? 0);
const changesView = ref<{ clearMessage: () => void } | null>(null);
let unlistenQueue: (() => void) | null = null;
const mergeRequest = ref<{ source: string; target: string } | null>(null);
const notice = ref<string | null>(null);
const noticeUrl = ref<string | null>(null);
const identity = ref<Identity | null>(null);
const github = ref<GithubStatus | null>(null);
const githubLoading = ref(false);
const prBranch = ref<string | null>(null);
let githubLoadedAt = 0;
/** Reshape opened from a shortcut: one commit's action, or a new order from dragging in the graph. */
interface ReshapePreset {
  hash?: string;
  action?: StepAction;
  /** Commits oldest first. */
  order?: string[];
}
const reshapePreset = ref<ReshapePreset | null>(null);
/** A folder from Explorer is being dragged over the window. */
const folderDrop = ref(false);
let unlistenDragDrop: (() => void) | null = null;
const stashes = ref<Stash[]>([]);
const syncDialog = ref<{ mode: "pull" | "update"; info: Divergence; bases?: string[] } | null>(null);
const showStash = ref(false);
const showNewRepo = ref(false);
const showClone = ref(false);
const showPublish = ref(false);
/** A button next to the notice; shown only while that notice is. */
const noticeAction = ref<{ for: string; label: string; run: () => void } | null>(null);
const ctxMenu = ref<{ x: number; y: number; title: string; items: MenuEntry[] } | null>(null);
const branchDialog = ref<
  { mode: "create"; start: string; commitLabel?: string; subject?: string; parent?: string } | { mode: "rename"; from: string } | null
>(null);
/** The branch whose parent branch is being picked. */
const parentDialog = ref<string | null>(null);
const targetDialog = ref<{ mode: "move" | "copy"; hash: string; subject: string } | null>(null);
const confirm = ref<{
  title: string;
  message: string;
  warning?: string;
  command?: string;
  confirmLabel: string;
  danger?: boolean;
  note?: string;
  run: () => void;
} | null>(null);
const dialogOpen = computed(
  () =>
    showCleanup.value ||
    reshapeBase.value !== undefined ||
    !!resplitBranch.value ||
    splitOpen.value ||
    !!schedule.value ||
    !!redateBranch.value ||
    !!mergeRequest.value ||
    !!prBranch.value ||
    !!branchDialog.value ||
    !!parentDialog.value ||
    !!targetDialog.value ||
    !!confirm.value ||
    !!syncDialog.value ||
    showStash.value ||
    showNewRepo.value ||
    showClone.value ||
    showPublish.value,
);
const localBranches = computed(
  () => branchInfo.value?.branches.filter((b) => b.kind === "local").map((b) => b.branch) ?? [],
);

watch(() => settings.value.theme, setTheme);

// Settings is not restored on start; the app opens on the last of Changes or History.
watch(view, (v) => v !== "settings" && localStorage.setItem("view", v));

async function saveSettings(next: Settings) {
  try {
    settings.value = await api.saveSettings(next);
    void loadIdeName();
  } catch (e) {
    error.value = errorText(e);
  }
}

/** Label for every "Open in ..." button: the IDE this repo opens in. */
async function loadIdeName() {
  const repo = current.value;
  if (!repo) return;
  try {
    const r = await api.resolveIde(repo.path);
    if (current.value?.path === repo.path) ideName.value = r.choice?.name ?? "IDE";
  } catch {
    ideName.value = "IDE";
  }
}

// Settings opens in place of the main panes and closes again from the toolbar button, Escape,
// or a click anywhere outside it. Unsaved edits block closing until saved or discarded.
const previousView = ref<"changes" | "history" | "queue">("history");
const settingsDirty = ref(false);
const settingsBlocked = ref(false);

function openSettings(section: SettingsSection) {
  settingsSection.value = section;
  if (view.value !== "settings") previousView.value = view.value;
  view.value = "settings";
}

/** Returns false when unsaved edits keep Settings open. */
function closeSettings(): boolean {
  if (view.value !== "settings") return true;
  if (settingsDirty.value) {
    settingsBlocked.value = true;
    return false;
  }
  settingsBlocked.value = false;
  view.value = previousView.value;
  return true;
}

function toggleSettings() {
  if (view.value === "settings") closeSettings();
  else openSettings(settingsSection.value);
}

function leaveSettings() {
  settingsDirty.value = false;
  closeSettings();
}

let swallowClick = false;
function onMouseDownOutside(e: MouseEvent) {
  swallowClick = false;
  if (view.value !== "settings" || dialogOpen.value) return;
  const t = e.target as Element | null;
  if (!t || t.closest(".settings, [data-settings-toggle]")) return;
  if (!closeSettings()) {
    // Keep the click from doing anything else while the unsaved edits are pointed out.
    e.preventDefault();
    e.stopPropagation();
    swallowClick = true;
  }
}
function onClickOutside(e: MouseEvent) {
  if (!swallowClick) return;
  swallowClick = false;
  e.preventDefault();
  e.stopPropagation();
}
useEscapeLayer(closeSettings, () => view.value === "settings");

const headLabel = computed(() => {
  const info = branchInfo.value;
  if (!info) return "";
  if (op.value?.kind === "rebase" && op.value.branch) return `${op.value.branch} (rebasing)`;
  return info.head ?? (info.headHash ? `detached at ${info.headHash.slice(0, 8)}` : "no commits");
});

let loadToken = 0;

async function refresh(opts: { resetView?: boolean } = {}) {
  const repo = current.value;
  if (!repo) return;
  const token = ++loadToken;
  loading.value = true;
  try {
    const [info, g, st, state, stashList] = await Promise.all([
      api.listBranches(repo.path),
      api.loadGraph(repo.path),
      api.workingStatus(repo.path),
      api.operationState(repo.path),
      api.stashList(repo.path).catch(() => [] as Stash[]),
    ]);
    if (token !== loadToken) return;
    stashes.value = stashList;
    op.value = state;
    branchInfo.value = info;
    graph.value = g;
    files.value = st;
    version.value++;
    void loadGroupCounts();
    error.value = null;
    if (opts.resetView) graphView.value?.scrollToTop();
    const keep = selected.value && g.rows.some((r) => r.hash === selected.value);
    if (!keep) select(info.headHash && g.rows.some((r) => r.hash === info.headHash) ? info.headHash : g.rows[0]?.hash ?? null);
  } catch (e) {
    if (token === loadToken) error.value = errorText(e);
  } finally {
    if (token === loadToken) loading.value = false;
  }
}

// ----- Branch layout (M16) -----

/** Roles of the branches under this repository's layout; null without a layout. */
const roles = computed(() =>
  current.value && branchInfo.value ? resolveRoles(branchingFor(settings.value, current.value.path), branchInfo.value) : null,
);
const headProtected = computed(() => !!branchInfo.value?.head && !!roles.value?.protected.has(branchInfo.value.head));
/** The auto brancher picks the branch for commits on the checked-out branch. */
const headBranchesOff = computed(() => !!branchInfo.value?.head && !!branchInfo.value.branchOff?.includes(branchInfo.value.head));
/** The checked-out branch has child branches (an epic): new branches go under it. */
const headHasChildren = computed(() => {
  const head = branchInfo.value?.head;
  return !!head && Object.values(branchInfo.value?.parents ?? {}).includes(head);
});

async function setBranchOff(branch: string, on: boolean) {
  if (!current.value) return;
  try {
    await api.setBranchOff(current.value.path, branch, on ? null : false);
    notice.value = on
      ? `The auto brancher picks the branch for commits on ${branch} again.`
      : `Commits on ${branch} stay on ${branch}.`;
    await refresh();
  } catch (e) {
    error.value = errorText(e);
  }
}

/** Protected local branches with commits their upstream does not have; dismissed per tip. */
const dismissedBanners = ref(new Set<string>());
const strayCommits = computed(() => {
  const r = roles.value;
  if (!r || !branchInfo.value) return null;
  const list = branchInfo.value.branches.filter(
    (b) => b.kind === "local" && r.protected.has(b.branch) && b.upstream && b.ahead > 0 && !dismissedBanners.value.has(`${b.branch}@${b.hash}`),
  );
  return list.find((b) => b.isHead) ?? list[0] ?? null;
});

function moveStrayCommits() {
  const b = strayCommits.value;
  if (b?.upstream) openResplit(b.branch, { base: b.upstream, moveOff: true });
}

function dismissStray() {
  const b = strayCommits.value;
  if (b) dismissedBanners.value = new Set([...dismissedBanners.value, `${b.branch}@${b.hash}`]);
}

/** Branches whose commits fall into independent groups ("3 changes" in the sidebar), by tip. */
const groupCounts = ref<Record<string, number>>({});
const groupCache = new Map<string, number>();
let groupToken = 0;
async function loadGroupCounts() {
  const repo = current.value;
  const info = branchInfo.value;
  if (!repo || !info) return;
  const r = roles.value;
  const candidates = info.branches.filter(
    (b) => b.kind === "local" && !b.merged && b.branch !== info.defaultBranch && !r?.protected.has(b.branch),
  );
  const key = (b: { branch: string; hash: string }) => `${repo.path}|${b.branch}@${b.hash}`;
  const todo = candidates.filter((b) => !groupCache.has(key(b))).map((b) => b.branch);
  const mine = ++groupToken;
  if (todo.length) {
    try {
      const found = new Map(await api.branchGroups(repo.path, todo));
      for (const b of candidates) if (todo.includes(b.branch)) groupCache.set(key(b), found.get(b.branch) ?? 0);
    } catch {
      return;
    }
  }
  if (mine !== groupToken) return;
  const out: Record<string, number> = {};
  for (const b of candidates) {
    const n = groupCache.get(key(b)) ?? 0;
    if (n > 1) out[b.branch] = n;
  }
  groupCounts.value = out;
}

/** Create this period's work branch from the integration branch and switch to it. */
function startPeriod() {
  const r = roles.value;
  if (!r?.currentPeriod || !r.integration) return;
  const name = r.currentPeriod;
  const from = r.integration;
  void runOp(async (repo) => {
    await api.createBranch(repo, name, from, true);
    return `Started ${name} from ${from}.`;
  }, `starting ${name}`);
}

/** After closing an ended period, start the current one if it does not exist yet. */
let startPeriodAfterMerge = false;
function closePeriod(branch: string) {
  const r = roles.value;
  if (!r?.integration) return;
  startPeriodAfterMerge = !r.hasCurrentPeriod;
  mergeRequest.value = { source: branch, target: r.integration };
}

/** Promote along the chain; a target that does not exist yet is created from the source. */
function promote(source: string, target: string) {
  const exists = branchInfo.value?.branches.some((b) => b.kind === "local" && b.branch === target);
  if (exists) {
    mergeRequest.value = { source, target };
    return;
  }
  void runOp(async (repo) => {
    await api.createBranch(repo, target, source, false);
    return `Created ${target} from ${source}.`;
  }, `creating ${target}`);
}

let githubToken = 0;
/** PRs and checks; separate from `refresh` because it talks to GitHub. */
async function loadGithub() {
  const repo = current.value;
  if (!repo) return;
  const mine = ++githubToken;
  githubLoading.value = true;
  try {
    const [id, gh] = await Promise.all([api.repoIdentity(repo.path), api.githubStatus(repo.path)]);
    if (mine !== githubToken) return;
    identity.value = id;
    github.value = gh;
    githubLoadedAt = Date.now();
    // GitHub's default branch outranks init.defaultBranch and the usual names; reload the
    // branches when it decides differently.
    const info = branchInfo.value;
    if (gh.defaultBranch && info && ["init.defaultBranch", "name", ""].includes(info.defaultSource) && gh.defaultBranch !== info.defaultBranch) {
      const fresh = await api.listBranches(repo.path);
      if (mine === githubToken) branchInfo.value = fresh;
    }
  } catch (e) {
    if (mine === githubToken) error.value = errorText(e);
  } finally {
    if (mine === githubToken) githubLoading.value = false;
  }
}

const accountLabel = computed(() => {
  const id = identity.value;
  if (!id) return "";
  return id.name.value ?? "No name set";
});

const accountTitle = computed(() => {
  const id = identity.value;
  if (!id) return "";
  const who = `${id.name.value ?? "?"} <${id.email.value ?? "?"}>`;
  return `Commits as ${who}. GitHub account: ${id.login.value ?? "none"}. Click to manage accounts in Settings.`;
});

const prBases = computed(() => {
  const list = localBranches.value.filter((b) => b !== prBranch.value);
  const def = branchInfo.value?.defaultBranch;
  return def ? [def, ...list.filter((b) => b !== def)] : list;
});

function openLink(url: string) {
  openUrl(url).catch((e) => (error.value = errorText(e)));
}

function pushBranch(branch: string) {
  void runOp(async (repo) => {
    const msg = await api.pushBranch(repo, branch);
    void loadGithub();
    return msg;
  });
}

async function onPrCreated(pr: PullRequest) {
  prBranch.value = null;
  notice.value = `Opened pull request #${pr.number}: ${pr.title}`;
  noticeUrl.value = pr.url;
  await refresh();
  await loadGithub();
}

// ----- Commit preview: a file of the selected commit, shown below the graph -----

const preview = ref<CommitFileRef | null>(null);
/** Path of the uncommitted file shown below the graph while the work tree row is selected. */
const workTreePreview = ref<string | null>(null);
const workTreeFile = computed(() => files.value.find((f) => f.path === workTreePreview.value) ?? null);
const previewOpen = computed(() => !!preview.value || !!workTreeFile.value);
const previewSplit = ref(Number(localStorage.getItem("previewSplit")) || 0.55);
const middle = ref<HTMLElement | null>(null);

function previewFile(f: FileChange) {
  if (!detail.value) return;
  preview.value = { hash: detail.value.hash, path: f.path, oldPath: f.oldPath, status: f.status };
}

// Another commit keeps the preview on the same file if it has it, else its first file.
watch(detail, (d) => {
  if (!preview.value) return;
  if (!d || !d.files.length) {
    preview.value = null;
    return;
  }
  previewFile(d.files.find((f) => f.path === preview.value!.path) ?? d.files[0]);
});

useEscapeLayer(
  () => {
    preview.value = null;
    workTreePreview.value = null;
  },
  () => previewOpen.value,
);

function startResize(e: PointerEvent) {
  const box = middle.value?.getBoundingClientRect();
  if (!box) return;
  const target = e.currentTarget as HTMLElement;
  target.setPointerCapture(e.pointerId);
  const move = (ev: PointerEvent) => {
    previewSplit.value = Math.min(0.85, Math.max(0.15, (ev.clientY - box.top) / box.height));
  };
  const up = () => {
    target.removeEventListener("pointermove", move);
    target.removeEventListener("pointerup", up);
    localStorage.setItem("previewSplit", String(previewSplit.value));
  };
  target.addEventListener("pointermove", move);
  target.addEventListener("pointerup", up);
}

let detailToken = 0;
async function select(hash: string | null) {
  selected.value = hash;
  const repo = current.value;
  if (hash !== WORK_TREE) workTreePreview.value = null;
  if (!hash || !repo || hash === WORK_TREE) {
    detailToken++;
    detail.value = null;
    detailLoading.value = false;
    return;
  }
  if (detail.value?.hash === hash) return;
  const token = ++detailToken;
  detailLoading.value = true;
  try {
    const d = await api.commitDetail(repo.path, hash);
    if (token === detailToken) detail.value = d;
  } catch (e) {
    if (token === detailToken) {
      detail.value = null;
      error.value = errorText(e);
    }
  } finally {
    if (token === detailToken) detailLoading.value = false;
  }
}

function selectAndReveal(hash: string) {
  void select(hash);
  graphView.value?.scrollToHash(hash);
}

function onBranch(b: Branch) {
  view.value = "history";
  if (graph.value?.rows.some((r) => r.hash === b.hash)) selectAndReveal(b.hash);
  else error.value = `${b.name} points to a commit older than the loaded history.`;
}

async function switchRepo(repo: RepoEntry | null) {
  preview.value = null;
  workTreePreview.value = null;
  ctxMenu.value = null;
  current.value = repo;
  branchInfo.value = null;
  graph.value = null;
  files.value = [];
  op.value = null;
  notice.value = null;
  identity.value = null;
  github.value = null;
  selected.value = null;
  detail.value = null;
  error.value = null;
  if (repo) localStorage.setItem("currentRepo", repo.path);
  else localStorage.removeItem("currentRepo");
  await refresh({ resetView: true });
  void loadGithub();
  void loadIdeName();
}

async function addRepo() {
  const folder = await openDialog({ directory: true, title: "Add a repository" });
  if (typeof folder !== "string") return;
  await addRepoFolders([folder]);
}

/** Add folders (picked, or dropped from Explorer) and open the last one that is a repository. */
async function addRepoFolders(folders: string[]) {
  const problems: string[] = [];
  let added: RepoEntry | undefined;
  for (const folder of folders) {
    try {
      repos.value = await api.addRepo(folder);
      // The folder may be inside the repo; the longest matching repo path is the one added.
      const picked = folder.replace(/\\/g, "/").toLowerCase();
      added =
        repos.value
          .filter((r) => picked.startsWith(r.path.toLowerCase()))
          .sort((a, b) => b.path.length - a.path.length)[0] ?? added;
    } catch (e) {
      problems.push(errorText(e));
    }
  }
  if (added) await switchRepo(added);
  error.value = problems.length ? problems.join("\n") : null;
}

async function removeRepo(repo: RepoEntry) {
  repos.value = await api.removeRepo(repo.path);
  if (current.value?.path === repo.path) await switchRepo(repos.value[0] ?? null);
}

async function fetchAll() {
  if (!current.value) return;
  fetching.value = true;
  try {
    await api.fetchAll(current.value.path);
    await refresh();
    void loadGithub();
  } catch (e) {
    error.value = errorText(e);
  } finally {
    fetching.value = false;
  }
}

async function onCommitted(hash: string, newBranch?: string, picked?: "new" | "existing") {
  const from = branchInfo.value?.head;
  await refresh();
  if (picked === "existing") notice.value = `Committed on ${newBranch} and switched to it; ${from} is unchanged.`;
  else if (picked === "new") notice.value = `Committed on the new branch ${newBranch} and switched to it; ${from} is unchanged.`;
  else if (newBranch) notice.value = `Committed on the new branch ${newBranch}; ${from ?? "the previous branch"} is unchanged.`;
  selected.value = null;
  detail.value = null;
  void select(hash);
}

async function openInIde(file?: string, line?: number) {
  if (!current.value) return;
  try {
    await api.openInIde(current.value.path, file, line);
  } catch (e) {
    error.value = errorText(e);
  }
}

async function onReshaped(state: OperationState) {
  reshapeBase.value = undefined;
  op.value = state;
  // A split stops the rebase so the commit can be redone in parts in Changes.
  if (state.split || state.conflicted.length) view.value = "changes";
  await refresh();
}

/**
 * Runs an action and reloads. With `stashAs`, an action that uncommitted changes block offers
 * "Stash and continue": the changes are stashed, the action runs again, and the notice offers
 * to restore them.
 */
async function runOp(action: (repo: string) => Promise<unknown>, stashAs?: string) {
  if (!current.value) return;
  opBusy.value = true;
  notice.value = null;
  noticeUrl.value = null;
  try {
    const result = await action(current.value.path);
    error.value = null;
    if (typeof result === "string" && result) notice.value = result;
  } catch (e) {
    const text = errorText(e);
    if (stashAs && isDirtyError(text)) offerStash(stashAs, () => runOp(action));
    else error.value = text;
  } finally {
    opBusy.value = false;
    await refresh();
    if (op.value?.split || op.value?.conflicted.length) view.value = "changes";
  }
}

const opMessage = computed(() => {
  const s = op.value;
  if (!s || s.kind === "none") return "";
  const step = s.total ? ` (step ${s.done} of ${s.total})` : "";
  const name = s.kind === "cherry-pick" ? "Cherry-pick" : s.kind[0].toUpperCase() + s.kind.slice(1);
  if (s.conflicted.length) {
    const n = s.conflicted.length;
    return `${name} paused${step}: ${n} ${n === 1 ? "file has" : "files have"} conflicts. Resolve them in ${ideName.value}, tick them in Changes, then Continue.`;
  }
  if (s.split) {
    const left = s.trackedChanges + s.untracked;
    return `Splitting "${s.split.subject}"${step}. Stage part of the changes and commit; repeat until nothing is left${left ? ` (${left} ${left === 1 ? "file" : "files"} left)` : ""}, then Continue.`;
  }
  return `${name} in progress${step}.`;
});

const canContinue = computed(() => {
  const s = op.value;
  if (!s || s.kind === "none" || s.conflicted.length) return false;
  return !s.split || s.trackedChanges === 0;
});

function switchTo(branch: string) {
  void runOp(async (repo) => {
    await api.switchBranch(repo, branch);
    return `Switched to ${branch}.`;
  }, `switching to ${branch}`);
}

async function onMerged(state: OperationState) {
  const req = mergeRequest.value;
  mergeRequest.value = null;
  op.value = state;
  const startNext = startPeriodAfterMerge;
  startPeriodAfterMerge = false;
  if (state.conflicted.length) view.value = "changes";
  else if (req && state.kind === "none") notice.value = `Merged ${req.source} into ${req.target}.`;
  await refresh();
  if (startNext && state.kind === "none" && !state.conflicted.length && roles.value && !roles.value.hasCurrentPeriod) startPeriod();
}

async function loadQueue() {
  try {
    queue.value = await api.queueList();
  } catch (e) {
    error.value = errorText(e);
  }
}

function onQueued(state: QueueState, text: string) {
  if (schedule.value?.mode === "commit") changesView.value?.clearMessage();
  schedule.value = null;
  queue.value = state;
  notice.value = text;
}

/** The queue ran something (in the background or from Run now). */
async function onQueueRan(outcomes: QueueOutcome[]) {
  await loadQueue();
  if (!outcomes.length) return;
  const failed = outcomes.filter((o) => !o.ok);
  if (failed.length) error.value = `Could not run "${failed[0].label}": ${failed[0].message}`;
  else notice.value = outcomes.length === 1 ? `${outcomes[0].label}: ${outcomes[0].message}` : `Ran ${outcomes.length} queued items.`;
  if (current.value && outcomes.some((o) => o.repo === current.value!.path.replace(/\\/g, "/"))) await refresh();
}

async function onRedated(message: string) {
  redateBranch.value = null;
  notice.value = message;
  await refresh();
}

function openSplit() {
  splitBase = branchInfo.value?.headHash ?? null;
  splitOpen.value = true;
}

async function onSplitDone(message: string, onBranches: boolean) {
  splitOpen.value = false;
  notice.value = message;
  const branch = branchInfo.value?.head;
  const base = splitBase;
  // Commits that landed on a protected branch can go to branches of their own right away.
  if (headProtected.value && !onBranches && branch && base && message.startsWith("Created")) {
    noticeAction.value = { for: message, label: "Move to branches", run: () => openResplit(branch, { base, moveOff: true }) };
  }
  await refresh();
}

async function onResplit(message: string) {
  resplitBranch.value = null;
  notice.value = message;
  await refresh();
}

// Pick up changes made in the IDE or the terminal when the window regains focus.
function onFocus() {
  if (dialogOpen.value || loading.value || !settings.value.refreshOnFocus) return;
  void refresh();
  // GitHub is asked at most every two minutes on focus; Fetch and Refresh ask right away.
  if (settings.value.githubOnFocus && Date.now() - githubLoadedAt > 120_000) void loadGithub();
}

// ----- Menus and the actions behind them (M9) -----

const remoteBranchNames = computed(
  () => branchInfo.value?.branches.filter((b) => b.kind === "remote").map((b) => b.name) ?? [],
);
const opBlocked = computed(() => !!op.value && op.value.kind !== "none");

const workTreeLabel = computed(() => {
  if (opBlocked.value) return opMessage.value.split(":")[0].replace(/\.$/, "");
  let added = 0;
  let deleted = 0;
  for (const f of files.value) {
    if (!f.lines || f.lines.binary) continue;
    added += f.lines.added;
    deleted += f.lines.deleted;
  }
  const n = files.value.length;
  return `Uncommitted changes (${n} ${n === 1 ? "file" : "files"}, +${added} -${deleted})`;
});

function openBranchMenu(b: Branch, x: number, y: number) {
  ctxMenu.value = {
    x,
    y,
    title: b.name,
    items: branchItems(b, branchInfo.value, github.value, {
      switchTo,
      merge: requestMerge,
      updateFrom: openUpdate,
      push: pushBranch,
      createPr: (branch) => (prBranch.value = branch),
      openUrl: openLink,
      resplit: (branch) => openResplit(branch),
      pushLater: (branch) => (schedule.value = { mode: "push", branch }),
      drip: (branch) => (schedule.value = { mode: "drip", branch }),
      redate: (branch) => (redateBranch.value = branch),
      newBranch: (start) => (branchDialog.value = { mode: "create", start, parent: branchInfo.value?.parents[start] }),
      newChild: (parent) => (branchDialog.value = { mode: "create", start: parent, parent }),
      setParent: (branch) => (parentDialog.value = branch),
      setBranchOff: (branch, on) => void setBranchOff(branch, on),
      intoChildren: (branch) => openResplit(branch, { intoChildren: true }),
      rename: (from) => (branchDialog.value = { mode: "rename", from }),
      remove: askDeleteBranch,
    }),
  };
}

/** A branch label on a graph row opens the same menu as the sidebar. */
function openRefMenu(label: RefLabel, x: number, y: number) {
  const list = branchInfo.value?.branches ?? [];
  const b =
    label.kind === "remote"
      ? list.find((x) => x.kind === "remote" && x.name === label.name)
      : list.find((x) => x.kind === "local" && x.branch === label.name);
  if (b) openBranchMenu(b, x, y);
}

let menuToken = 0;
async function openRowMenu(row: Row, x: number, y: number) {
  const repo = current.value;
  if (!repo) return;
  if (row.hash === WORK_TREE) {
    ctxMenu.value = {
      x,
      y,
      title: "Uncommitted changes",
      items: [{ label: "Open Changes", run: () => (view.value = "changes") }],
    };
    return;
  }
  const mine = ++menuToken;
  try {
    const [ctx, d] = await Promise.all([
      api.commitContext(repo.path, row.hash),
      detail.value?.hash === row.hash ? Promise.resolve(detail.value) : api.commitDetail(repo.path, row.hash),
    ]);
    if (mine !== menuToken) return;
    ctxMenu.value = {
      x,
      y,
      title: `${row.hash.slice(0, 7)} ${row.subject}`,
      items: commitItems(row, ctx, d.message, opBlocked.value, github.value, {
        newBranch: (hash) =>
          (branchDialog.value = { mode: "create", start: hash, commitLabel: `${hash.slice(0, 7)} ${row.subject}`, subject: row.subject }),
        move: (r) => (targetDialog.value = { mode: "move", hash: r.hash, subject: r.subject }),
        copy: (r) => (targetDialog.value = { mode: "copy", hash: r.hash, subject: r.subject }),
        reshapeFrom: (hash) => openReshape(`${hash}^`),
        preset: (r, action) =>
          openReshape(action === "squash" ? `${r.hash}~2` : `${r.hash}^`, { hash: r.hash, action }),
        revert: askRevert,
        reset: askReset,
        checkout: askCheckout,
        copyText,
        openUrl: openLink,
      }),
    };
  } catch (e) {
    if (mine === menuToken) error.value = errorText(e);
  }
}

async function copyText(text: string, what: string) {
  try {
    await navigator.clipboard.writeText(text);
    notice.value = `Copied the ${what}.`;
    noticeUrl.value = null;
  } catch (e) {
    error.value = errorText(e);
  }
}

function askDeleteBranch(b: Branch) {
  const def = branchInfo.value?.defaultBranch ?? "the default branch";
  confirm.value = {
    title: `Delete ${b.branch}?`,
    message: b.merged
      ? `${b.branch} is merged into ${def}; nothing is lost.`
      : `${b.branch} has commits that are not on ${def}.`,
    warning: b.merged ? undefined : "Its commits stay recoverable with Undo until the undo log moves on.",
    command: `git branch -D ${b.branch}`,
    confirmLabel: `Delete ${b.branch}`,
    danger: true,
    note: "Undo is available afterwards.",
    run: () => void runOp((repo) => api.deleteBranch(repo, b.branch)),
  };
}

function askRevert(row: Row) {
  const merge = row.parents.length > 1;
  confirm.value = {
    title: "Revert this commit?",
    message: `A new commit on ${branchInfo.value?.head ?? "the current branch"} undoes "${row.subject}"${merge ? ", compared with its first parent" : ""}. History is not rewritten.`,
    command: `git revert --no-edit ${merge ? "-m 1 " : ""}${row.hash.slice(0, 7)}`,
    confirmLabel: "Revert",
    note: "Conflicts stop for your IDE, then Continue.",
    run: () =>
      void runOp(async (repo) => {
        const state = await api.revertCommit(repo, row.hash);
        return state.conflicted.length ? "" : `Reverted "${row.subject}".`;
      }, "reverting"),
  };
}

function askReset(row: Row) {
  const branch = branchInfo.value?.head ?? "the branch";
  confirm.value = {
    title: `Reset ${branch} to ${row.hash.slice(0, 7)}?`,
    message: `${branch} moves back to "${row.subject}". The commits after it are taken off the branch and their changes come back as uncommitted changes, so nothing in your files is lost.`,
    warning: "If those commits were already pushed, pushing again would need a force push, which this app never does.",
    command: `git reset --mixed ${row.hash.slice(0, 7)}`,
    confirmLabel: `Reset ${branch}`,
    danger: true,
    note: "Undo is available afterwards.",
    run: () => void runOp((repo) => api.resetTo(repo, row.hash)),
  };
}

function askCheckout(row: Row) {
  confirm.value = {
    title: `Check out ${row.hash.slice(0, 7)}?`,
    message: `Your files switch to "${row.subject}" without being on a branch (detached HEAD).`,
    warning:
      "Commits made there belong to no branch and are easy to lose. Create a branch from it to keep them, or switch back to a branch when done.",
    command: `git switch --detach ${row.hash.slice(0, 7)}`,
    confirmLabel: "Check out",
    run: () => void runOp((repo) => api.checkoutCommit(repo, row.hash), "checking out the commit"),
  };
}

function onConfirm() {
  const c = confirm.value;
  confirm.value = null;
  c?.run();
}

async function onBranchDone(message: string) {
  branchDialog.value = null;
  notice.value = message;
  noticeUrl.value = null;
  await refresh();
}

async function onTargetDone(message: string, state: OperationState | null) {
  targetDialog.value = null;
  if (state) op.value = state;
  if (state?.conflicted.length) view.value = "changes";
  notice.value = message || null;
  noticeUrl.value = null;
  await refresh();
}

function previewWorkTreeFile(f: FileStatus) {
  workTreePreview.value = f.path;
}

// ----- Pull, push, update from main, stash (M10) -----

const headBranch = computed(() => branchInfo.value?.branches.find((b) => b.kind === "local" && b.isHead) ?? null);
const pushRemote = computed(() => github.value?.repo?.remote ?? headBranch.value?.upstream?.split("/")[0] ?? "origin");
const hasRemote = computed(() => branchInfo.value?.branches.some((b) => b.kind === "remote") ?? false);
const canPush = computed(() => {
  const b = headBranch.value;
  return !!b && (hasRemote.value || !!github.value?.repo) && (!b.upstream || b.ahead > 0);
});
const trackedChanges = computed(() => files.value.some((f) => !f.untracked));

function say(message: string, action?: { label: string; run: () => void }) {
  notice.value = message;
  noticeUrl.value = null;
  noticeAction.value = action ? { for: message, ...action } : null;
}

/** git's and this app's ways of saying that uncommitted changes are in the way. */
function isDirtyError(text: string): boolean {
  return /uncommitted changes|commit your changes or stash them|would be overwritten|unstaged changes|local changes/i.test(text);
}

/** Restore button for changes stashed by "Stash and continue". */
function restoreAction(s: Stash) {
  return {
    label: "Restore stashed changes",
    run: () => void runOp((repo) => api.stashApply(repo, s.hash, true)),
  };
}

function offerStash(what: string, retry: () => Promise<unknown> | void) {
  confirm.value = {
    title: "Uncommitted changes are in the way",
    message: `Your uncommitted changes block ${what}. Stash them, continue, and restore them afterwards when you are ready.`,
    command: `git stash push -m "Before ${what}"`,
    confirmLabel: "Stash and continue",
    note: "The stash shows in the sidebar.",
    run: async () => {
      if (!current.value) return;
      try {
        const s = await api.stashSave(current.value.path, `Before ${what}`, false);
        await retry();
        const done = notice.value ? `${notice.value} ` : "";
        say(`${done}Your changes are stashed as "${s.message}".`, restoreAction(s));
        await refresh();
      } catch (e) {
        error.value = errorText(e);
        await refresh();
      }
    },
  };
}

/** Opens a dialog that needs a clean work tree, offering to stash first. */
function withCleanTree(what: string, open: () => void) {
  if (!trackedChanges.value) return open();
  offerStash(what, open);
}

function openReshape(base: string | null, preset: ReshapePreset | null = null) {
  withCleanTree("reshaping", () => {
    reshapePreset.value = preset;
    reshapeBase.value = base;
  });
}

async function pullFlow() {
  const repo = current.value;
  if (!repo) return;
  opBusy.value = true;
  try {
    const d = await api.pullCheck(repo.path);
    if (d.behind === 0) {
      say(`${d.branch} is up to date with ${d.other}${d.ahead ? ` (${d.ahead} to push)` : ""}.`);
      await refresh();
    } else if (d.ahead === 0) {
      opBusy.value = false;
      await runOp((r) => api.pull(r, "ff"), "pulling");
    } else {
      await refresh();
      syncDialog.value = { mode: "pull", info: d };
    }
  } catch (e) {
    error.value = errorText(e);
  } finally {
    opBusy.value = false;
  }
}

async function openUpdate(base: string) {
  const repo = current.value;
  if (!repo) return;
  try {
    const info = await api.updateCheck(repo.path, base);
    const def = branchInfo.value?.defaultBranch;
    const bases = [branchInfo.value?.defaultRemoteBranch, def].filter((b): b is string => !!b);
    syncDialog.value = { mode: "update", info, bases };
  } catch (e) {
    error.value = errorText(e);
  }
}

function chooseSync(how: "merge" | "rebase", other: string) {
  const d = syncDialog.value;
  syncDialog.value = null;
  if (!d) return;
  if (d.mode === "pull") void runOp((repo) => api.pull(repo, how), "pulling");
  else void runOp((repo) => api.updateFrom(repo, other, how), `updating from ${other}`);
}

function openStashMenu(s: Stash, x: number, y: number) {
  ctxMenu.value = {
    x,
    y,
    title: s.message,
    items: [
      {
        label: "Apply",
        command: `git stash apply ${s.name} (keeps the stash)`,
        disabled: opBlocked.value ? "An operation is in progress." : false,
        run: () => void runOp((repo) => api.stashApply(repo, s.hash, false)),
      },
      {
        label: "Pop",
        command: `git stash pop ${s.name} (apply, then remove the stash)`,
        disabled: opBlocked.value ? "An operation is in progress." : false,
        run: () => void runOp((repo) => api.stashApply(repo, s.hash, true)),
      },
      "separator",
      { label: "Drop...", command: `git stash drop ${s.name}`, danger: true, run: () => askDropStash(s) },
    ],
  };
}

function askDropStash(s: Stash) {
  confirm.value = {
    title: "Drop this stash?",
    message: `"${s.message}"${s.branch ? ` (made on ${s.branch})` : ""} is removed from the list.`,
    command: `git stash drop ${s.name}`,
    confirmLabel: "Drop",
    danger: true,
    note: "It can be restored right afterwards.",
    run: () =>
      void runOp(async (repo) => {
        const dropped = await api.stashDrop(repo, s.hash);
        const message = `Dropped the stash "${dropped.message}".`;
        // runOp sets the notice from the return value; the action goes with it.
        noticeAction.value = {
          for: message,
          label: "Restore it",
          run: () => void runOp((r) => api.stashRestore(r, dropped.hash, dropped.message, dropped.branch)),
        };
        return message;
      }),
  };
}

// ----- New, clone, publish (M11) -----

/** New repositories and clones go next to the current one by default, e.g. WebstormProjects. */
const defaultParent = computed(() => current.value?.path.replace(/[\\/][^\\/]+[\\/]?$/, "") ?? "");
const canPublish = computed(() => !github.value?.repo && !hasRemote.value);

async function onRepoAdded(added: AddedRepo, verb: string) {
  showNewRepo.value = false;
  showClone.value = false;
  repos.value = added.repos;
  await switchRepo(added.entry);
  say(`${verb} ${added.entry.name} in ${added.entry.path}.`);
}

async function onPublished(result: { message: string; url: string }) {
  showPublish.value = false;
  say(result.message);
  noticeUrl.value = result.url;
  await refresh();
  await loadGithub();
}

// ----- Drag and drop (M12) -----

function requestMerge(source: string, target: string) {
  const open = () => (mergeRequest.value = { source, target });
  // Merging into the checked-out branch runs in the work tree.
  if (target === branchInfo.value?.head) withCleanTree(`merging into ${target}`, open);
  else open();
}

/** A branch dropped on a branch merges; a commit opens Move here / Copy here. */
async function onDropOnBranch(d: DropDetail, target: string) {
  const repo = current.value;
  if (!repo) return;
  if (d.payload.tags.includes("branch")) return requestMerge(d.payload.id, target);
  const hash = d.payload.id;
  try {
    const ctx = await api.commitContext(repo.path, hash);
    ctxMenu.value = {
      x: d.x,
      y: d.y,
      title: d.payload.label,
      items: dropCommitItems(hash, ctx, target, opBlocked.value, {
        move: () => void runOp((r) => api.moveCommit(r, hash, target), "moving the commit"),
        copy: () =>
          void runOp(async (r) => {
            const state = await api.copyCommit(r, hash, target);
            return state.conflicted.length ? "" : `Copied the commit to ${target}.`;
          }, `copying the commit to ${target}`),
      }),
    };
  } catch (e) {
    error.value = errorText(e);
  }
}

/**
 * Commits of the checked-out branch that are not on the default branch, newest first, up to
 * the first merge: the ones a drag in the graph can reorder.
 */
const ownCommits = computed<string[]>(() => {
  const info = branchInfo.value;
  const rows = graph.value?.rows;
  if (!info?.head || !info.headHash || !rows || info.head === info.defaultBranch || opBlocked.value) return [];
  const byHash = new Map(rows.map((r) => [r.hash, r]));
  const tips = info.branches
    .filter(
      (b) =>
        (b.kind === "local" && b.branch === info.defaultBranch) ||
        (b.kind === "remote" && b.name === info.defaultRemoteBranch),
    )
    .map((b) => b.hash);
  const onDefault = new Set<string>();
  const stack = [...tips];
  while (stack.length) {
    const h = stack.pop()!;
    const r = byHash.get(h);
    if (onDefault.has(h) || !r) continue;
    onDefault.add(h);
    stack.push(...r.parents);
  }
  const out: string[] = [];
  let h: string | undefined = info.headHash;
  while (h && !onDefault.has(h)) {
    const r = byHash.get(h);
    if (!r || r.parents.length !== 1) break;
    out.push(h);
    h = r.parents[0];
  }
  return out;
});

/** The dragged commit takes the place of the one it was dropped on; Reshape opens with that order. */
function onReorder(dragged: string, onto: string) {
  const own = ownCommits.value;
  const from = own.indexOf(dragged);
  const to = own.indexOf(onto);
  if (from < 0 || to < 0 || from === to) return;
  const order = own.slice();
  order.splice(from, 1);
  order.splice(to, 0, dragged);
  const oldest = Math.max(from, to);
  openReshape(`${own[oldest]}^`, { order: order.slice(0, oldest + 1).reverse() });
}

async function onStashed(s: Stash) {
  showStash.value = false;
  say(`Stashed your changes as "${s.message}".`, restoreAction(s));
  await refresh();
}

onMounted(async () => {
  window.addEventListener("focus", onFocus);
  document.addEventListener("mousedown", onMouseDownOutside, true);
  document.addEventListener("click", onClickOutside, true);
  // Folders dropped from Explorer or Finder are added as repositories.
  try {
    unlistenDragDrop = await getCurrentWebview().onDragDropEvent((e) => {
      const p = e.payload;
      if (p.type === "enter" || p.type === "over") folderDrop.value = true;
      else if (p.type === "leave") folderDrop.value = false;
      else {
        folderDrop.value = false;
        void addRepoFolders(p.paths);
      }
    });
  } catch {
    // Not running in Tauri (the browser preview).
  }
  try {
    unlistenQueue = await listen<QueueOutcome[]>("queue-ran", (e) => void onQueueRan(e.payload));
  } catch {
    // Not running in Tauri.
  }
  void loadQueue();
  try {
    settings.value = await api.getSettings();
    repos.value = await api.listRepos();
  } catch (e) {
    error.value = errorText(e);
  }
  const last = localStorage.getItem("currentRepo");
  await switchRepo(repos.value.find((r) => r.path === last) ?? repos.value[0] ?? null);
});
onBeforeUnmount(() => {
  window.removeEventListener("focus", onFocus);
  document.removeEventListener("mousedown", onMouseDownOutside, true);
  document.removeEventListener("click", onClickOutside, true);
  unlistenDragDrop?.();
  unlistenQueue?.();
});
</script>

<template>
  <div class="app">
    <header class="toolbar">
      <RepoSwitcher
        :repos="repos"
        :current="current"
        @select="switchRepo"
        @add="addRepo"
        @create="showNewRepo = true"
        @clone="showClone = true"
        @remove="removeRepo"
      />
      <div v-if="current" class="head-branch">
        <span class="muted">Current branch</span>
        <strong>{{ headLabel }}</strong>
      </div>
      <button v-if="current && identity" class="account"
        data-settings-toggle
        :title="accountTitle"
        @click="openSettings('accounts')">
        <AvatarImg :login="identity.login.value" :label="accountLabel" :size="1.125" />
        <strong>{{ accountLabel }}</strong>
        <span v-if="identity.login.value" class="muted">@{{ identity.login.value }}</span>
      </button>
      <div class="spacer" />
      <template v-if="current">
        <button :disabled="fetching" title="git fetch --all --prune" @click="fetchAll">
          {{ fetching ? "Fetching..." : "Fetch" }}
        </button>
        <button
          v-if="headBranch && !canPublish"
          :disabled="opBusy || opBlocked || !headBranch.upstream"
          :title="
            headBranch.upstream
              ? `Fetch, then bring ${headBranch.upstream} into ${headBranch.branch} (fast-forward; merge or rebase if both have new commits)`
              : `${headBranch.branch} has no upstream branch yet. Push it first.`
          "
          @click="pullFlow"
        >
          Pull<span v-if="headBranch.behind" class="count">&darr;{{ headBranch.behind }}</span>
        </button>
        <button
          v-if="headBranch && canPush"
          :disabled="opBusy || opBlocked"
          :title="`git push --set-upstream ${pushRemote} ${headBranch.branch} (never forced)`"
          @click="pushBranch(headBranch.branch)"
        >
          Push<span v-if="headBranch.ahead" class="count">&uarr;{{ headBranch.ahead }}</span
          ><span v-else-if="!headBranch.upstream" class="count">new</span>
        </button>
        <button
          v-if="headBranch && canPublish"
          :disabled="opBusy || opBlocked"
          title="Create this repository on GitHub, add it as a remote and push the current branch"
          @click="showPublish = true"
        >
          Publish
        </button>
        <button
          v-if="op?.undo"
          :disabled="opBusy"
          :title="`Undo ${op.undo}: put the branches it changed back where they were`"
          @click="runOp(api.undoLast)"
        >
          Undo
        </button>
        <button
          :disabled="!branchInfo?.head || op?.kind !== 'none'"
          title="Reorder, reword, squash, split or drop the commits of the current branch"
          @click="openReshape(null)"
        >
          Reshape...
        </button>
        <button
          :disabled="loading"
          title="Reload branches and history, and pull requests and checks from GitHub"
          @click="refresh(); loadGithub()"
        >
          Refresh
        </button>
        <button :title="`Open this repository in ${ideName} (change in Settings, IDE)`" @click="openInIde()">
          Open in {{ ideName }}
        </button>
        <button
          class="icon"
          :class="{ active: view === 'settings' }"
          data-settings-toggle
          title="Settings"
          aria-label="Settings"
          :aria-pressed="view === 'settings'"
          @click="toggleSettings"
        >
          <SettingsIcon :size="16" :stroke-width="1.75" aria-hidden="true" />
        </button>
      </template>
    </header>

    <div v-if="error" class="error-bar">
      <span>{{ error }}</span>
      <button class="link" @click="error = null">Dismiss</button>
    </div>

    <div v-if="notice && !error" class="notice-bar">
      <span>
        {{ notice }}
        <button v-if="noticeUrl" class="link" @click="openLink(noticeUrl)">Open on GitHub</button>
        <button v-if="noticeAction && noticeAction.for === notice" class="link" @click="noticeAction.run()">
          {{ noticeAction.label }}
        </button>
      </span>
      <button class="link" @click="notice = null">Dismiss</button>
    </div>

    <div v-if="strayCommits && !opMessage" class="stray-bar">
      <span>
        {{ strayCommits.branch }} has {{ strayCommits.ahead }} {{ strayCommits.ahead === 1 ? "commit" : "commits" }} that
        {{ strayCommits.upstream }} does not have, and {{ strayCommits.branch }} is protected.
      </span>
      <span class="op-actions">
        <button class="primary" title="Open the resplit board with these commits grouped into branches" @click="moveStrayCommits">
          Move to branches
        </button>
        <button class="link" @click="dismissStray">Dismiss</button>
      </span>
    </div>

    <div v-if="opMessage" class="op-bar" :class="{ conflict: op?.conflicted.length }">
      <span>{{ opMessage }}</span>
      <span class="op-actions">
        <button
          class="primary"
          :disabled="opBusy || !canContinue"
          :title="canContinue ? 'Continue the operation' : 'Not ready yet; see the message'"
          @click="runOp(api.operationContinue)"
        >
          Continue
        </button>
        <button :disabled="opBusy" title="Stop and put the branch back as it was" @click="runOp(api.operationAbort)">
          Abort
        </button>
      </span>
    </div>

    <main v-if="current" class="panes">
      <BranchSidebar
        :info="branchInfo"
        :stale-days="staleDays"
        :view="view"
        :change-count="files.length"
        :queue-count="queueCount"
        :github="github"
        @select="onBranch"
        @cleanup="showCleanup = true"
        @view="view = $event"
        @menu="openBranchMenu"
        @new-branch="
          branchDialog = {
            mode: 'create',
            start: headHasChildren ? branchInfo!.head! : (roles?.startFrom ?? branchInfo?.head ?? 'HEAD'),
            parent: headHasChildren ? branchInfo!.head! : undefined,
          }
        "
        :roles="roles"
        :group-counts="groupCounts"
        @start-period="startPeriod"
        @close-period="closePeriod"
        @promote="promote"
        @resplit="openResplit($event)"
        :stashes="stashes"
        @stash-menu="openStashMenu"
        @new-stash="showStash = true"
        @open-url="openLink"
        @drop="onDropOnBranch"
      />
      <SettingsView
        v-if="view === 'settings'"
        class="span-2 view-enter"
        :repo="current.path"
        :repo-name="current.name"
        :settings="settings"
        :identity="identity"
        :branch-info="branchInfo"
        :section="settingsSection"
        :blocked="settingsBlocked"
        @save="saveSettings"
        @dirty="(d) => { settingsDirty = d; if (!d) settingsBlocked = false; }"
        @leave="leaveSettings"
        @stay="settingsBlocked = false"
        @section="settingsSection = $event"
        @identity="(id) => { identity = id; void loadGithub(); }"
      />
      <QueueView
        v-if="view === 'queue'"
        class="span-2 view-enter"
        :state="queue"
        :repos="repos"
        @changed="queue = $event"
        @ran="loadQueue"
        @error="error = $event"
      />
      <ChangesView
        v-if="view === 'changes'"
        ref="changesView"
        class="span-2 view-enter"
        :repo="current.path"
        :files="files"
        :branch="branchInfo?.head ?? op?.branch ?? null"
        :splitting="op?.split ?? null"
        :version="version"
        :protected-branch="headProtected"
        :branch-off="headBranchesOff"
        @changed="refresh()"
        @committed="onCommitted"
        @split="openSplit"
        @commit-later="(message) => (schedule = { mode: 'commit', branch: branchInfo?.head ?? '', message })"
        @error="error = $event"
        @open="openInIde"
      />
      <div
        v-if="view === 'history'"
        ref="middle"
        class="middle view-enter"
        :style="previewOpen ? { gridTemplateRows: `${previewSplit}fr 0.3125rem ${1 - previewSplit}fr` } : undefined"
      >
        <GraphView
          ref="graphView"
          :rows="graph?.rows ?? []"
          :max-cols="graph?.maxCols ?? 1"
          :truncated="graph?.truncated ?? false"
          :selected="selected"
          :work-tree-label="workTreeLabel"
          @select="select"
          @row-menu="openRowMenu"
          @ref-menu="openRefMenu"
          :reorderable="ownCommits"
          @ref-drop="onDropOnBranch"
          @reorder="onReorder"
        />
        <template v-if="previewOpen">
          <div
            class="divider"
            role="separator"
            aria-orientation="horizontal"
            title="Drag to resize"
            @pointerdown.prevent="startResize"
          />
          <DiffView
            v-if="workTreeFile"
            class="preview"
            :repo="current.path"
            :file="workTreeFile"
            :version="version"
            closable
            @changed="refresh()"
            @open="openInIde"
            @error="error = $event"
            @close="workTreePreview = null"
          />
          <DiffView
            v-else-if="preview"
            class="preview"
            :repo="current.path"
            :commit="preview"
            closable
            @open="openInIde"
            @error="error = $event"
            @close="preview = null"
          />
        </template>
      </div>
      <WorkTreeDetail
        v-if="view === 'history' && selected === WORK_TREE"
        :repo="current.path"
        :files="files"
        :op="op"
        :op-message="opMessage"
        :preview-path="workTreePreview"
        @preview="previewWorkTreeFile"
        @open="openInIde"
        @changes="view = 'changes'"
      />
      <CommitDetail
        v-else-if="view === 'history'"
        :repo="current.path"
        :detail="detail"
        :loading="detailLoading"
        :preview-path="preview?.path ?? null"
        @preview="previewFile"
        :can-reshape="!!branchInfo?.head && op?.kind === 'none'"
        @open="openInIde"
        @select="selectAndReveal"
        @reshape="openReshape(`${$event}^`)"
      />
    </main>

    <main v-else class="welcome">
      <h1>No repository selected</h1>
      <p class="muted">Add a folder that contains a git repository, start a new one, or clone one from GitHub.</p>
      <div class="welcome-actions">
        <button class="primary" @click="addRepo">Add existing...</button>
        <button @click="showNewRepo = true">New repository...</button>
        <button @click="showClone = true">Clone...</button>
      </div>
    </main>

    <DragGhost />
    <div v-if="folderDrop" class="folder-drop">Drop a folder to add it as a repository</div>

    <ReshapeDialog
      v-if="reshapeBase !== undefined && current"
      :repo="current.path"
      :base="reshapeBase"
      :preset="reshapePreset"
      @applied="onReshaped($event); reshapePreset = null"
      @close="reshapeBase = undefined; reshapePreset = null"
    />

    <ContextMenu
      v-if="ctxMenu"
      :x="ctxMenu.x"
      :y="ctxMenu.y"
      :title="ctxMenu.title"
      :items="ctxMenu.items"
      @close="ctxMenu = null"
    />

    <BranchDialog
      v-if="branchDialog && current"
      :repo="current.path"
      :mode="branchDialog.mode"
      :from="branchDialog.mode === 'rename' ? branchDialog.from : undefined"
      :start="branchDialog.mode === 'create' ? branchDialog.start : undefined"
      :commit-label="branchDialog.mode === 'create' ? branchDialog.commitLabel : undefined"
      :suggest-from="branchDialog.mode === 'create' ? branchDialog.subject : undefined"
      :branches="[...localBranches, ...remoteBranchNames]"
      :current="branchInfo?.head ?? null"
      :locals="localBranches"
      :parent="branchDialog.mode === 'create' ? branchDialog.parent : undefined"
      @done="onBranchDone"
      @close="branchDialog = null"
    />

    <ParentDialog
      v-if="parentDialog && current && branchInfo"
      :repo="current.path"
      :branch="parentDialog"
      :locals="localBranches"
      :parents="branchInfo.parents"
      @done="
        (msg) => {
          parentDialog = null;
          notice = msg;
          void refresh();
        }
      "
      @close="parentDialog = null"
    />

    <CommitTargetDialog
      v-if="targetDialog && current"
      :repo="current.path"
      :mode="targetDialog.mode"
      :hash="targetDialog.hash"
      :subject="targetDialog.subject"
      :branches="localBranches"
      :current="branchInfo?.head ?? null"
      @done="onTargetDone"
      @close="targetDialog = null"
    />

    <SyncDialog
      v-if="syncDialog && current"
      :repo="current.path"
      :mode="syncDialog.mode"
      :info="syncDialog.info"
      :bases="syncDialog.bases"
      @choose="chooseSync"
      @close="syncDialog = null"
    />

    <NewRepoDialog
      v-if="showNewRepo"
      :default-parent="defaultParent"
      :default-profile="identity?.profile ?? null"
      @done="onRepoAdded($event, 'Created')"
      @close="showNewRepo = false"
    />

    <CloneDialog v-if="showClone" :default-parent="defaultParent" @done="onRepoAdded($event, 'Cloned')" @close="showClone = false" />

    <PublishDialog
      v-if="showPublish && current"
      :repo="current.path"
      :login="identity?.login.value ?? null"
      @done="onPublished"
      @close="showPublish = false"
    />

    <StashDialog
      v-if="showStash && current"
      :repo="current.path"
      :branch="branchInfo?.head ?? null"
      :has-untracked="files.some((f) => f.untracked)"
      @done="onStashed"
      @close="showStash = false"
    />

    <ConfirmDialog
      v-if="confirm"
      :title="confirm.title"
      :message="confirm.message"
      :warning="confirm.warning"
      :command="confirm.command"
      :confirm-label="confirm.confirmLabel"
      :danger="confirm.danger"
      :note="confirm.note"
      @confirm="onConfirm"
      @close="confirm = null"
    />

    <ScheduleDialog
      v-if="schedule && current"
      :repo="current.path"
      :mode="schedule.mode"
      :branch="schedule.branch"
      :message="schedule.message"
      @queued="onQueued"
      @close="schedule = null"
    />
    <RedateDialog
      v-if="redateBranch && current"
      :repo="current.path"
      :branch="redateBranch"
      @done="onRedated"
      @close="redateBranch = null"
    />
    <SplitDialog
      v-if="splitOpen && current"
      :repo="current.path"
      :splitting="!!op?.split"
      :branch="branchInfo?.head ?? null"
      :protected-branch="headProtected"
      :branch-off="headBranchesOff && headHasChildren"
      @done="onSplitDone"
      @close="splitOpen = false"
    />
    <ResplitDialog
      v-if="resplitBranch && current && branchInfo"
      :repo="current.path"
      :branch="resplitBranch"
      :info="branchInfo"
      :base="resplitOpts.base"
      :move-off="resplitOpts.moveOff"
      :merge-into="roles?.startFrom"
      :protected-branch="!!roles?.protected.has(resplitBranch)"
      :into-children="resplitOpts.intoChildren"
      @created="onResplit"
      @close="resplitBranch = null"
    />

    <MergeDialog
      v-if="mergeRequest && current"
      :repo="current.path"
      :source="mergeRequest.source"
      :target="mergeRequest.target"
      :targets="localBranches.filter((b) => b !== mergeRequest!.source)"
      @merged="onMerged"
      @close="mergeRequest = null"
    />


    <CreatePrDialog
      v-if="prBranch && current && github?.repo"
      :repo="current.path"
      :branch="prBranch"
      :base="prBases[0] ?? 'main'"
      :bases="prBases"
      :repo-url="github.repo.webUrl"
      @pushed="refresh()"
      @created="onPrCreated"
      @close="prBranch = null"
    />

    <CleanupDialog
      v-if="showCleanup && current"
      :stale-days="staleDays"
      @settings="showCleanup = false; openSettings('general')"
      :repo="current.path"
      @changed="refresh()"
      @close="showCleanup = false"
    />
  </div>
</template>

<style scoped>
.app {
  display: flex;
  flex-direction: column;
  height: 100%;
}

.toolbar .icon {
  display: inline-flex;
  align-items: center;
  padding: 0.25rem 0.375rem;
}

.toolbar .icon.active {
  background: var(--bg);
  border-color: var(--accent, var(--border));
  box-shadow: inset 0 0.0625rem 0.125rem rgb(0 0 0 / 0.12);
}

.toolbar {
  display: flex;
  align-items: center;
  gap: 0.5rem;
  padding: 0.375rem 0.625rem;
  border-bottom: 0.0625rem solid var(--border);
}

/* Unpushed and unpulled commits on the Push and Pull buttons. */
.toolbar .count {
  margin-left: 0.3125rem;
  font-size: 0.6875rem;
  font-variant-numeric: tabular-nums;
  color: var(--text-muted);
}

.head-branch {
  display: flex;
  align-items: baseline;
  gap: 0.5rem;
  padding-left: 0.75rem;
  border-left: 0.0625rem solid var(--border);
}

.head-branch .muted {
  font-size: 0.6875rem;
}

.account {
  display: flex;
  align-items: center;
  gap: 0.375rem;
  margin-left: 0.25rem;
  border-color: transparent;
  background: transparent;
}

.account .muted {
  font-size: 0.6875rem;
}

.spacer {
  flex: 1;
}

.error-bar {
  display: flex;
  justify-content: space-between;
  gap: 0.75rem;
  padding: 0.375rem 0.75rem;
  color: var(--danger);
  border-bottom: 0.0625rem solid var(--border);
  white-space: pre-wrap;
  user-select: text;
}

.notice-bar {
  display: flex;
  justify-content: space-between;
  gap: 0.75rem;
  padding: 0.375rem 0.75rem;
  border-bottom: 0.0625rem solid var(--border);
  background: var(--diff-add);
  user-select: text;
}

.op-bar,
.stray-bar {
  display: flex;
  align-items: center;
  justify-content: space-between;
  gap: 0.75rem;
  padding: 0.5rem 0.75rem;
  background: var(--badge-local);
  color: var(--badge-local-text);
  border-bottom: 0.0625rem solid var(--border);
}

.op-bar.conflict {
  background: var(--diff-del);
  color: var(--text);
}

.op-actions {
  display: flex;
  gap: 0.375rem;
  flex: none;
}

.panes {
  flex: 1;
  min-height: 0;
  display: grid;
  grid-template-columns: var(--sidebar-width) minmax(0, 1fr) minmax(16.25rem, 28%);
}

.span-2 {
  grid-column: span 2;
}

.middle {
  display: grid;
  grid-template-rows: minmax(0, 1fr);
  min-height: 0;
  min-width: 0;
}

.middle > * {
  min-height: 0;
}

.divider {
  position: relative;
  cursor: row-resize;
  background: var(--border);
  transition: background-color var(--dur-fast) ease;
}

/* A taller grab area than the visible line. */
.divider::before {
  content: "";
  position: absolute;
  inset: -0.25rem 0;
  z-index: 1;
}

.divider:hover,
.divider:active {
  background: var(--accent);
}

.preview {
  animation: gm-fade-up var(--dur) var(--ease-out);
}

.welcome {
  flex: 1;
  display: flex;
  flex-direction: column;
  align-items: center;
  justify-content: center;
  gap: 0.5rem;
}

.welcome h1 {
  margin: 0;
  font-size: 1.125rem;
}

.folder-drop {
  position: fixed;
  inset: 0;
  z-index: 90;
  display: grid;
  place-items: center;
  background: var(--backdrop);
  color: var(--text);
  font-size: 1rem;
  font-weight: 600;
  pointer-events: none;
}

.welcome-actions {
  display: flex;
  gap: 0.375rem;
}
</style>
