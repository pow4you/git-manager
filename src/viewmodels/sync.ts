// View-model: sync: reloading what git says about the open repository, fetch, pull, update from,
// stashes, and keeping the repository current without a click (the file watcher and the remote
// checks). Writes the status and stash part of the repo store, asks the backend
// (`@/gateway/sync`), and reloads every other part through the view-model that owns it. Views read
// this, never the stores.
//
// How one group asks another to reload (decided 2026-12-20): it calls `useSyncVM().refresh()`.
//
// Actions that change the repository run through the operations store's `run` (its notice and
// the reload after it), which moves with rewrite.
import { defineStore } from "pinia";
import { computed, watch } from "vue";
import type { RepoChange, Stash } from "@/gateway/sync";
import { syncApi, syncEvents } from "@/gateway/sync";
import { t } from "@/i18n";
import { newest } from "@/newest";
import { useDialogsStore } from "@/stores/dialogs";
import { useNoticesStore } from "@/stores/notices";
import { useOperationsStore } from "@/stores/operations";
import { useRepoStore } from "@/stores/repo";
import { useReposStore } from "@/stores/repos";
import { useSettingsStore } from "@/stores/settings";
import { useBranchesVM } from "./branches";
import { useChangesVM } from "./changes";
import { useForgeVM } from "./forge";
import { useHistoryVM } from "./history";
import { useRewriteVM } from "./rewrite";

/** How often the quick check for remote changes runs while the window has focus. */
const CHECK_EVERY = 60_000;
/** Focusing the window again sooner than this does not ask the remote again. */
const FOCUS_CHECK_GAP = 15_000;

