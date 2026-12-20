import { defineStore } from "pinia";
import type { Component } from "vue";
import { computed, ref, watch } from "vue";
import type { CommitHit } from "@/api";
import { api, relativeTime } from "@/api";
import { fuzzyFind } from "@/fuzzy";
import type { MessageKey } from "@/i18n";
import { t } from "@/i18n";
import { appActions } from "@/menus/app";
import { branchItems } from "@/menus/branch";
import { foldItems } from "@/menus/commit";
import { openStashMenu } from "@/menus/stash";
import { flatten } from "@/menus/types";
import { usePersisted } from "@/persisted";
import { useBranchesStore } from "./branches";
import { useHistoryStore } from "./history";
import { useNoticesStore } from "./notices";
import { useOperationsStore } from "./operations";
import { useRepoStore } from "./repo";
import { useReposStore } from "./repos";
import { useRepositoriesVM } from "@/viewmodels/repositories";
import type { SettingsSection } from "./ui";
import { useUiStore } from "./ui";
import { newest } from "@/newest";

export const RESULT_KINDS = ["recent", "action", "branch", "tag", "stash", "commit", "file", "repo", "setting"] as const;
export type ResultKind = (typeof RESULT_KINDS)[number];

/** One thing search everything can find. */
export interface Result {
  /** Stable across searches: `branch:refs/heads/main`. Recent picks are kept by it. */
  key: string;
  kind: Exclude<ResultKind, "recent">;
  label: string;
  /** Muted on the right: a branch's upstream, a commit's author and age. */
  detail?: string;
  /** Muted letters at the start of `label`: the folder of a file or branch. */
  dim?: number;
  disabled?: string | false;
  /** Its own icon, in place of its kind's: an action's. */
  icon?: Component;
  /** At the time of picking: x and y of the result, for a menu it opens. */
  run: (at: { x: number; y: number }) => void;
}

export interface ResultGroup {
  kind: ResultKind;
  results: { result: Result; positions: readonly number[] }[];
  /** How many more matched than are shown. */
  more: number;
}

/** Shown per group until "N more" is clicked. */
const PER_GROUP = 5;
const MAX_RECENT = 20;
/** Commits are asked for this long after the last key. */
const COMMIT_DELAY_MS = 150;

const SECTIONS: Record<SettingsSection, MessageKey> = {
  general: "settings.sections.general",
  branches: "settings.sections.branches",
  ide: "settings.sections.ide",
  accounts: "settings.sections.accounts",
  updates: "settings.sections.updates",
  shortcuts: "settings.sections.shortcuts",
  about: "settings.sections.about",
};

const dimOf = (path: string) => path.lastIndexOf("/") + 1;

interface RecentPick {
  key: string;
  label: string;
  detail?: string;
}

/** Search everything (Ctrl+P): actions, branches, tags, stashes, commits, files, repositories and
 * settings, in groups; what was picked before ranks first. */
