<script setup lang="ts">
import { computed, onBeforeUnmount, onMounted, ref, watch } from "vue";
import { open as openDialog } from "@tauri-apps/plugin-dialog";
import type { Branch, BranchInfo, CommitDetail as Detail, FileStatus, Graph, RepoEntry } from "./api";
import { api, errorText } from "./api";
import RepoSwitcher from "./components/RepoSwitcher.vue";
import BranchSidebar from "./components/BranchSidebar.vue";
import GraphView from "./components/GraphView.vue";
import CommitDetail from "./components/CommitDetail.vue";
import CleanupDialog from "./components/CleanupDialog.vue";
import ChangesView from "./components/ChangesView.vue";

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

watch(staleDays, (d) => localStorage.setItem("staleDays", String(d)));
watch(view, (v) => localStorage.setItem("view", v));

const headLabel = computed(() => {
  const info = branchInfo.value;
  if (!info) return "";
  return info.head ?? (info.headHash ? `detached at ${info.headHash.slice(0, 8)}` : "no commits");
});

let loadToken = 0;

async function refresh(opts: { resetView?: boolean } = {}) {
  const repo = current.value;
  if (!repo) return;
  const token = ++loadToken;
  loading.value = true;
  try {
    const [info, g, st] = await Promise.all([
      api.listBranches(repo.path),
      api.loadGraph(repo.path),
      api.workingStatus(repo.path),
    ]);
    if (token !== loadToken) return;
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
  selected.value = null;
  detail.value = null;
  error.value = null;
  if (repo) localStorage.setItem("currentRepo", repo.path);
  else localStorage.removeItem("currentRepo");
  await refresh({ resetView: true });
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

// Pick up changes made in WebStorm or the terminal when the window regains focus.
function onFocus() {
  if (!showCleanup.value && !loading.value) void refresh();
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
      <div class="spacer" />
      <template v-if="current">
        <button :disabled="fetching" title="git fetch --all --prune" @click="fetchAll">
          {{ fetching ? "Fetching..." : "Fetch" }}
        </button>
        <button :disabled="loading" title="Reload branches and history" @click="refresh()">Refresh</button>
        <button title="Open this repository in WebStorm" @click="openInWebStorm()">Open in WebStorm</button>
      </template>
    </header>

    <div v-if="error" class="error-bar">
      <span>{{ error }}</span>
      <button class="link" @click="error = null">Dismiss</button>
    </div>

    <main v-if="current" class="panes">
      <BranchSidebar
        :info="branchInfo"
        :stale-days="staleDays"
        :view="view"
        :change-count="files.length"
        @select="onBranch"
        @cleanup="showCleanup = true"
        @view="view = $event"
      />
      <ChangesView
        v-if="view === 'changes'"
        class="span-2"
        :repo="current.path"
        :files="files"
        :branch="branchInfo?.head ?? null"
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
        :detail="detail" :loading="detailLoading" @open="openInWebStorm" @select="selectAndReveal" />
    </main>

    <main v-else class="welcome">
      <h1>No repository selected</h1>
      <p class="muted">Add a folder that contains a git repository to get started.</p>
      <button class="primary" @click="addRepo">Add repository...</button>
    </main>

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