export const useSyncVM = defineStore("syncVM", () => {
  const repo = useRepoStore();
  const repos = useReposStore();
  const notices = useNoticesStore();
  const dialogs = useDialogsStore();
  const settings = useSettingsStore();
  /** Until rewrite has its view-model: runs an action, says its outcome and reloads. */
  const run = (action: (repo: string) => Promise<unknown>, stashAs?: string) => useOperationsStore().run(action, stashAs);

  const files = computed(() => repo.files);
  const stashes = computed(() => repo.stashes);
  const version = computed(() => repo.version);
  const loading = computed(() => repo.loading);
  const fetching = computed(() => repo.fetching);
  const trackedChanges = computed(() => repo.trackedChanges);

  // ── Reloading ──

  const loadToken = newest();

  /** Starts a reload: a later one takes over from it. Pass the token to `endLoad` when done. */
  function beginLoad() {
    const token = loadToken.begin();
    repo.loading = true;
    return token;
  }

  function endLoad(token: () => boolean) {
    if (token()) repo.loading = false;
  }

  /**
   * Reloads everything; false when it failed or a newer reload took over. A successful reload
   * clears the error bar, unless `keepError` (the error is from the action that just ran).
   */
  async function refresh(opts: { keepError?: boolean } = {}): Promise<boolean> {
    const current = repos.current;
    if (!current) return false;
    const branches = useBranchesVM();
    const history = useHistoryVM();
    const rewrite = useRewriteVM();
    const token = beginLoad();
    try {
      const [info, g, st, state, stashList] = await Promise.all([
        branches.loadBranchInfo(current.path),
        history.loadGraphPage(current.path),
        useChangesVM().loadStatus(current.path),
        rewrite.loadOperationState(current.path),
        syncApi.stashList(current.path).catch(() => [] as Stash[]),
      ]);
      if (!token()) return false;
      repo.stashes = stashList;
      rewrite.applyOperation(state);
      branches.applyBranchInfo(info);
      history.applyGraphPage(g);
      repo.files = st;
      repo.version++;
      if (!opts.keepError) notices.clearError();
      return true;
    } catch (e) {
      if (token()) notices.fail(e);
      return false;
    } finally {
      endLoad(token);
    }
  }

  const statusToken = newest();
  /**
   * Reloads only the uncommitted changes and the operation state: a file or the index changed
   * outside the app. A full reload under way already covers it.
   */
  async function refreshStatus() {
    const current = repos.current;
    if (!current || repo.loading) return;
    const mine = statusToken.begin();
    const full = loadToken.still();
    const rewrite = useRewriteVM();
    try {
      const [st, state] = await Promise.all([useChangesVM().loadStatus(current.path), rewrite.loadOperationState(current.path)]);
      if (!mine() || !full() || repos.current?.path !== current.path) return;
      repo.files = st;
      rewrite.applyOperation(state);
      repo.version++;
    } catch {
      // The next change or reload tries again.
    }
  }

  /** Forgets the previous repository's data (another one opens). */
  function reset() {
    useHistoryVM().resetGraph();
    loadToken.drop();
    repo.loading = false;
    useBranchesVM().applyBranchInfo(null);
    repo.files = [];
    repo.stashes = [];
    useRewriteVM().applyOperation(null);
  }

  // ── Fetching ──

  /**
   * A fetch nobody asked for (focus, timer): every remote with `full`, else only those that moved.
   * Reloads when a remote branch changed; failures stay quiet, since no one is waiting for them.
   */
  async function backgroundFetch(full: boolean): Promise<boolean> {
    const current = repos.current;
    if (!current || repo.fetching) return false;
    try {
      const moved = await syncApi.backgroundFetch(current.path, full);
      if (repos.current?.path !== current.path) return false;
      if (moved) await refresh({ keepError: true });
      return moved;
    } catch (e) {
      console.debug("background fetch failed", e);
      return false;
    }
  }

  /** `git fetch --all --prune`, then reload; false when it failed. */
  async function fetch(): Promise<boolean> {
    const current = repos.current;
    if (!current) return false;
    repo.fetching = true;
    try {
      await syncApi.fetchAll(current.path);
      await refresh();
      return true;
    } catch (e) {
      notices.fail(e);
      return false;
    } finally {
      repo.fetching = false;
    }
  }

  /** Sync: fetch every remote, reload branches, history and changes, then PRs and checks. */
  async function syncNow() {
    if (await fetch()) void useForgeVM().load();
  }

  // ── Pull and update from ──

  /** Fetch, then pull; asks how when both sides have new commits. */
  async function pull() {
    const current = repos.current;
    if (!current) return;
    const ops = useOperationsStore();
    ops.busy = true;
    try {
      const d = await syncApi.pullCheck(current.path);
      if (d.behind === 0) {
        notices.say(
          d.ahead
            ? t("operations.upToDateAhead", { branch: d.branch, other: d.other, ahead: d.ahead })
            : t("operations.upToDate", { branch: d.branch, other: d.other }),
        );
        await refresh();
      } else if (d.ahead === 0) {
        ops.busy = false;
        await run((r) => syncApi.pull(r, "ff"), t("operations.what.pulling"));
      } else {
        await refresh();
        dialogs.open("sync", { mode: "pull", info: d });
      }
    } catch (e) {
      notices.fail(e);
    } finally {
      ops.busy = false;
    }
  }

  /** Pull the checked-out branch in a given way, without asking (the Pull menu item's chips). */
  function pullWith(mode: "ff" | "merge" | "rebase") {
    void run((r) => syncApi.pull(r, mode), t("operations.what.pulling"));
  }

  /** Pull a branch that is not checked out: fast-forward it to its upstream without switching. */
  function pullBranch(branch: string) {
    void run((r) => syncApi.pullBranch(r, branch), t("operations.what.pullingBranch", { branch }));
  }

  /** "Update from main": asks how to bring `base` in. */
  async function updateFrom(base: string) {
    const current = repos.current;
    if (!current) return;
    try {
      const info = await syncApi.updateCheck(current.path, base);
      const bases = [repo.branchInfo?.defaultRemoteBranch, repo.branchInfo?.defaultBranch].filter((b): b is string => !!b);
      dialogs.open("sync", { mode: "update", info, bases });
    } catch (e) {
      notices.fail(e);
    }
  }

  /** The sync dialog: how the checked-out branch relates to another base. */
  const updateCheck = (path: string, base: string) => syncApi.updateCheck(path, base);

  /** The sync dialog's answer. */
  function sync(mode: "pull" | "update", how: "merge" | "rebase", other: string) {
    if (mode === "pull") void run((r) => syncApi.pull(r, how), t("operations.what.pulling"));
    else void run((r) => syncApi.updateFrom(r, other, how), t("operations.what.updating", { other }));
  }

  // ── Stashes ──

  function restoreAction(s: Stash) {
    return {
      label: t("operations.restoreStashed"),
      run: () => void run((r) => syncApi.stashApply(r, s.hash, true)),
    };
  }

  /** Uncommitted changes block `what`: offers to stash them, then `retry`, and to restore them after. */
  async function offerStash(what: string, retry: () => Promise<unknown> | void) {
    const message = t("operations.dirty.stashMessage", { what });
    const ok = await dialogs.confirm({
      title: t("operations.dirty.title"),
      message: t("operations.dirty.message", { what }),
      command: `git stash push -m "${message}"`,
      confirmLabel: t("operations.dirty.confirm"),
      note: t("operations.dirty.note"),
    });
    const current = repos.current;
    if (!ok || !current) return;
    try {
      const s = await syncApi.stashSave(current.path, message, false);
      await retry();
      const done = notices.notice;
      notices.say(
        done ? t("operations.stashedAfter", { done, message: s.message }) : t("operations.stashed", { message: s.message }),
        { action: restoreAction(s) },
      );
    } catch (e) {
      notices.fail(e);
    }
    await refresh({ keepError: !!notices.error });
  }

  /** Runs `open` (usually opening a dialog) once the work tree is clean, offering to stash first. */
  function withCleanTree(what: string, open: () => void) {
    if (!repo.trackedChanges) return open();
    void offerStash(what, open);
  }

  function applyStash(s: Stash, pop: boolean) {
    void run((r) => syncApi.stashApply(r, s.hash, pop));
  }

  async function dropStash(s: Stash) {
    const ok = await dialogs.confirm({
      title: t("operations.dropStash.title"),
      message: s.branch
        ? t("operations.dropStash.messageBranch", { message: s.message, branch: s.branch })
        : t("operations.dropStash.message", { message: s.message }),
      command: `git stash drop ${s.name}`,
      confirmLabel: t("operations.dropStash.confirm"),
      danger: true,
      note: t("operations.dropStash.note"),
    });
    if (!ok) return;
    void run(async (r) => {
      const dropped = await syncApi.stashDrop(r, s.hash);
      const message = t("operations.dropped", { message: dropped.message });
      notices.say(message, {
        action: {
          label: t("operations.restoreDropped"),
          run: () => void run((p) => syncApi.stashRestore(p, dropped.hash, dropped.message, dropped.branch)),
        },
      });
      return message;
    });
  }

  /** The stash dialog: stashes the uncommitted changes (with untracked files when asked). */
  const saveStash = (path: string, message: string, untracked: boolean) => syncApi.stashSave(path, message, untracked);

  /** The stash dialog made a stash. */
  async function stashed(s: Stash) {
    notices.say(t("operations.stashed", { message: s.message }), { action: restoreAction(s) });
    await refresh();
  }

  // ── Keeping current without a click ──
  //
  // - Local changes: a file watcher in the backend reports changes made in the IDE or a terminal;
  //   a ref change reloads everything, a file change only the changes. Focus still reloads, in
  //   case the watcher could not start.
  // - Remote changes: on focus and every minute a quick check asks each remote for its branch tips
  //   and fetches the ones that moved, so a pull request merged on GitHub shows up within seconds.
  //   Every `fetchMinutes` all remotes are fetched. 0 turns both off.
  //
  // Nothing runs while an action, an operation (rebase, merge...) or a dialog is under way;
  // changes reported meanwhile are applied once it ends.

  /** Changes reported while the app was busy, applied when it is not. */
  let pending: { refs: boolean; worktree: boolean } | null = null;
  let lastCheck = 0;
  let lastFull = Date.now();

  const blocked = () => dialogs.isOpen || useOperationsStore().busy || repo.loading || repo.fetching;

  function applyPending() {
    if (!pending || blocked()) return;
    const p = pending;
    pending = null;
    if (p.refs) void refresh({ keepError: true });
    else if (p.worktree) void refreshStatus();
  }

  function onChange(c: RepoChange) {
    if (c.repo !== repos.current?.path) return;
    pending = { refs: (pending?.refs ?? false) || c.refs, worktree: (pending?.worktree ?? false) || c.worktree };
    applyPending();
  }

  /** The quick check, or with `full` a fetch of every remote; then PRs and checks if it moved. */
  async function checkRemote(full: boolean) {
    if (!repos.current || settings.values.fetchMinutes <= 0 || blocked() || repo.opBlocked) return;
    lastCheck = Date.now();
    if (full) lastFull = lastCheck;
    if (await backgroundFetch(full)) void useForgeVM().load();
  }

  function tick() {
    if (!document.hasFocus()) return;
    const minutes = settings.values.fetchMinutes;
    if (minutes > 0 && Date.now() - lastFull >= minutes * 60_000) void checkRemote(true);
    else void checkRemote(false);
  }

  function onFocus() {
    if (!repos.current || dialogs.isOpen || repo.loading) return;
    // Ask the remote first: the reload below counts as busy.
    if (Date.now() - lastCheck > FOCUS_CHECK_GAP) void checkRemote(false);
    if (settings.values.refreshOnFocus) {
      void refresh({ keepError: true });
      if (settings.values.githubOnFocus) useForgeVM().loadIfStale();
    }
  }

  let stopAuto: (() => void) | null = null;

  /** Starts keeping the open repository current (the app's window, once); `stopAutoSync` ends it. */
  function startAutoSync() {
    if (stopAuto) return;
    const stopBlocked = watch(blocked, (b) => !b && applyPending());
    // One watcher, on whichever repository is open.
    const stopWatch = watch(
      () => repos.current?.path,
      (path) => {
        pending = null;
        lastFull = Date.now();
        if (!path) {
          syncApi.unwatchRepo().catch(() => {});
          return;
        }
        syncApi.watchRepo(path).catch((e) => console.debug("no file watcher; reloading on focus only", e));
      },
      { immediate: true },
    );
    window.addEventListener("focus", onFocus);
    const timer = setInterval(tick, CHECK_EVERY);
    let unlisten: (() => void) | null = null;
    let stopped = false;
    syncEvents
      .repoChanged(onChange)
      .then((u) => (stopped ? u() : (unlisten = u)))
      .catch(() => {
        // Not running in Tauri.
      });
    stopAuto = () => {
      stopped = true;
      stopBlocked();
      stopWatch();
      window.removeEventListener("focus", onFocus);
      clearInterval(timer);
      unlisten?.();
      syncApi.unwatchRepo().catch(() => {});
    };
  }

  function stopAutoSync() {
    stopAuto?.();
    stopAuto = null;
  }

  return {
    files,
    stashes,
    version,
    loading,
    fetching,
    trackedChanges,
    beginLoad,
    endLoad,
    refresh,
    refreshStatus,
    reset,
    backgroundFetch,
    fetch,
    syncNow,
    pull,
    pullWith,
    pullBranch,
    updateFrom,
    updateCheck,
    sync,
    offerStash,
    withCleanTree,
    applyStash,
    dropStash,
    saveStash,
    stashed,
    startAutoSync,
    stopAutoSync,
  };
});
