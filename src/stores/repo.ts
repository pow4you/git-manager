import { defineStore } from "pinia";
import { computed, ref, watch } from "vue";
import type { BranchInfo, FileStatus, Graph, OperationState, Stash } from "@/api";
import { api } from "@/api";
import { branchingFor, resolveRoles } from "@/layout";
import { json, usePersisted } from "@/persisted";
import { useNoticesStore } from "./notices";
import { useReposStore } from "./repos";
import { useSettingsStore } from "./settings";

/** What git says about the open repository: branches, history, uncommitted files, stashes. */
/** Commits the graph loads at first. */
const GRAPH_LIMIT = 5000;

export const useRepoStore = defineStore("repo", () => {
  const notices = useNoticesStore();
  const repos = useReposStore();
  const settings = useSettingsStore();

  const branchInfo = ref<BranchInfo | null>(null);
  const graph = ref<Graph | null>(null);
  /** How many commits the graph loads; grows when older history is asked for (until M24 pages it). */
  const graphLimit = ref(GRAPH_LIMIT);
  /** Folded merges per repository path. */
  const foldedByRepo = usePersisted<Record<string, string[]>>("folded-merges", {}, json());
  const folded = computed(() => new Set(foldedByRepo.value[repos.current?.path ?? ""] ?? []));
  const files = ref<FileStatus[]>([]);
  const stashes = ref<Stash[]>([]);
  const op = ref<OperationState | null>(null);
  /** Bumped on every refresh so open diffs reload too. */
  const version = ref(0);
  const loading = ref(false);
  const fetching = ref(false);

  let loadToken = 0;

  /**
   * Reloads everything; false when it failed or a newer refresh took over. A successful reload
   * clears the error bar, unless `keepError` (the error is from the action that just ran).
   */
  async function refresh(opts: { keepError?: boolean } = {}): Promise<boolean> {
    const repo = repos.current;
    if (!repo) return false;
    const token = ++loadToken;
    loading.value = true;
    try {
      const [info, g, st, state, stashList] = await Promise.all([
        api.listBranches(repo.path),
        loadGraph(repo.path),
        api.workingStatus(repo.path),
        api.operationState(repo.path),
        api.stashList(repo.path).catch(() => [] as Stash[]),
      ]);
      if (token !== loadToken) return false;
      stashes.value = stashList;
      op.value = state;
      branchInfo.value = info;
      graph.value = g;
      files.value = st;
      version.value++;
      void loadGroupCounts();
      if (!opts.keepError) notices.clearError();
      return true;
    } catch (e) {
      if (token === loadToken) notices.fail(e);
      return false;
    } finally {
      if (token === loadToken) loading.value = false;
    }
  }

  function loadGraph(path: string) {
    return api.loadGraph(path, graphLimit.value, [...folded.value], settings.values.graphStashes);
  }

  /** Loads four times as much history (the "older history not shown" row, graph search). */
  async function loadMoreHistory() {
    if (!graph.value?.truncated) return;
    graphLimit.value *= 4;
    await reloadGraph();
  }

  /** Lays the graph out again: after folding, or showing or hiding stash rows. */
  async function reloadGraph() {
    const repo = repos.current;
    if (!repo) return;
    const token = ++loadToken;
    loading.value = true;
    try {
      const g = await loadGraph(repo.path);
      if (token === loadToken) graph.value = g;
    } catch (e) {
      if (token === loadToken) notices.fail(e);
    } finally {
      if (token === loadToken) loading.value = false;
    }
  }

  /** Folds or unfolds merges (the chevron on a merge row, ← and →, the graph menu). */
  function setFolded(hashes: Iterable<string>, fold: boolean) {
    const path = repos.current?.path;
    if (!path) return;
    const next = new Set(folded.value);
    for (const h of hashes) {
      if (fold) next.add(h);
      else next.delete(h);
    }
    foldedByRepo.value = { ...foldedByRepo.value, [path]: [...next] };
    void reloadGraph();
  }

  /** Fold every merge in the loaded history, or unfold all. */
  function foldAll(fold: boolean) {
    if (fold) setFolded((graph.value?.rows ?? []).filter((r) => r.parents.length > 1 && !r.stash).map((r) => r.hash), true);
    else setFolded(folded.value, false);
  }

  watch(
    () => settings.values.graphStashes,
    () => void reloadGraph(),
  );

  /** Forgets the previous repository's data. */
  function reset() {
    graphLimit.value = GRAPH_LIMIT;
    loadToken++;
    loading.value = false;
    branchInfo.value = null;
    graph.value = null;
    files.value = [];
    stashes.value = [];
    op.value = null;
  }

  let statusToken = 0;
  /**
   * Reloads only the uncommitted changes and the operation state: a file or the index changed
   * outside the app. A full refresh under way already covers it.
   */
  async function refreshStatus() {
    const repo = repos.current;
    if (!repo || loading.value) return;
    const mine = ++statusToken;
    const full = loadToken;
    try {
      const [st, state] = await Promise.all([api.workingStatus(repo.path), api.operationState(repo.path)]);
      if (mine !== statusToken || full !== loadToken || repos.current?.path !== repo.path) return;
      files.value = st;
      op.value = state;
      version.value++;
    } catch {
      // The next change or refresh tries again.
    }
  }

  /**
   * A fetch nobody asked for (focus, timer): every remote with `full`, else only those that moved.
   * Reloads when a remote branch changed; failures stay quiet, since no one is waiting for them.
   */
  async function backgroundFetch(full: boolean): Promise<boolean> {
    const repo = repos.current;
    if (!repo || fetching.value) return false;
    try {
      const moved = await api.backgroundFetch(repo.path, full);
      if (repos.current?.path !== repo.path) return false;
      if (moved) await refresh({ keepError: true });
      return moved;
    } catch (e) {
      console.debug("background fetch failed", e);
      return false;
    }
  }

  /** `git fetch --all --prune`, then reload; false when it failed. */
  async function fetch(): Promise<boolean> {
    const repo = repos.current;
    if (!repo) return false;
    fetching.value = true;
    try {
      await api.fetchAll(repo.path);
      await refresh();
      return true;
    } catch (e) {
      notices.fail(e);
      return false;
    } finally {
      fetching.value = false;
    }
  }

  // ----- Derived -----

  const localBranches = computed(
    () => branchInfo.value?.branches.filter((b) => b.kind === "local").map((b) => b.branch) ?? [],
  );
  const remoteBranchNames = computed(
    () => branchInfo.value?.branches.filter((b) => b.kind === "remote").map((b) => b.name) ?? [],
  );
  const headBranch = computed(() => branchInfo.value?.branches.find((b) => b.kind === "local" && b.isHead) ?? null);
  const hasRemote = computed(() => branchInfo.value?.branches.some((b) => b.kind === "remote") ?? false);
  const trackedChanges = computed(() => files.value.some((f) => !f.untracked));
  /** A rebase, merge, cherry-pick or revert is in progress. */
  const opBlocked = computed(() => !!op.value && op.value.kind !== "none");

  /** Roles of the branches under this repository's layout; null without a layout. */
  const roles = computed(() =>
    repos.current && branchInfo.value
      ? resolveRoles(branchingFor(settings.values, repos.current.path), branchInfo.value)
      : null,
  );
  const headProtected = computed(() => !!branchInfo.value?.head && !!roles.value?.protected.has(branchInfo.value.head));
  /** The checked-out branch has child branches (an epic): new branches go under it. */
  const headHasChildren = computed(() => {
    const head = branchInfo.value?.head;
    return !!head && Object.values(branchInfo.value?.parents ?? {}).includes(head);
  });

  /** Protected local branches with commits their upstream does not have; dismissed per tip. */
  const dismissedStray = ref(new Set<string>());
  const strayCommits = computed(() => {
    const r = roles.value;
    if (!r || !branchInfo.value) return null;
    const list = branchInfo.value.branches.filter(
      (b) =>
        b.kind === "local" &&
        r.protected.has(b.branch) &&
        b.upstream &&
        b.ahead > 0 &&
        !dismissedStray.value.has(`${b.branch}@${b.hash}`),
    );
    return list.find((b) => b.isHead) ?? list[0] ?? null;
  });

  function dismissStray() {
    const b = strayCommits.value;
    if (b) dismissedStray.value = new Set([...dismissedStray.value, `${b.branch}@${b.hash}`]);
  }

  /** Branches whose commits fall into independent groups ("3 changes" in the sidebar), by tip. */
  const groupCounts = ref<Record<string, number>>({});
  const groupCache = new Map<string, number>();
  let groupToken = 0;
  async function loadGroupCounts() {
    const repo = repos.current;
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

  return {
    branchInfo,
    graph,
    loadMoreHistory,
    reloadGraph,
    folded,
    setFolded,
    foldAll,
    files,
    stashes,
    op,
    version,
    loading,
    fetching,
    refresh,
    refreshStatus,
    reset,
    fetch,
    backgroundFetch,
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
    dismissStray,
    groupCounts,
    ownCommits,
  };
});
