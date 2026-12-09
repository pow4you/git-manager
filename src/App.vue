<script setup lang="ts">
import { computed, onBeforeUnmount, onMounted, ref, watch } from "vue";
import { open as openDialog } from "@tauri-apps/plugin-dialog";
import { openUrl } from "@tauri-apps/plugin-opener";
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
  RepoEntry,
  Settings,
} from "./api";
import { api, errorText } from "./api";
import RepoSwitcher from "./components/RepoSwitcher.vue";
import BranchSidebar from "./components/BranchSidebar.vue";
import GraphView from "./components/GraphView.vue";
import CommitDetail from "./components/CommitDetail.vue";
import CleanupDialog from "./components/CleanupDialog.vue";
import ChangesView from "./components/ChangesView.vue";
import ReshapeDialog from "./components/ReshapeDialog.vue";
import ResplitDialog from "./components/ResplitDialog.vue";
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
});
const staleDays = computed(() => settings.value.staleDays);
const settingsSection = ref<SettingsSection>("general");
const graphView = ref<InstanceType<typeof GraphView> | null>(null);
const files = ref<FileStatus[]>([]);
type View = "changes" | "history" | "settings";
const view = ref<View>(localStorage.getItem("view") === "changes" ? "changes" : "history");
// Bumped on every refresh so the open diff reloads too.
const version = ref(0);
const op = ref<OperationState | null>(null);
const opBusy = ref(false);
// `undefined` = closed; `null` = branch since it left the default branch; a revision = from there.
const reshapeBase = ref<string | null | undefined>(undefined);
const resplitBranch = ref<string | null>(null);
const mergeRequest = ref<{ source: string; target: string } | null>(null);
const notice = ref<string | null>(null);
const noticeUrl = ref<string | null>(null);
const identity = ref<Identity | null>(null);
const github = ref<GithubStatus | null>(null);
const githubLoading = ref(false);
const prBranch = ref<string | null>(null);
let githubLoadedAt = 0;
const dialogOpen = computed(
  () =>
    showCleanup.value ||
    reshapeBase.value !== undefined ||
    !!resplitBranch.value ||
    !!mergeRequest.value ||
    !!prBranch.value,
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
const previousView = ref<"changes" | "history">("history");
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
    const [info, g, st, state] = await Promise.all([
      api.listBranches(repo.path),
      api.loadGraph(repo.path),
      api.workingStatus(repo.path),
      api.operationState(repo.path),
    ]);
    if (token !== loadToken) return;
    op.value = state;
    branchInfo.value = info;
    graph.value = g;
    files.value = st;
    version.value++;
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
  () => (preview.value = null),
  () => !!preview.value,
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
  if (!hash || !repo) {
    detail.value = null;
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
  try {
    repos.value = await api.addRepo(folder);
    // The picked folder may be inside the repo; the longest matching repo path is the one added.
    const picked = folder.replace(/\\/g, "/").toLowerCase();
    const added = repos.value
      .filter((r) => picked.startsWith(r.path.toLowerCase()))
      .sort((a, b) => b.path.length - a.path.length)[0];
    if (added) await switchRepo(added);
  } catch (e) {
    error.value = errorText(e);
  }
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

async function onCommitted(hash: string) {
  await refresh();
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

async function runOp(action: (repo: string) => Promise<unknown>) {
  if (!current.value) return;
  opBusy.value = true;
  notice.value = null;
  noticeUrl.value = null;
  try {
    const result = await action(current.value.path);
    error.value = null;
    if (typeof result === "string" && result) notice.value = result;
  } catch (e) {
    error.value = errorText(e);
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
  });
}

async function onMerged(state: OperationState) {
  const req = mergeRequest.value;
  mergeRequest.value = null;
  op.value = state;
  if (state.conflicted.length) view.value = "changes";
  else if (req && state.kind === "none") notice.value = `Merged ${req.source} into ${req.target}.`;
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

onMounted(async () => {
  window.addEventListener("focus", onFocus);
  document.addEventListener("mousedown", onMouseDownOutside, true);
  document.addEventListener("click", onClickOutside, true);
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
});
</script>

<template>
  <div class="app">
    <header class="toolbar">
      <RepoSwitcher :repos="repos" :current="current" @select="switchRepo" @add="addRepo" @remove="removeRepo" />
      <div v-if="current" class="head-branch">
        <span class="muted">Current branch</span>
        <strong>{{ headLabel }}</strong>
      </div>
      <button v-if="current && identity" class="account"
        data-settings-toggle
        :title="accountTitle"
        @click="openSettings('accounts')">
        <span class="muted">Account</span>
        <strong>{{ accountLabel }}</strong>
        <span v-if="identity.login.value" class="muted">@{{ identity.login.value }}</span>
      </button>
      <div class="spacer" />
      <template v-if="current">
        <button :disabled="fetching" title="git fetch --all --prune" @click="fetchAll">
          {{ fetching ? "Fetching..." : "Fetch" }}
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
          @click="reshapeBase = null"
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
      </span>
      <button class="link" @click="notice = null">Dismiss</button>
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
        :github="github"
        @select="onBranch"
        @cleanup="showCleanup = true"
        @view="view = $event"
        @switch-to="switchTo"
        @merge="(source, target) => (mergeRequest = { source, target })"
        @resplit="resplitBranch = $event"
        @push="pushBranch"
        @create-pr="prBranch = $event"
        @open-url="openLink"
      />
      <SettingsView
        v-if="view === 'settings'"
        class="span-2 view-enter"
        :repo="current.path"
        :repo-name="current.name"
        :settings="settings"
        :identity="identity"
        :section="settingsSection"
        :blocked="settingsBlocked"
        @save="saveSettings"
        @dirty="(d) => { settingsDirty = d; if (!d) settingsBlocked = false; }"
        @leave="leaveSettings"
        @stay="settingsBlocked = false"
        @section="settingsSection = $event"
        @identity="(id) => { identity = id; void loadGithub(); }"
      />
      <ChangesView
        v-if="view === 'changes'"
        class="span-2 view-enter"
        :repo="current.path"
        :files="files"
        :branch="branchInfo?.head ?? op?.branch ?? null"
        :splitting="op?.split ?? null"
        :version="version"
        @changed="refresh()"
        @committed="onCommitted"
        @error="error = $event"
        @open="openInIde"
      />
      <div
        v-if="view === 'history'"
        ref="middle"
        class="middle view-enter"
        :style="preview ? { gridTemplateRows: `${previewSplit}fr 5px ${1 - previewSplit}fr` } : undefined"
      >
        <GraphView
          ref="graphView"
          :rows="graph?.rows ?? []"
          :max-cols="graph?.maxCols ?? 1"
          :truncated="graph?.truncated ?? false"
          :selected="selected"
          @select="select"
        />
        <template v-if="preview">
          <div
            class="divider"
            role="separator"
            aria-orientation="horizontal"
            title="Drag to resize"
            @pointerdown.prevent="startResize"
          />
          <DiffView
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
      <CommitDetail
        v-if="view === 'history'"
        :repo="current.path"
        :detail="detail"
        :loading="detailLoading"
        :preview-path="preview?.path ?? null"
        @preview="previewFile"
        :can-reshape="!!branchInfo?.head && op?.kind === 'none'"
        @open="openInIde"
        @select="selectAndReveal"
        @reshape="reshapeBase = `${$event}^`"
      />
    </main>

    <main v-else class="welcome">
      <h1>No repository selected</h1>
      <p class="muted">Add a folder that contains a git repository to get started.</p>
      <button class="primary" @click="addRepo">Add repository...</button>
    </main>

    <ReshapeDialog
      v-if="reshapeBase !== undefined && current"
      :repo="current.path"
      :base="reshapeBase"
      @applied="onReshaped"
      @close="reshapeBase = undefined"
    />

    <ResplitDialog
      v-if="resplitBranch && current && branchInfo"
      :repo="current.path"
      :branch="resplitBranch"
      :info="branchInfo"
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
  padding: 4px 6px;
}

.toolbar .icon.active {
  background: var(--bg);
  border-color: var(--accent, var(--border));
  box-shadow: inset 0 1px 2px rgb(0 0 0 / 0.12);
}

.toolbar {
  display: flex;
  align-items: center;
  gap: 8px;
  padding: 6px 10px;
  border-bottom: 1px solid var(--border);
}

.head-branch {
  display: flex;
  align-items: baseline;
  gap: 8px;
  padding-left: 12px;
  border-left: 1px solid var(--border);
}

.head-branch .muted {
  font-size: 11px;
}

.account {
  display: flex;
  align-items: baseline;
  gap: 6px;
  margin-left: 4px;
  border-color: transparent;
  background: transparent;
}

.account .muted {
  font-size: 11px;
}

.spacer {
  flex: 1;
}

.error-bar {
  display: flex;
  justify-content: space-between;
  gap: 12px;
  padding: 6px 12px;
  color: var(--danger);
  border-bottom: 1px solid var(--border);
  white-space: pre-wrap;
  user-select: text;
}

.notice-bar {
  display: flex;
  justify-content: space-between;
  gap: 12px;
  padding: 6px 12px;
  border-bottom: 1px solid var(--border);
  background: var(--diff-add);
  user-select: text;
}

.op-bar {
  display: flex;
  align-items: center;
  justify-content: space-between;
  gap: 12px;
  padding: 8px 12px;
  background: var(--badge-local);
  color: var(--badge-local-text);
  border-bottom: 1px solid var(--border);
}

.op-bar.conflict {
  background: var(--diff-del);
  color: var(--text);
}

.op-actions {
  display: flex;
  gap: 6px;
  flex: none;
}

.panes {
  flex: 1;
  min-height: 0;
  display: grid;
  grid-template-columns: var(--sidebar-width) minmax(0, 1fr) minmax(260px, 28%);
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
  inset: -4px 0;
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
  gap: 8px;
}

.welcome h1 {
  margin: 0;
  font-size: 18px;
}
</style>
