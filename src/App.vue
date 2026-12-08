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
  RepoEntry,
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
import ProfilesDialog from "./components/ProfilesDialog.vue";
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
const staleDays = ref(Number(localStorage.getItem("staleDays")) || 90);
const graphView = ref<InstanceType<typeof GraphView> | null>(null);
const files = ref<FileStatus[]>([]);
const view = ref<"changes" | "history">(localStorage.getItem("view") === "changes" ? "changes" : "history");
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
const showProfiles = ref(false);
const prBranch = ref<string | null>(null);
let githubLoadedAt = 0;
const dialogOpen = computed(
  () =>
    showCleanup.value ||
    showProfiles.value ||
    reshapeBase.value !== undefined ||
    !!resplitBranch.value ||
    !!mergeRequest.value ||
    !!prBranch.value,
);
const localBranches = computed(
  () => branchInfo.value?.branches.filter((b) => b.kind === "local").map((b) => b.branch) ?? [],
);

watch(staleDays, (d) => localStorage.setItem("staleDays", String(d)));
watch(view, (v) => localStorage.setItem("view", v));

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
  return `Commits as ${who}. GitHub account: ${id.login.value ?? "none"}. Click to manage profiles.`;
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

async function openInWebStorm(file?: string) {
  if (!current.value) return;
  try {
    await api.openInWebStorm(current.value.path, file);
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
    return `${name} paused${step}: ${n} ${n === 1 ? "file has" : "files have"} conflicts. Resolve them in WebStorm, tick them in Changes, then Continue.`;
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

// Pick up changes made in WebStorm or the terminal when the window regains focus.
function onFocus() {
  if (dialogOpen.value || loading.value) return;
  void refresh();
  // GitHub is asked at most every two minutes on focus; Fetch and Refresh ask right away.
  if (Date.now() - githubLoadedAt > 120_000) void loadGithub();
}

onMounted(async () => {
  window.addEventListener("focus", onFocus);
  try {
    repos.value = await api.listRepos();
  } catch (e) {
    error.value = errorText(e);
  }
  const last = localStorage.getItem("currentRepo");
  await switchRepo(repos.value.find((r) => r.path === last) ?? repos.value[0] ?? null);
});
onBeforeUnmount(() => window.removeEventListener("focus", onFocus));
</script>

<template>
  <div class="app">
    <header class="toolbar">
      <RepoSwitcher :repos="repos" :current="current" @select="switchRepo" @add="addRepo" @remove="removeRepo" />
      <div v-if="current" class="head-branch">
        <span class="muted">Current branch</span>
        <strong>{{ headLabel }}</strong>
      </div>
      <button v-if="current && identity" class="account" :title="accountTitle" @click="showProfiles = true">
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
        <button title="Open this repository in WebStorm" @click="openInWebStorm()">Open in WebStorm</button>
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
      <ChangesView
        v-if="view === 'changes'"
        class="span-2"
        :repo="current.path"
        :files="files"
        :branch="branchInfo?.head ?? op?.branch ?? null"
        :splitting="op?.split ?? null"
        :version="version"
        @changed="refresh()"
        @committed="onCommitted"
        @error="error = $event"
        @open="openInWebStorm"
      />
      <GraphView
        v-if="view === 'history'"
        ref="graphView"
        :rows="graph?.rows ?? []"
        :max-cols="graph?.maxCols ?? 1"
        :truncated="graph?.truncated ?? false"
        :selected="selected"
        @select="select"
      />
      <CommitDetail
        v-if="view === 'history'"
        :detail="detail"
        :loading="detailLoading"
        :can-reshape="!!branchInfo?.head && op?.kind === 'none'"
        @open="openInWebStorm"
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

    <ProfilesDialog
      v-if="showProfiles && current"
      :repo="current.path"
      :repo-name="current.name"
      :identity="identity"
      @changed="(id) => { identity = id; void loadGithub(); }"
      @close="showProfiles = false"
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
      v-model:stale-days="staleDays"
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

.toolbar {
  display: flex;
  align-items: center;
  gap: 8px;
  padding: 6px 10px;
  border-bottom: 1px solid var(--border);
  background: var(--bg-subtle);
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
  grid-template-columns: 220px minmax(0, 1fr) minmax(260px, 28%);
}

.span-2 {
  grid-column: span 2;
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
