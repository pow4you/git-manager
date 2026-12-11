<script setup lang="ts">
import { computed, onBeforeUnmount, onMounted, ref, watch } from "vue";
import { getCurrentWebview } from "@tauri-apps/api/webview";
import { SettingsIcon } from "lucide-vue-next";
import type { DropDetail } from "./drag";
import type { Branch, FileChange, FileStatus, RefLabel, RepoEntry, Row, Stash } from "./api";
import { api, WORK_TREE } from "./api";
import { t } from "./i18n";
import type { MenuEntry } from "./menus";
import { branchItems, commitItems, dropCommitItems } from "./menus";
import { useEscapeLayer } from "./layers";
import { useDialogsStore } from "./stores/dialogs";
import { useGithubStore } from "./stores/github";
import { useHistoryStore } from "./stores/history";
import { useNoticesStore } from "./stores/notices";
import { useOperationsStore } from "./stores/operations";
import { useQueueStore } from "./stores/queue";
import { useRepoStore } from "./stores/repo";
import { useReposStore } from "./stores/repos";
import { useSettingsStore } from "./stores/settings";
import { useUiStore } from "./stores/ui";
import DialogHost from "@/components/app/DialogHost.vue";
import AvatarImg from "@/components/ui/AvatarImg.vue";
import DragGhost from "./components/DragGhost.vue";
import ContextMenu from "./components/ContextMenu.vue";
import WorkTreeDetail from "./components/WorkTreeDetail.vue";
import RepoSwitcher from "./components/RepoSwitcher.vue";
import BranchSwitcher from "./components/BranchSwitcher.vue";
import BranchSidebar from "./components/BranchSidebar.vue";
import GraphView from "./components/GraphView.vue";
import CommitDetail from "./components/CommitDetail.vue";
import ChangesView from "./components/ChangesView.vue";
import QueueView from "./components/QueueView.vue";
import SettingsView from "./components/SettingsView.vue";
import DiffView from "./components/DiffView.vue";
import type { CommitFileRef } from "./components/DiffView.vue";

const dialogs = useDialogsStore();
const github = useGithubStore();
const history = useHistoryStore();
const notices = useNoticesStore();
const reposStore = useReposStore();
const repoStore = useRepoStore();
const settingsStore = useSettingsStore();
const { error, notice, url: noticeUrl, action: noticeAction } = storeToRefs(notices);
const { list: repos, current } = storeToRefs(reposStore);
const {
  branchInfo,
  graph,
  files,
  stashes,
  op,
  version,
  loading,
  fetching,
  localBranches,
  remoteBranchNames,
  headBranch,
  hasRemote,
  trackedChanges,
  opBlocked,
  roles,
  headProtected,
  headHasChildren,
  strayCommits,
  groupCounts,
  ownCommits,
} = storeToRefs(repoStore);
const { values: settings, staleDays, ideName } = storeToRefs(settingsStore);
const selected = ref<string | null>(null);
const detail = ref<Detail | null>(null);
const detailLoading = ref(false);
const showCleanup = ref(false);
const settingsSection = ref<SettingsSection>("general");
type View = "changes" | "history" | "queue" | "settings";
const savedView = localStorage.getItem("view");
const view = ref<View>(savedView === "changes" || savedView === "queue" ? savedView : "history");
const opBusy = ref(false);
const reshapeBase = ref<string | null | undefined>(undefined);
const resplitBranch = ref<string | null>(null);
const resplitOpts = ref<{ base?: string | null; moveOff?: boolean; intoChildren?: boolean }>({});
function openResplit(branch: string, opts: { base?: string | null; moveOff?: boolean; intoChildren?: boolean } = {}) {
  resplitOpts.value = opts;
  resplitBranch.value = branch;
}
const reviewPlan = ref<CommitPlan | null>(null);
const schedule = ref<{ mode: "push" | "drip" | "commit"; branch: string; message?: string } | null>(null);
const redateBranch = ref<string | null>(null);
const queueCount = computed(() => queue.value?.items.filter((i) => i.state !== "done").length ?? 0);
const changesView = ref<{ clearMessage: () => void } | null>(null);
const mergeRequest = ref<{ source: string; target: string } | null>(null);
const identity = ref<Identity | null>(null);
const githubLoading = ref(false);
const prBranch = ref<string | null>(null);
let githubLoadedAt = 0;
const reshapePreset = ref<ReshapePreset | null>(null);
const syncDialog = ref<{ mode: "pull" | "update"; info: Divergence; bases?: string[] } | null>(null);
const showStash = ref(false);
const showNewRepo = ref(false);
const showClone = ref(false);
const showPublish = ref(false);
const branchDialog = ref<
  { mode: "create"; start: string; commitLabel?: string; subject?: string; parent?: string } | { mode: "rename"; from: string } | null