export const useSearchStore = defineStore("search", () => {
  const repo = useRepoStore();
  const repos = useReposStore();
  const order = useBranchesStore();
  const ops = useOperationsStore();
  const ui = useUiStore();
  const history = useHistoryStore();
  const notices = useNoticesStore();

  const open = ref(false);
  const query = ref("");
  const activeKey = ref<string | null>(null);
  /** Groups opened past their first five. */
  const expanded = ref(new Set<ResultKind>());
  /** Picked results, newest first. The label and detail are kept for commits, which are only
   * known while searching. */
  const recentPicks = usePersisted<RecentPick[]>("search-recent", []);

  // ----- Asked of git while open -----

  const files = ref<string[]>([]);
  const commits = ref<CommitHit[]>([]);
  const commitsLoading = ref(false);
  const commitToken = newest();
  let commitTimer: ReturnType<typeof setTimeout> | undefined;

  async function loadFiles() {
    const path = repos.current?.path;
    files.value = [];
    if (!path) return;
    try {
      const list = await api.listFiles(path);
      if (open.value && repos.current?.path === path) files.value = list;
    } catch {
      // A repository without commits has no files to list; the group stays empty.
    }
  }

  // Commits: 150 ms after the last key; an answer to an older query is dropped.
  watch(query, (q) => {
    clearTimeout(commitTimer);
    const mine = commitToken.begin();
    const text = q.trim();
    const path = repos.current?.path;
    if (!text || !path) {
      commits.value = [];
      commitsLoading.value = false;
      return;
    }
    commitsLoading.value = true;
    commitTimer = setTimeout(async () => {
      try {
        const hits = await api.searchCommits(path, text, 50);
        if (mine()) commits.value = hits;
      } catch {
        if (mine()) commits.value = [];
      } finally {
        if (mine()) commitsLoading.value = false;
      }
    }, COMMIT_DELAY_MS);
  });

  // ----- What can be found -----

  const candidates = computed<Record<Exclude<ResultKind, "recent" | "commit">, Result[]>>(() => {
    const info = repo.branchInfo;
    const branches = [...(info?.branches ?? [])].filter((b) => b.branch !== "HEAD").sort(order.compare);
    return {
      action: appActions().map((a) => ({
        key: `action:${a.id}`,
        kind: "action",
        label: a.label,
        icon: a.icon,
        detail: a.shortcut,
        disabled: a.disabled,
        run: () => a.run(),
      })),
      // The checked-out branch's menu and the graph's, each variant its own entry ("Pull: Rebase").
      ...(repo.headBranch ? flatten(branchItems(repo.headBranch)) : []).map((a) => ({
        key: `branchAction:${a.label}`,
        kind: "action" as const,
        label: a.label,
        icon: a.icon,
        detail: repo.headBranch?.branch,
        run: () => a.run(),
      })),
      ...flatten(foldItems()).map((a) => ({
        key: `graphAction:${a.label}`,
        kind: "action" as const,
        label: a.label,
        icon: a.icon,
        run: () => a.run(),
      })),
      branch: branches.map((b) => ({
        key: `branch:${b.fullRef}`,
        kind: "branch",
        label: b.name,
        dim: dimOf(b.name),
        detail: b.isHead ? t("search.checkedOut") : b.upstream ?? undefined,
        run: () => {
          if (!b.isHead) ops.switchTo(b.branch);
        },
      })),
      tag: (info?.tags ?? []).map((tag) => ({
        key: `tag:${tag.name}`,
        kind: "tag",
        label: tag.name,
        detail: relativeTime(tag.date),
        run: () => void ops.checkoutRevision(tag.hash, tag.name, tag.name),
      })),
      stash: repo.stashes.map((s) => ({
        key: `stash:${s.hash}`,
        kind: "stash",
        label: s.message,
        detail: s.branch ?? s.name,
        run: ({ x, y }) => openStashMenu(s, x, y),
      })),
      file: files.value.map((path) => ({
        key: `file:${path}`,
        kind: "file",
        label: path,
        dim: dimOf(path),
        run: () => void ops.openInIde(path),
      })),
      repo: repos.list.map((r) => ({
        key: `repo:${r.path}`,
        kind: "repo",
        label: r.name,
        detail: r.path,
        disabled: r.path === repos.current?.path ? t("search.openAlready") : false,
        run: () => void useRepositoriesVM().open(r),
      })),
      setting: (Object.keys(SECTIONS) as SettingsSection[]).map((s) => ({
        key: `setting:${s}`,
        kind: "setting",
        label: t("search.settingsSection", { section: t(SECTIONS[s]) }),
        run: () => ui.openSettings(s),
      })),
    };
  });

  const commitResults = computed<Result[]>(() =>
    commits.value.map((c) => ({
      key: `commit:${c.hash}`,
      kind: "commit",
      label: c.subject,
      detail: `${c.hash.slice(0, 7)} · ${c.author} · ${relativeTime(c.date)}`,
      run: () => showCommit(c.hash),
    })),
  );

  /** A commit picked: History, with it selected, loading older pages down to it (its details
   * show even when the graph does not have it). */
  async function showCommit(hash: string) {
    ui.show("history");
    const shown = await repo.loadUntil(hash);
    history.selectAndReveal(hash);
    if (!shown) notices.say(t("search.olderThanLoaded"));
  }

  /** Earlier picks rank first: up to 0.3 for the newest. */
  const recentRank = computed(() => new Map(recentPicks.value.map((p, i) => [p.key, 0.3 * (1 - i / MAX_RECENT)])));

  const groups = computed<ResultGroup[]>(() => {
    const q = query.value.trim();
    const out: ResultGroup[] = [];
    const add = (kind: ResultKind, results: { result: Result; positions: readonly number[] }[]) => {
      if (!results.length) return;
      const shown = expanded.value.has(kind) ? results : results.slice(0, PER_GROUP);
      out.push({ kind, results: shown, more: results.length - shown.length });
    };
    const c = candidates.value;

    if (!q) {
      // Nothing typed: what was picked lately, then every action.
      const all = new Map([...Object.values(c).flat()].map((r) => [r.key, r]));
      // A pick that no longer exists (a deleted branch) is left out; a commit is rebuilt.
      const recent = recentPicks.value
        .map((p): Result | undefined =>
          all.get(p.key) ??
          (p.key.startsWith("commit:")
            ? { key: p.key, kind: "commit", label: p.label, detail: p.detail, run: () => showCommit(p.key.slice(7)) }
            : undefined),
        )
        .filter((r): r is Result => !!r);
      add("recent", recent.map((result) => ({ result, positions: [] })));
      add("action", c.action.map((result) => ({ result, positions: [] })));
      return out;
    }

    const boost = (r: Result) => recentRank.value.get(r.key) ?? 0;
    const find = (list: Result[]) =>
      fuzzyFind(q, list, { text: (r) => r.label, boost }).map((m) => ({ result: m.item, positions: m.positions }));
    add("action", find(c.action));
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
  const active = computed(() => (activeKey.value && selectable.value.includes(activeKey.value) ? activeKey.value : selectable.value[0] ?? null));

  function move(delta: number) {
    const list = selectable.value;
    if (!list.length) return;
    const i = active.value ? list.indexOf(active.value) : -1;
    activeKey.value = list[(i + delta + list.length) % list.length];
  }

  function setActive(key: string) {
    activeKey.value = key;
  }

  function setQuery(q: string) {
    query.value = q;
    activeKey.value = null;
    expanded.value = new Set();
  }

  function expand(kind: ResultKind) {
    expanded.value = new Set([...expanded.value, kind]);
  }

  function show() {
    setQuery("");
    open.value = true;
    void loadFiles();
  }

  function close() {
    open.value = false;
    clearTimeout(commitTimer);
    commitToken.drop();
  }

  function toggle() {
    if (open.value) close();
    else show();
  }

  function pick(r: Result, at: { x: number; y: number }) {
    if (r.disabled) return;
    const pickRecord: RecentPick = { key: r.key, label: r.label, detail: r.detail };
    recentPicks.value = [pickRecord, ...recentPicks.value.filter((p) => p.key !== r.key)].slice(0, MAX_RECENT);
    close();
    r.run(at);
  }

  /** The result behind an `active` key. */
  function resultOf(key: string): Result | null {
    const [kind, ...rest] = key.split("|");
    const id = rest.join("|");
    return groups.value.find((g) => g.kind === kind)?.results.find((r) => r.result.key === id)?.result ?? null;
  }

  return { open, query, groups, active, commitsLoading, move, setActive, setQuery, expand, show, close, toggle, pick, resultOf };
});
