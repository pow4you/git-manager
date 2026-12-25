// View-model: history: the selected commit and its details, the preview below the graph, the
// branch under the mouse, graph search, search everything and the graph's columns. Reads the
// history, graphSearch, search and graphColumns stores first, asks the backend
// (`@/gateway/history`) when it has to, and writes what comes back into them. Views read this,
// never the stores.
//
// Besides the selection it has five parts, read as `useHistoryVM().graphSearch`, `.search`,
// `.columns`, `.changes` (change IDs, `changeIds.ts`) and `.scope` (which branches the graph shows, `graphScope.ts`), so the views that use one part keep their names.
//
// The graph's pages and folds are loaded here; when another version of the graph is there, sync
// asks for its first page through `loadGraphPage` and hands it back to `applyGraphPage`.
import { defineStore, storeToRefs } from "pinia";
import { computed, reactive, watch } from "vue";
import type { Branch } from "@/gateway/branches";
import type { FileStatus } from "@/gateway/changes";
import type { CommitDetail, FileChange, GraphPage } from "@/gateway/history";
import { WORKTREE_PREFIX, WORK_TREE, historyApi } from "@/gateway/history";
import type { Since } from "@/gateway/saved";
/** The backend's markers: the work tree row's hash, and a file whose contents were never downloaded. Views take them from here. */
export { NOT_DOWNLOADED, WORK_TREE } from "@/gateway/history";
import { relativeTime, shortSha } from "@/format";
import { fuzzyFind, wordFind } from "@/fuzzy";
import type { MessageKey } from "@/i18n";
import { t } from "@/i18n";
import { ACTION_TOPICS, appActions, topicOf } from "@/menus/app";
import { branchItems } from "@/menus/branch";
import { graphItems } from "@/menus/graph";
import { openStashMenu } from "@/menus/stash";
import type { FlatAction } from "@/menus/types";
import { flatten } from "@/menus/types";
import { newest } from "@/newest";
import { useBranchesStore } from "@/stores/branches";
import type { GraphColumn } from "@/stores/graphColumns";
import { COLUMNS, COLUMN_DEFAULTS, COLUMN_MAX, COLUMN_MIN, useGraphColumnsStore } from "@/stores/graphColumns";
import { useGraphSearchStore } from "@/stores/graphSearch";
import { useHistoryStore } from "@/stores/history";
import { useNoticesStore } from "@/stores/notices";
import { useRepoStore } from "@/stores/repo";
import { useReposStore } from "@/stores/repos";
import type { RecentPick, Result, ResultGroup, ResultKind } from "@/stores/search";
import { useSearchStore } from "@/stores/search";
import { useSettingsStore } from "@/stores/settings";
import type { SettingsSection } from "@/stores/ui";
import { useUiStore } from "@/stores/ui";
import { useRepositoriesVM } from "./repositories";
import { useSyncVM } from "./sync";
import { useBranchesVM } from "./branches";
import { useRewriteVM } from "./rewrite";
import { useAppVM } from "./app";
import { changeIds } from "./changeIds";
import { graphScope } from "./graphScope";

/** Rows in a page of the graph: the first page, and each one loaded near the end (`graph::PAGE`). */
const GRAPH_PAGE = 2000;
/** Graph search asks git this long after the last key. */
const GRAPH_SEARCH_DELAY_MS = 200;
/** Graph search marks at most this many matching commits. */
const GRAPH_SEARCH_LIMIT = 5000;
/** Search everything shows this many per group until "N more" is clicked. */
const PER_GROUP = 5;
const MAX_RECENT = 20;
/** Search everything asks for commits this long after the last key. */
const COMMIT_DELAY_MS = 150;

const SECTIONS: Record<SettingsSection, MessageKey> = {
  general: "settings.sections.general",
  appearance: "settings.sections.appearance",
  accessibility: "settings.sections.accessibility",
  branches: "settings.sections.branches",
  ide: "settings.sections.ide",
  accounts: "settings.sections.accounts",
  updates: "settings.sections.updates",
  shortcuts: "settings.sections.shortcuts",
  help: "settings.sections.help",
  about: "settings.sections.about",
};

const dimOf = (path: string) => path.lastIndexOf("/") + 1;