>(null);
const parentDialog = ref<string | null>(null);
const targetDialog = ref<{ mode: "move" | "copy"; hash: string; subject: string } | null>(null);
const dialogOpen = computed(
  () =>
    showCleanup.value ||
    reshapeBase.value !== undefined ||
    !!resplitBranch.value ||
    !!reviewPlan.value ||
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
const previousView = ref<"changes" | "history" | "queue">("history");
const settingsDirty = ref(false);
const settingsBlocked = ref(false);
const operations = useOperationsStore();
const queue = useQueueStore();
const repo = useRepoStore();
const repos = useReposStore();
const settings = useSettingsStore();
const ui = useUiStore();

// ----- Settings: closes on Escape or a click outside it, unless edits are unsaved -----

let swallowClick = false;
function onMouseDownOutside(e: MouseEvent) {
  swallowClick = false;
  if (ui.view !== "settings" || dialogs.isOpen) return;
  const target = e.target as Element | null;
  if (!target || target.closest(".settings, [data-settings-toggle]")) return;
  if (!ui.closeSettings()) {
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
const headLabel = computed(() => {
  const info = branchInfo.value;
  if (!info) return "";
  if (op.value?.kind === "rebase" && op.value.branch) return `${op.value.branch} (rebasing)`;
  return info.head ?? (info.headHash ? `detached at ${info.headHash.slice(0, 8)}` : "no commits");
});
useEscapeLayer(ui.closeSettings, () => ui.view === "settings");

async function refresh(opts: { resetView?: boolean } = {}) {
  if (!(await repoStore.refresh())) return;
  const info = branchInfo.value!;
  const rows = graph.value!.rows;
  if (opts.resetView) graphView.value?.scrollToTop();
  const keep = selected.value && rows.some((r) => r.hash === selected.value);
  if (!keep) select(info.headHash && rows.some((r) => r.hash === info.headHash) ? info.headHash : rows[0]?.hash ?? null);
}
function moveStrayCommits() {
  const b = strayCommits.value;
  if (b?.upstream) openResplit(b.branch, { base: b.upstream, moveOff: true });
}
let startPeriodAfterMerge = false;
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
// ----- Toolbar -----

const accountLabel = computed(() => {
  const id = github.identity;
  if (!id) return "";
  return id.name.value ?? "No name set";
});

const accountTitle = computed(() => {
  const id = github.identity;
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
  openUrl(url).catch((e) => notices.fail(e));
}
// ----- Graph: scrolling asked for by the history store -----

function pushBranch(branch: string) {
  void runOp(async (repo) => {
    const msg = await api.pushBranch(repo, branch);
    void loadGithub();
    return msg;
  });
}
const graphView = ref<InstanceType<typeof GraphView> | null>(null);
watch(
  () => history.reveal,
  (r) => r && graphView.value?.scrollToHash(r.hash),
);
watch(
  () => history.scrollTop,
  () => graphView.value?.scrollToTop(),
);

async function onPrCreated(pr: PullRequest) {
  prBranch.value = null;
  notice.value = `Opened pull request #${pr.number}: ${pr.title}`;
  noticeUrl.value = pr.url;
  await refresh();
  await loadGithub();
}
const workTreeLabel = computed(() => {
  if (repo.opBlocked) return operations.title;
  let added = 0;
  let deleted = 0;
  for (const f of repo.files) {
    if (!f.lines || f.lines.binary) continue;
    added += f.lines.added;
    deleted += f.lines.deleted;
  }
  return t("history.workTree", { added, deleted }, repo.files.length);
});

// ----- Commit preview: a file of the selected commit, shown below the graph -----

const preview = ref<CommitFileRef | null>(null);
/** Path of the uncommitted file shown below the graph while the work tree row is selected. */
const workTreePreview = ref<string | null>(null);
const workTreeFile = computed(() => repo.files.find((f) => f.path === workTreePreview.value) ?? null);
const previewOpen = computed(() => !!preview.value || !!workTreeFile.value);
const previewSplit = ref(Number(localStorage.getItem("previewSplit")) || 0.55);
const middle = ref<HTMLElement | null>(null);

function previewFile(f: FileChange) {
  if (!history.detail) return;
  preview.value = { hash: history.detail.hash, path: f.path, oldPath: f.oldPath, status: f.status };
}

}

// Another commit keeps the preview on the same file if it has it, else its first file.
watch(
  () => history.detail,
  (d) => {
    if (!preview.value) return;
    if (!d || !d.files.length) {
      preview.value = null;
      return;
    }
    previewFile(d.files.find((f) => f.path === preview.value!.path) ?? d.files[0]);
  },
);
watch(
  () => history.selected,
  (hash) => hash !== WORK_TREE && (workTreePreview.value = null),
);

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
function onBranch(b: Branch) {
  view.value = "history";
  if (graph.value?.rows.some((r) => r.hash === b.hash)) selectAndReveal(b.hash);
  else error.value = `${b.name} points to a commit older than the loaded history.`;
}
async function addRepo() {
  const folder = await reposStore.pickFolder();
  if (folder) await addRepoFolders([folder]);
}
async function addRepoFolders(folders: string[]) {
  const { added, problems } = await reposStore.addFolders(folders);
  if (added) await switchRepo(added);
  error.value = problems.length ? problems.join("\n") : null;
}
async function removeRepo(repo: RepoEntry) {
  await reposStore.remove(repo);
  if (current.value?.path === repo.path) await switchRepo(repos.value[0] ?? null);
}
async function fetchAll() {
  if (await repoStore.fetch()) void loadGithub();
}
async function onReshaped(state: OperationState) {
  reshapeBase.value = undefined;
  op.value = state;
  // A split stops the rebase so the commit can be redone in parts in Changes.
  if (state.split || state.conflicted.length) view.value = "changes";
  await refresh();
}
function openNewBranch() {
  const head = branchInfo.value?.head ?? null;
  branchDialog.value = headHasChildren.value && head
    ? { mode: "create", start: head, parent: head }
    : { mode: "create", start: roles.value?.startFrom ?? head ?? "HEAD", parent: undefined };
}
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
function onQueued(state: QueueState, text: string) {
  if (schedule.value?.mode === "commit") changesView.value?.clearMessage();
  schedule.value = null;
  queue.value = state;
  notice.value = text;
}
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
async function onResplit(message: string) {
  resplitBranch.value = null;
  notice.value = message;
  await refresh();
}
// ----- Context menus -----

const ctxMenu = ref<{ x: number; y: number; title: string; items: MenuEntry[] } | null>(null);

// Another repository: nothing of the previous one stays open.
watch(
  () => repos.current?.path,
  () => {
    preview.value = null;
    workTreePreview.value = null;
    ctxMenu.value = null;
  },
);

function openBranchMenu(b: Branch, x: number, y: number) {
  ctxMenu.value = {
    x,
    y,
    title: b.name,
    items: branchItems(b, repo.branchInfo, github.status, {
      switchTo: operations.switchTo,
      merge: operations.merge,
      updateFrom: operations.updateFrom,
      push: operations.push,
      createPr: (branch) => dialogs.open("createPr", { branch }),
      openUrl: github.open,
      resplit: (branch) => operations.resplit(branch),
      pushLater: (branch) => dialogs.open("schedule", { mode: "push", branch }),
      drip: (branch) => dialogs.open("schedule", { mode: "drip", branch }),
      redate: (branch) => dialogs.open("redate", { branch }),
      newBranch: (start) => dialogs.open("branch", { mode: "create", start, parent: repo.branchInfo?.parents[start] }),
      newChild: (parent) => dialogs.open("branch", { mode: "create", start: parent, parent }),
      setParent: (branch) => dialogs.open("parent", { branch }),
      setBranchOff: (branch, on) => void operations.setBranchOff(branch, on),
      intoChildren: (branch) => operations.resplit(branch, { intoChildren: true }),
      rename: (from) => dialogs.open("branch", { mode: "rename", from }),
      remove: (b) => void operations.deleteBranch(b),
    }),
  };
}

/** A branch label on a graph row opens the same menu as the sidebar. */
function openRefMenu(label: RefLabel, x: number, y: number) {
  const list = repo.branchInfo?.branches ?? [];
  const b =
    label.kind === "remote"
      ? list.find((x) => x.kind === "remote" && x.name === label.name)
      : list.find((x) => x.kind === "local" && x.branch === label.name);
  if (b) openBranchMenu(b, x, y);
}

let menuToken = 0;
async function openRowMenu(row: Row, x: number, y: number) {
  const current = repos.current;
  if (!current) return;
  if (row.hash === WORK_TREE) {
    ctxMenu.value = {
      x,
      y,
      title: "Uncommitted changes",
      items: [{ label: "Open Changes", run: () => (ui.view = "changes") }],
    };
    return;
  }
  const mine = ++menuToken;
  try {
    const [ctx, d] = await Promise.all([
      api.commitContext(current.path, row.hash),
      history.detail?.hash === row.hash ? Promise.resolve(history.detail) : api.commitDetail(current.path, row.hash),
    ]);
    if (mine !== menuToken) return;
    ctxMenu.value = {
      x,
      y,
      title: `${row.hash.slice(0, 7)} ${row.subject}`,
      items: commitItems(row, ctx, d.message, repo.opBlocked, github.status, {
        newBranch: (hash) =>
          dialogs.open("branch", { mode: "create", start: hash, commitLabel: `${hash.slice(0, 7)} ${row.subject}`, subject: row.subject }),
        move: (r) => dialogs.open("commitTarget", { mode: "move", hash: r.hash, subject: r.subject }),
        copy: (r) => dialogs.open("commitTarget", { mode: "copy", hash: r.hash, subject: r.subject }),
        reshapeFrom: (hash) => operations.reshape(`${hash}^`),
        preset: (r, action) =>
          operations.reshape(action === "squash" ? `${r.hash}~2` : `${r.hash}^`, { hash: r.hash, action }),
        revert: (r) => void operations.revert(r),
        reset: (r) => void operations.resetTo(r),
        checkout: (r) => void operations.checkout(r),
        copyText: operations.copyText,
        openUrl: github.open,
      }),
    };
  } catch (e) {
    if (mine === menuToken) notices.fail(e);
  }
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
const pushRemote = computed(() => github.value?.repo?.remote ?? headBranch.value?.upstream?.split("/")[0] ?? "origin");
const canPush = computed(() => {
  const b = headBranch.value;
  return !!b && (hasRemote.value || !!github.value?.repo) && (!b.upstream || b.ahead > 0);
});
function say(message: string, action?: { label: string; run: () => void }) {
  notice.value = message;
  noticeUrl.value = null;
  noticeAction.value = action ? { for: message, ...action } : null;
}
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
function chooseSync(how: "merge" | "rebase", other: string) {
  const d = syncDialog.value;
  syncDialog.value = null;
  if (!d) return;
  if (d.mode === "pull") void runOp((repo) => api.pull(repo, how), "pulling");
  else void runOp((repo) => api.updateFrom(repo, other, how), `updating from ${other}`);
}
function openStashMenu(s: Stash, x: number, y: number) {
  const blocked = repo.opBlocked ? "An operation is in progress." : false;
  ctxMenu.value = {
    x,
    y,
    title: s.message,
    items: [
      {
        label: "Apply",
        command: `git stash apply ${s.name} (keeps the stash)`,
        disabled: blocked,
        run: () => operations.applyStash(s, false),
      },
      {
        label: "Pop",
        command: `git stash pop ${s.name} (apply, then remove the stash)`,
        disabled: blocked,
        run: () => operations.applyStash(s, true),
      },
      "separator",
      { label: "Drop...", command: `git stash drop ${s.name}`, danger: true, run: () => void operations.dropStash(s) },
    ],
  };
}

const defaultParent = computed(() => reposStore.defaultParent);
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
function requestMerge(source: string, target: string) {
  const open = () => (mergeRequest.value = { source, target });
  // Merging into the checked-out branch runs in the work tree.
  if (target === branchInfo.value?.head) withCleanTree(`merging into ${target}`, open);
  else open();
}
/** A branch dropped on a branch merges; a commit opens Move here / Copy here. */
async function onDropOnBranch(d: DropDetail, target: string) {
  const current = repos.current;
  if (!current) return;
  if (d.payload.tags.includes("branch")) return operations.merge(d.payload.id, target);
  const hash = d.payload.id;
  try {
    const ctx = await api.commitContext(current.path, hash);
    ctxMenu.value = {
      x: d.x,
      y: d.y,
      title: d.payload.label,
      items: dropCommitItems(hash, ctx, target, repo.opBlocked, {
        move: () => operations.moveCommit(hash, target),
        copy: () => operations.copyCommit(hash, target),
      }),
    };
  } catch (e) {
    notices.fail(e);
  }
}

// ----- Window -----

async function onStashed(s: Stash) {
  showStash.value = false;
  say(`Stashed your changes as "${s.message}".`, restoreAction(s));
  await refresh();
// Pick up changes made in the IDE or the terminal when the window regains focus.
function onFocus() {
  if (dialogs.isOpen || repo.loading || !settings.values.refreshOnFocus) return;
  void repo.refresh();
  if (settings.values.githubOnFocus) github.loadIfStale();
}

/** A folder from Explorer is being dragged over the window. */
const folderDrop = ref(false);
let unlistenDragDrop: (() => void) | null = null;
let unlistenQueue: (() => void) | null = null;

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
        void repos.addAndOpen(p.paths);
      }
    });
  } catch {
    // Not running in Tauri (the browser preview).
  }
  unlistenQueue = await queue.listenForRuns();
  void queue.load();
  let first: RepoEntry | null = null;
  try {
    await settings.load();
    first = await repos.load();
  } catch (e) {
    notices.fail(e);
  }
  await repos.open(first);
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
        :repos="repos.list"
        :current="repos.current"
        @select="repos.open"
        @add="repos.addExisting"
        @create="dialogs.open('newRepo')"
        @clone="dialogs.open('clone')"
        @remove="repos.remove"
      />
      <BranchSwitcher
        v-if="repos.current"
        :info="repo.branchInfo"
        :label="operations.headLabel"
        @switch="operations.switchTo"
        @new-branch="operations.newBranch"
      />
      <div class="spacer" />
      <template v-if="repos.current">
        <button :disabled="repo.fetching" title="git fetch --all --prune" @click="operations.fetch">
          {{ repo.fetching ? "Fetching..." : "Fetch" }}
        </button>
        <button
          v-if="repo.headBranch && !github.canPublish"
          :disabled="operations.busy || repo.opBlocked || !repo.headBranch.upstream"
          :title="
            repo.headBranch.upstream
              ? `Fetch, then bring ${repo.headBranch.upstream} into ${repo.headBranch.branch} (fast-forward; merge or rebase if both have new commits)`
              : `${repo.headBranch.branch} has no upstream branch yet. Push it first.`
          "
          @click="operations.pull"
        >
          Pull<span v-if="repo.headBranch.behind" class="count">&darr;{{ repo.headBranch.behind }}</span>
        </button>
        <button
          v-if="repo.headBranch && github.canPush"
          :disabled="operations.busy || repo.opBlocked"
          :title="`git push --set-upstream ${github.pushRemote} ${repo.headBranch.branch} (never forced)`"
          @click="operations.push(repo.headBranch.branch)"
        >
          Push<span v-if="repo.headBranch.ahead" class="count">&uarr;{{ repo.headBranch.ahead }}</span
          ><span v-else-if="!repo.headBranch.upstream" class="count">new</span>
        </button>
        <button
          v-if="repo.headBranch && github.canPublish"
          :disabled="operations.busy || repo.opBlocked"
          title="Create this repository on GitHub, add it as a remote and push the current branch"
          @click="dialogs.open('publish')"
        >
          Publish
        </button>
        <button
          v-if="repo.op?.undo"
          :disabled="operations.busy"
          :title="`Undo ${repo.op.undo}: put the branches it changed back where they were`"
          @click="operations.undo"
        >
          Undo
        </button>
        <button
          :disabled="!repo.branchInfo?.head || repo.op?.kind !== 'none'"
          title="Reorder, reword, squash, split or drop the commits of the current branch"
          @click="operations.reshape(null)"
        >
          Reshape...
        </button>
        <button
          :disabled="repo.loading"
          title="Reload branches and history, and pull requests and checks from GitHub"
          @click="operations.reload"
        >
          Refresh
        </button>
        <button :title="`Open this repository in ${settings.ideName} (change in Settings, IDE)`" @click="operations.openInIde()">
          Open in {{ settings.ideName }}
        </button>
        <button
          v-if="github.identity"
          class="account"
          data-settings-toggle
          :title="accountTitle"
          @click="ui.openSettings('accounts')"
        >
          <AvatarImg :login="github.identity.login.value" :label="accountLabel" :size="1.125" />
          <strong>{{ accountLabel }}</strong>
          <span v-if="github.identity.login.value" class="muted">@{{ github.identity.login.value }}</span>
        </button>
        <button
          class="icon"
          :class="{ active: ui.view === 'settings' }"
          data-settings-toggle
          title="Settings"
          aria-label="Settings"
          :aria-pressed="ui.view === 'settings'"
          @click="ui.toggleSettings"
        >
          <SettingsIcon :size="16" :stroke-width="1.75" aria-hidden="true" />
        </button>
      </template>
    </header>

    <div v-if="notices.error" class="error-bar">
      <span>{{ notices.error }}</span>
      <button class="link" @click="notices.clearError">Dismiss</button>
    </div>

    <div v-if="notices.notice && !notices.error" class="notice-bar">
      <span>
        {{ notices.notice }}
        <button v-if="notices.url" class="link" @click="github.open(notices.url)">Open on GitHub</button>
        <button v-if="notices.action && notices.action.for === notices.notice" class="link" @click="notices.action.run()">
          {{ notices.action.label }}
        </button>
      </span>
      <button class="link" @click="notices.dismissNotice">Dismiss</button>
    </div>

    <div v-if="repo.strayCommits && !operations.message" class="stray-bar">
      <span>
        {{ repo.strayCommits.branch }} has {{ repo.strayCommits.ahead }}
        {{ repo.strayCommits.ahead === 1 ? "commit" : "commits" }} that {{ repo.strayCommits.upstream }} does not have, and
        {{ repo.strayCommits.branch }} is protected.
      </span>
      <span class="op-actions">
        <button
          class="primary"
          title="Open the resplit board with these commits grouped into branches"
          @click="operations.moveStrayCommits"
        >
          Move to branches
        </button>
        <button class="link" @click="repo.dismissStray">Dismiss</button>
      </span>
    </div>

    <div v-if="operations.message" class="op-bar" :class="{ conflict: repo.op?.conflicted.length }">
      <span>{{ operations.message }}</span>
      <span class="op-actions">
        <button
          class="primary"
          :disabled="operations.busy || !operations.canContinue"
          :title="operations.canContinue ? 'Continue the operation' : 'Not ready yet; see the message'"
          @click="operations.continueOp"
        >
          Continue
        </button>
        <button :disabled="operations.busy" title="Stop and put the branch back as it was" @click="operations.abortOp">
          Abort
        </button>
      </span>
    </div>

    <main v-if="repos.current" class="panes">
      <BranchSidebar
        :info="repo.branchInfo"
        :stale-days="settings.staleDays"
        :view="ui.view"
        :change-count="repo.files.length"
        :queue-count="queue.count"
        :github="github.status"
        :roles="repo.roles"
        :group-counts="repo.groupCounts"
        :stashes="repo.stashes"
        @select="history.showBranch"
        @cleanup="dialogs.open('cleanup')"
        @view="ui.view = $event"
        @menu="openBranchMenu"
        @new-branch="operations.newBranch"
        @start-period="operations.startPeriod"
        @close-period="operations.closePeriod"
        @promote="operations.promote"
        @resplit="operations.resplit($event)"
        @stash-menu="openStashMenu"
        @new-stash="dialogs.open('stash')"
        @open-url="github.open"
        @drop="onDropOnBranch"
      />
      <SettingsView
        v-if="ui.view === 'settings'"
        class="span-2 view-enter"
        :repo="repos.current.path"
        :repo-name="repos.current.name"
        :settings="settings.values"
        :identity="github.identity"
        :branch-info="repo.branchInfo"
        :section="ui.settingsSection"
        :blocked="ui.settingsBlocked"
        @save="settings.save"
        @dirty="ui.setSettingsDirty"
        @leave="ui.leaveSettings"
        @stay="ui.settingsBlocked = false"
        @section="ui.settingsSection = $event"
        @identity="(id) => { github.identity = id; void github.load(); }"
      />
      <QueueView
        v-if="ui.view === 'queue'"
        class="span-2 view-enter"
        :state="queue.state"
        :repos="repos.list"
        @changed="queue.state = $event"
        @ran="queue.load"
        @error="notices.fail"
      />
      <ChangesView
        v-if="ui.view === 'changes'"
        class="span-2 view-enter"
        :repo="repos.current.path"
        :files="repo.files"
        :branch="repo.branchInfo?.head ?? repo.op?.branch ?? null"
        :splitting="repo.op?.split ?? null"
        :version="repo.version"
        :protected-branch="repo.headProtected"
        :start-from="repo.roles?.startFrom ?? null"
      />
      <div
        v-if="ui.view === 'history'"
        ref="middle"
        class="middle view-enter"
        :style="previewOpen ? { gridTemplateRows: `${previewSplit}fr 0.3125rem ${1 - previewSplit}fr` } : undefined"
      >
        <GraphView
          ref="graphView"
          :rows="repo.graph?.rows ?? []"
          :max-cols="repo.graph?.maxCols ?? 1"
          :truncated="repo.graph?.truncated ?? false"
          :selected="history.selected"
          :work-tree-label="workTreeLabel"
          :reorderable="repo.ownCommits"
          @select="history.select"
          @row-menu="openRowMenu"
          @ref-menu="openRefMenu"
          @ref-drop="onDropOnBranch"
          @reorder="operations.reorder"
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
            :repo="repos.current.path"
            :file="workTreeFile"
            :version="repo.version"
            closable
            @changed="repo.refresh()"
            @open="operations.openInIde"
            @error="notices.fail"
            @close="workTreePreview = null"
          />
          <DiffView
            v-else-if="preview"
            class="preview"
            :repo="repos.current.path"
            :commit="preview"
            closable
            @open="operations.openInIde"
            @error="notices.fail"
            @close="preview = null"
          />
        </template>
      </div>
      <WorkTreeDetail
        v-if="ui.view === 'history' && history.selected === WORK_TREE"
        :repo="repos.current.path"
        :files="repo.files"
        :op="repo.op"
        :op-message="operations.message"
        :preview-path="workTreePreview"
        @preview="previewWorkTreeFile"
        @open="operations.openInIde"
        @changes="ui.view = 'changes'"
      />
      <CommitDetail
        v-else-if="ui.view === 'history'"
        :repo="repos.current.path"
        :detail="history.detail"
        :loading="history.loading"
        :preview-path="preview?.path ?? null"
        :can-reshape="!!repo.branchInfo?.head && repo.op?.kind === 'none'"
        @preview="previewFile"
        @open="operations.openInIde"
        @select="history.selectAndReveal"
        @reshape="operations.reshape(`${$event}^`)"
      />
    </main>

    <main v-else class="welcome">
      <h1>No repository selected</h1>
      <p class="muted">Add a folder that contains a git repository, start a new one, or clone one from GitHub.</p>
      <div class="welcome-actions">
        <button class="primary" @click="repos.addExisting">Add existing...</button>
        <button @click="dialogs.open('newRepo')">New repository...</button>
        <button @click="dialogs.open('clone')">Clone...</button>
      </div>
    </main>

    <DragGhost />
    <div v-if="folderDrop" class="folder-drop">Drop a folder to add it as a repository</div>

    <ContextMenu
      v-if="ctxMenu"
      :x="ctxMenu.x"
      :y="ctxMenu.y"
      :title="ctxMenu.title"
      :items="ctxMenu.items"
      @close="ctxMenu = null"
    />

    <DialogHost />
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

/* At the right end, before Settings, set off from the repository buttons by a rule. */
.account {
  display: flex;
  align-items: center;
  gap: 0.375rem;
  margin-left: 0.25rem;
  padding-left: 0.75rem;
  border-left: 0.0625rem solid var(--border) !important;
  border-radius: 0;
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