export const useHistoryVM = defineStore("historyVM", () => {
  const history = useHistoryStore();
  const repo = useRepoStore();
  const repos = useReposStore();
  const notices = useNoticesStore();
  const ui = useUiStore();

  // ── The graph: pages of rows, loaded as needed, and folded merges ──

  const settings = useSettingsStore();
  const graph = computed(() => repo.graph);
  const loadingOlder = computed(() => repo.loadingOlder);
  const folded = computed(() => repo.folded);

  /** What the graph's rows were laid out from; sent back so a reload that moved nothing sends no rows. */
  let graphKey: string | null = null;
  const olderToken = newest();

  /** Asks for the rows held (at least a page), or `want` rows, or rows down to one of `until`;
   * `since` says which saved answer will do. */
  function loadGraphPage(path: string, opts: { want?: number; until?: string[]; since?: Since } = {}) {
    const held = repo.graph && graphKey ? { key: graphKey, rows: repo.graph.rows.length } : null;
    return historyApi.loadGraph(
      path,
      { want: opts.want ?? Math.max(held?.rows ?? 0, GRAPH_PAGE), have: held, until: opts.until },
      { folded: [...repo.folded], stashes: settings.values.graphStashes, ...scope.request() },
      opts.since,
    );
  }

  /**
   * Keeps the rows before the page's start and adds its rows. Nothing changes when the page
   * brings nothing new (rows under the same key are the same rows), or when it carries on from
   * rows no longer held (a reload replaced them while it loaded).
   */
  function applyGraphPage(p: GraphPage) {
    const old = repo.graph;
    if (p.from > 0 && (!old || p.key !== graphKey || p.from > old.rows.length)) return;
    if (old && p.key === graphKey && p.from + p.rows.length <= old.rows.length) return;
    const rows = p.from > 0 && old ? old.rows.slice(0, p.from).concat(p.rows) : p.rows;
    graphKey = p.key;
    repo.graph = { rows, maxCols: p.maxCols, truncated: p.truncated };
  }

  /** The page load under way, which `loadUntil` waits for before asking for its commit. */
  let olderRun: Promise<boolean> | null = null;

  /**
   * Loads the next page of older commits (scrolling near the end, the "older history" row), or
   * pages down to one of `until` (a search match, a branch tip below the loaded rows). True when
   * the page arrived.
   */
  function loadMoreHistory(until?: string[]): Promise<boolean> {
    if (repo.loadingOlder && olderRun) return olderRun.then(() => false);
    olderRun = loadOlderPage(until);
    return olderRun;
  }

  async function loadOlderPage(until?: string[]): Promise<boolean> {
    const current = repos.current;
    if (!current || !repo.graph?.truncated) return false;
    // Its own token: a reload under way goes on, and applyGraphPage drops this page if the
    // reload replaced the rows it carries on from.
    const token = olderToken.begin();
    repo.loadingOlder = true;
    try {
      const { value: p } = await loadGraphPage(current.path, { want: repo.graph.rows.length + GRAPH_PAGE, until });
      if (!token() || repos.current?.path !== current.path) return false;
      applyGraphPage(p);
      return true;
    } catch (e) {
      if (token()) notices.fail(e);
      return false;
    } finally {
      if (token()) repo.loadingOlder = false;
    }
  }

  /** Makes sure the commit is a row of the graph, loading older pages down to it; false when it is not in the history shown. */
  async function loadUntil(hash: string): Promise<boolean> {
    const has = () => !!repo.graph?.rows.some((r) => r.hash === hash);
    if (has()) return true;
    // A page loading for scrolling comes first; then ask for this commit.
    while (repo.loadingOlder && olderRun) await olderRun;
    if (has()) return true;
    await loadMoreHistory([hash]);
    return has();
  }

  /** Lays the graph out again: after folding, or showing or hiding branches or stash rows. */
  const reloadGraph = () => useSyncVM().reload("graph");

  const scope = graphScope(reloadGraph, historyApi.graphMarks);

  const changes = changeIds(historyApi);

  /** Folds or unfolds merges (the chevron on a merge row, ← and →, the graph menu). */
  function setFolded(hashes: Iterable<string>, fold: boolean) {
    const path = repos.current?.path;
    if (!path) return;
    const next = new Set(repo.folded);
    for (const h of hashes) {
      if (fold) next.add(h);
      else next.delete(h);
    }
    repo.foldedByRepo = { ...repo.foldedByRepo, [path]: [...next] };
    void reloadGraph();
  }

  /** Fold every merge in the loaded history, or unfold all. */
  function foldAll(fold: boolean) {
    if (fold) setFolded((repo.graph?.rows ?? []).filter((r) => r.parents.length > 1 && !r.stash).map((r) => r.hash), true);
    else setFolded(repo.folded, false);
  }

  watch(
    () => settings.values.graphStashes,
    () => void reloadGraph(),
  );

  /** Forgets the previous repository's graph (another one opens). */
  function resetGraph() {
    graphKey = null;
    olderToken.drop();
    repo.loadingOlder = false;
    repo.graph = null;
  }

  // ── Selection and details ──

  const selected = computed(() => history.selected);
  const detail = computed(() => history.detail);
  const loading = computed(() => history.loading);
  const reveal = computed(() => history.reveal);
  const scrollTop = computed(() => history.scrollTop);

  const token = newest();
  async function select(hash: string | null, opts: { reload?: boolean; download?: boolean } = {}) {
    history.selected = hash;
    const current = repos.current;
    if (!hash || !current || hash === WORK_TREE || hash.startsWith(WORKTREE_PREFIX)) {
      token.drop();
      history.detail = null;
      history.loading = false;
      return;
    }
    if (history.detail?.hash === hash && !opts.reload) return;
    const mine = token.begin();
    history.loading = true;
    try {
      const d = await historyApi.commitDetail(current.path, hash, opts.download);
      if (mine()) history.detail = d;
    } catch (e) {
      if (mine()) {
        // A download that failed leaves what was shown.
        if (!opts.download) history.detail = null;
        notices.fail(e);
      }
    } finally {
      if (mine()) history.loading = false;
    }
  }

  /** Downloads what a partial clone is missing of the commit shown, in one go. */
  function downloadCommit() {
    if (history.detail) void select(history.detail.hash, { reload: true, download: true });
  }

  function selectAndReveal(hash: string) {
    void select(hash);
    history.reveal = { hash };
  }

  /** A branch clicked in the sidebar: History, with its tip selected (loading older pages down to it). */
  async function showBranch(b: Branch) {
    ui.jump("history");
    if (await loadUntil(b.hash)) selectAndReveal(b.hash);
    else if (scope.isHidden(b) || scope.only)
      notices.say(t(scope.only ? "history.scope.notNear" : "history.scope.isHidden", { branch: b.name }), {
        action: {
          label: t(scope.only ? "history.scope.all" : "history.scope.show"),
          run: () => {
            notices.say(null);
            void (scope.only ? scope.setOnly(false) : scope.showBranch(b)).then(() => showBranch(b));
          },
        },
      });
    else notices.fail(t("history.olderThanLoaded", { branch: b.name }));
  }

  /** A stash clicked in the sidebar: History, with its row selected when the graph shows it. */
  function showStash(hash: string) {
    ui.jump("history");
    if (repo.graph?.rows.some((r) => r.hash === hash)) selectAndReveal(hash);
    else void select(hash);
  }

  /** Selects the checked-out commit, reloading its details (after committing). */
  function selectHead() {
    const head = repo.branchInfo?.headHash;
    if (head) void select(head, { reload: true });
  }

  /** Scrolls the graph back to the top (another repository opened). */
  function scrollToTop() {
    history.scrollTop++;
  }

  /** The details of a commit of the open repository: the selected one's as loaded, else asked. */
  function commitDetail(hash: string): Promise<CommitDetail> {
    if (history.detail?.hash === hash) return Promise.resolve(history.detail);
    return historyApi.commitDetail(repos.current?.path ?? "", hash);
  }

  /** The diff of one file of a commit; with `download`, also both versions' contents. */
  const commitFileDiff = (path: string, hash: string, file: string, oldPath: string | null, download = false, lines?: number) =>
    historyApi.commitFileDiff(path, hash, file, oldPath, download, lines);

  function reset() {
    token.drop();
    history.selected = null;
    history.detail = null;
    history.loading = false;
    closePreview();
  }

  // After every reload, keep the selection while its commit is still there; else the checked-out
  // commit, else the newest.
  watch(
    () => repo.graph,
    (g) => {
      if (!g) return;
      if (history.selected && g.rows.some((r) => r.hash === history.selected)) return;
      const head = repo.branchInfo?.headHash;
      void select(head && g.rows.some((r) => r.hash === head) ? head : g.rows[0]?.hash ?? null);
    },
  );

  // ── Hover: a branch bubble or sidebar branch under the mouse highlights its commits ──

  const hovered = computed(() => history.hovered);
  const highlighted = computed(() => history.highlighted);

  function hover(name: string | null) {
    history.hovered = name;
  }

  // ── Preview: a file of the selected commit, or an uncommitted file, shown below the graph ──

  const preview = computed(() => history.preview);
  const workTreePreview = computed(() => history.workTreePreview);
  const workTreeFile = computed(() => history.workTreeFile);
  const previewOpen = computed(() => history.previewOpen);

  function previewFile(f: FileChange) {
    if (!history.detail) return;
    history.preview = { hash: history.detail.hash, path: f.path, oldPath: f.oldPath, status: f.status };
  }

  function previewWorkTreeFile(f: FileStatus) {
    history.workTreePreview = f.path;
  }

  /** Closes the commit file's preview, or the uncommitted file's (`workTree`). */
  function closeOnePreview(workTree: boolean) {
    if (workTree) history.workTreePreview = null;
    else history.preview = null;
  }

  function closePreview() {
    history.preview = null;
    history.workTreePreview = null;
  }

  // Another commit keeps the preview on the same file if it has it, else its first file.
  watch(
    () => history.detail,
    (d) => {
      if (!history.preview) return;
      if (!d || !d.files.length) {
        history.preview = null;
        return;
      }
      previewFile(d.files.find((f) => f.path === history.preview!.path) ?? d.files[0]);
    },
  );
  watch(
    () => history.selected,
    (hash) => hash !== WORK_TREE && (history.workTreePreview = null),
  );

  // ── Graph search (Ctrl+F in History) ──

  const gsStore = useGraphSearchStore();
  const gs = storeToRefs(gsStore);
  const gsToken = newest();
  let gsTimer: ReturnType<typeof setTimeout> | undefined;
  /** After older history loaded: go on to the first match in it. */
  let stepAfterReload = false;

  /** Asks git for the matches. A new query goes to its first match; a reload (`keepPlace`) stays
   * on the current one. */
  function ask(keepPlace = false) {
    clearTimeout(gsTimer);
    const mine = gsToken.begin();
    const q = gs.query.value.trim();
    const path = repos.current?.path;
    if (!gs.open.value || !q || !path) {
      gs.found.value = null;
      gs.loading.value = false;
      gs.current.value = -1;
      return;
    }
    gs.loading.value = true;
    gsTimer = setTimeout(async () => {
      try {
        const r = await historyApi.graphSearch(path, q, gs.diffs.value, GRAPH_SEARCH_LIMIT, { hidden: repo.hidden, only: scope.only });
        if (!mine()) return;
        const was = gs.currentHash.value;
        gs.found.value = new Set(r.hashes);
        gs.truncated.value = r.truncated;
        gs.current.value = keepPlace && was ? gs.matches.value.indexOf(was) : -1;
        if (gs.current.value < 0 || stepAfterReload) step(1);
        stepAfterReload = false;
      } catch {
        if (mine()) gs.found.value = new Set();
      } finally {
        if (mine()) gs.loading.value = false;
      }
    }, GRAPH_SEARCH_DELAY_MS);
  }

  watch([gs.query, gs.diffs], () => ask());
  // Another repository closes the search; a reload asks again, as the loaded commits changed.
  watch(() => repos.current?.path, closeGraphSearch);
  watch(
    () => repo.graph,
    () => gs.open.value && gs.query.value.trim() && ask(true),
  );

  function isMatch(hash: string): boolean {
    return !!gs.found.value?.has(hash);
  }

  /** The next (1) or previous (-1) match, wrapping around; selects and shows it. */
  function step(delta: number) {
    const list = gs.matches.value;
    if (!list.length) return;
    gs.current.value = gs.current.value < 0 && delta < 0 ? list.length - 1 : (gs.current.value + delta + list.length) % list.length;
    selectAndReveal(list[gs.current.value]);
  }

  /** Loads older history down to the newest match below the loaded rows. */
  function loadOlder() {
    stepAfterReload = true;
    const loaded = new Set((repo.graph?.rows ?? []).map((r) => r.hash));
    void loadMoreHistory([...(gs.found.value ?? [])].filter((h) => !loaded.has(h)));
  }

  function showGraphSearch() {
    ui.jump("history");
    if (gs.open.value) gs.focus.value++;
    gs.open.value = true;
  }

  function closeGraphSearch() {
    gs.open.value = false;
    gs.query.value = "";
    clearTimeout(gsTimer);
    gsToken.drop();
    gs.found.value = null;
    gs.loading.value = false;
    gs.current.value = -1;
  }

  const graphSearch = reactive({
    open: gs.open,
    query: gs.query,
    diffs: gs.diffs,
    focus: gs.focus,
    loading: gs.loading,
    truncated: gs.truncated,
    matches: gs.matches,
    older: gs.older,
    active: gs.active,
    current: gs.current,
    currentHash: gs.currentHash,
    isMatch,
    step,
    setQuery: (q: string) => (gs.query.value = q),
    show: showGraphSearch,
    close: closeGraphSearch,
    loadOlder,
  });

  // ── Search everything (Ctrl+P) ──

  const sStore = useSearchStore();
  const s = storeToRefs(sStore);
  const commitToken = newest();
  let commitTimer: ReturnType<typeof setTimeout> | undefined;

  async function loadFiles() {
    const path = repos.current?.path;
    s.files.value = [];
    if (!path) return;
    try {
      const list = await historyApi.listFiles(path);
      if (s.open.value && repos.current?.path === path) s.files.value = list;
    } catch {
      // A repository without commits has no files to list; the group stays empty.
    }
  }

  // Commits: 150 ms after the last key; an answer to an older query is dropped.
  watch(s.query, (q) => {
    clearTimeout(commitTimer);
    const mine = commitToken.begin();
    const text = q.trim();
    const path = repos.current?.path;
    if (!text || !path) {
      s.commits.value = [];
      s.commitsLoading.value = false;
      return;
    }
    s.commitsLoading.value = true;
    commitTimer = setTimeout(async () => {
      try {
        const hits = await historyApi.searchCommits(path, text, 50);
        if (mine()) s.commits.value = hits;
      } catch {
        if (mine()) s.commits.value = [];
      } finally {
        if (mine()) s.commitsLoading.value = false;
      }
    }, COMMIT_DELAY_MS);
  });

  /** The app's actions, then the checked-out branch's menu and the graph's, each variant its own entry
   * ("Pull: Rebase"). An action that is in two of them is listed once. */
  function actions(): Result[] {
    const own = appActions().map((a): Result => ({
      key: `action:${a.id}`,
      kind: "action",
      label: a.label,
      icon: a.icon,
      words: a.words,
      topic: t(`search.topics.${topicOf(a)}`),
      // Why it cannot run now says more than its shortcut.
      detail: a.disabled || a.shortcut,
      disabled: a.disabled,
      run: (at) => a.run(at),
    }));
    // The branch's menu calls two of them by a shorter name.
    const seen = new Set([...own.map((a) => a.label), t("menus.branch.reshape"), t("menus.branch.absorb")]);
    const add = (prefix: string, items: FlatAction[], topic: string, detail?: string) => {
      for (const a of items) {
        if (seen.has(a.label)) continue;
        seen.add(a.label);
        own.push({ key: `${prefix}:${a.label}`, kind: "action", label: a.label, icon: a.icon, topic, detail, run: () => a.run() });
      }
    };
    const head = repo.headBranch;
    if (head) add("branchAction", flatten(branchItems(head)), t("search.topics.branch", { branch: head.branch }), head.branch);
    add("graphAction", flatten(graphItems()), t("search.topics.view"));
    return own;
  }

  /** While nothing is typed: every action under its heading, so that all there is can be seen. */
  function byTopic(actions: Result[]): Map<string, Result[]> {
    const titles = ACTION_TOPICS.map((topic) => t(`search.topics.${topic}`));
    if (repo.headBranch) titles.splice(ACTION_TOPICS.indexOf("repository"), 0, t("search.topics.branch", { branch: repo.headBranch.branch }));
    return new Map(titles.map((title) => [title, actions.filter((a) => a.topic === title).map((a) => (a.detail === repo.headBranch?.branch ? { ...a, detail: undefined } : a))]));
  }

  // What can be found.
  const candidates = computed<Record<Exclude<ResultKind, "recent" | "commit">, Result[]>>(() => {
    const info = repo.branchInfo;
    const branches = [...(info?.branches ?? [])].filter((b) => b.branch !== "HEAD").sort(useBranchesStore().compare);
    return {
      action: actions(),
      branch: branches.map((b) => ({
        key: `branch:${b.fullRef}`,
        kind: "branch",
        label: b.name,
        dim: dimOf(b.name),
        detail: b.isHead ? t("search.checkedOut") : b.upstream ?? undefined,
        run: () => {
          if (!b.isHead) useBranchesVM().switchTo(b.branch);
        },
      })),
      tag: (info?.tags ?? []).map((tag) => ({
        key: `tag:${tag.name}`,
        kind: "tag",
        label: tag.name,
        detail: relativeTime(tag.date),
        run: () => void useRewriteVM().checkoutRevision(tag.hash, tag.name, tag.name),
      })),
      stash: repo.stashes.map((st) => ({
        key: `stash:${st.hash}`,
        kind: "stash",
        label: st.message,
        detail: st.branch ?? st.name,
        run: ({ x, y }) => openStashMenu(st, x, y),
      })),
      file: s.files.value.map((path) => ({
        key: `file:${path}`,
        kind: "file",
        label: path,
        dim: dimOf(path),
        run: () => void useAppVM().openRepoInIde(path),
      })),
      repo: repos.list.map((r) => ({
        key: `repo:${r.path}`,
        kind: "repo",
        label: r.name,
        detail: r.path,
        disabled: r.path === repos.current?.path ? t("search.openAlready") : false,
        run: () => void useRepositoriesVM().open(r),
      })),
      setting: (Object.keys(SECTIONS) as SettingsSection[]).map((sec) => ({
        key: `setting:${sec}`,
        kind: "setting",
        label: t("search.settingsSection", { section: t(SECTIONS[sec]) }),
        run: () => ui.openSettings(sec),
      })),
    };
  });

  const commitResults = computed<Result[]>(() =>
    s.commits.value.map((c) => ({
      key: `commit:${c.hash}`,
      kind: "commit",
      label: c.subject,
      detail: `${shortSha(c.hash)} · ${c.author} · ${relativeTime(c.date)}`,
      run: () => showCommit(c.hash),
    })),
  );

  /** A commit picked: History, with it selected, loading older pages down to it (its details
   * show even when the graph does not have it). */
  async function showCommit(hash: string) {
    ui.jump("history");
    const shown = await loadUntil(hash);
    selectAndReveal(hash);
    if (!shown) notices.say(t("search.olderThanLoaded"));
  }

  /** Earlier picks rank first: up to 0.3 for the newest. */
  const recentRank = computed(() => new Map(s.recentPicks.value.map((p, i) => [p.key, 0.3 * (1 - i / MAX_RECENT)])));

  const groups = computed<ResultGroup[]>(() => {
    const q = s.query.value.trim();
    const out: ResultGroup[] = [];
    const add = (kind: ResultKind, results: { result: Result; positions: readonly number[] }[]) => {
      if (!results.length) return;
      const shown = s.expanded.value.has(kind) ? results : results.slice(0, PER_GROUP);
      out.push({ kind, results: shown, more: results.length - shown.length });
    };
    const c = candidates.value;

    if (!q) {
      // Nothing typed: what was picked lately, then every action.
      const all = new Map(Object.values(c).flat().map((r) => [r.key, r]));
      // A pick that no longer exists (a deleted branch) is left out; a commit is rebuilt.
      const recent = s.recentPicks.value
        .map((p): Result | undefined =>
          all.get(p.key) ??
          (p.key.startsWith("commit:")
            ? { key: p.key, kind: "commit", label: p.label, detail: p.detail, run: () => showCommit(p.key.slice(7)) }
            : undefined),
        )
        .filter((r): r is Result => !!r);
      add("recent", recent.map((result) => ({ result, positions: [] })));
      for (const [title, list] of byTopic(c.action))
        if (list.length) out.push({ kind: "action", title, results: list.map((result) => ({ result, positions: [] })), more: 0 });
      add("setting", c.setting.map((result) => ({ result, positions: [] })));
      return out;
    }

    const boost = (r: Result) => recentRank.value.get(r.key) ?? 0;
    const find = (list: Result[]) =>
      fuzzyFind(q, list, { text: (r) => r.label, boost }).map((m) => ({ result: m.item, positions: m.positions }));
    // By name first, then by the other words an action goes by.
    const named = find(c.action);
    const shown = new Set(named.map((r) => r.result.key));
    const meant = wordFind(q, c.action, (r) => r.words).filter((r) => !shown.has(r.key));
    add("action", [...named, ...meant.map((result) => ({ result, positions: [] }))]);
    add("branch", find(c.branch));
    add("tag", find(c.tag));
    add("stash", find(c.stash));
    add("commit", commitResults.value.map((result) => ({ result, positions: [] })));
    add("file", find(c.file));
    add("repo", find(c.repo));
    add("setting", find(c.setting));
    return out;
  });

  const selectable = computed(() => groups.value.flatMap((g) => g.results.map((r) => `${g.kind}|${r.result.key}`)));
  /** The highlighted result, as `<group>|<key>` since a recent pick also shows in its own group. */
  const activeResult = computed(() =>
    s.activeKey.value && selectable.value.includes(s.activeKey.value) ? s.activeKey.value : selectable.value[0] ?? null,
  );

  function move(delta: number) {
    const list = selectable.value;
    if (!list.length) return;
    const i = activeResult.value ? list.indexOf(activeResult.value) : -1;
    s.activeKey.value = list[(i + delta + list.length) % list.length];
  }

  function setSearchQuery(q: string) {
    s.query.value = q;
    s.activeKey.value = null;
    s.expanded.value = new Set();
  }

  function showSearch() {
    setSearchQuery("");
    s.open.value = true;
    void loadFiles();
  }

  function closeSearch() {
    s.open.value = false;
    clearTimeout(commitTimer);
    commitToken.drop();
  }

  function pick(r: Result, at: { x: number; y: number }) {
    if (r.disabled) return;
    const record: RecentPick = { key: r.key, label: r.label, detail: r.detail };
    s.recentPicks.value = [record, ...s.recentPicks.value.filter((p) => p.key !== r.key)].slice(0, MAX_RECENT);
    closeSearch();
    r.run(at);
  }

  /** The result behind an `active` key. */
  function resultOf(key: string): Result | null {
    const [kind, ...rest] = key.split("|");
    const id = rest.join("|");
    return groups.value.filter((g) => g.kind === kind).flatMap((g) => g.results).find((r) => r.result.key === id)?.result ?? null;
  }

  const search = reactive({
    open: s.open,
    query: s.query,
    groups,
    active: activeResult,
    commitsLoading: s.commitsLoading,
    move,
    setActive: (key: string) => (s.activeKey.value = key),
    setQuery: setSearchQuery,
    expand: (kind: ResultKind) => (s.expanded.value = new Set([...s.expanded.value, kind])),
    show: showSearch,
    close: closeSearch,
    toggle: () => (s.open.value ? closeSearch() : showSearch()),
    pick,
    resultOf,
  });

  // ── The graph's columns ──

  const columnsStore = useGraphColumnsStore();

  const columns = reactive({
    widths: computed(() => columnsStore.widths),
    resize(col: GraphColumn, width: number) {
      columnsStore.widths = { ...columnsStore.widths, [col]: Math.round(Math.min(COLUMN_MAX, Math.max(COLUMN_MIN, width))) };
    },
    /** The kept widths, with a default for any column a kept value lacks. */
    current: () => Object.fromEntries(COLUMNS.map((c) => [c, columnsStore.widths[c] ?? COLUMN_DEFAULTS[c]])) as Record<GraphColumn, number>,
  });

  return {
    graph,
    loadingOlder,
    folded,
    loadGraphPage,
    applyGraphPage,
    loadMoreHistory,
    loadUntil,
    reloadGraph,
    setFolded,
    foldAll,
    resetGraph,
    selected,
    detail,
    loading,
    reveal,
    scrollTop,
    hovered,
    highlighted,
    preview,
    workTreePreview,
    workTreeFile,
    previewOpen,
    hover,
    select,
    selectAndReveal,
    showBranch,
    showStash,
    selectHead,
    scrollToTop,
    commitDetail,
    commitFileDiff,
    downloadCommit,
    reset,
    previewFile,
    previewWorkTreeFile,
    closeOnePreview,
    closePreview,
    graphSearch,
    search,
    columns,
    changes,
    scope,
  };
});
