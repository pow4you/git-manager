// View-model: sync: loading what git says about the open repository, fetch, pull, update from,
// stashes, and keeping the repository current without a click (the file watcher and the remote
// checks). Writes the status and stash part of the repo store, asks the backend
// (`@/gateway/sync`), and reloads every other part through the view-model that owns it. Views read
// this, never the stores.
//
// No action asks for a reload (rework, step 7): the backend looks at the repository again after
// everything the app did and says which parts are different; only those load. What needs the new
// state right after an action waits with `settled`.
//
// Actions that change the repository run through rewrite's `run` (its notice and the wait after it).
import { defineStore } from "pinia";
import { computed, watch } from "vue";
import type { Answer, Looked, StateChange, StateDomain } from "@/gateway/saved";
import type { Stash } from "@/gateway/sync";
import { syncApi, syncEvents } from "@/gateway/sync";
import { t } from "@/i18n";
import { useDialogsStore } from "@/stores/dialogs";
import { useNoticesStore } from "@/stores/notices";
import { useRepoStore } from "@/stores/repo";
import { useReposStore } from "@/stores/repos";
import { useSettingsStore } from "@/stores/settings";
import { useBranchesVM } from "./branches";
import { useChangesVM } from "./changes";
import { useForgeVM } from "./forge";
import { useHistoryVM } from "./history";
import { useRewriteVM } from "./rewrite";
import { part, shownState } from "./shownState";
import { useWorkVM } from "./work";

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
  /** Runs an action, says its outcome and reloads. */
  const run = (action: (repo: string) => Promise<unknown>, stashAs?: string) => useRewriteVM().run(action, stashAs);

  const files = computed(() => repo.files);
  const stashes = computed(() => repo.stashes);
  const version = computed(() => repo.version);
  const filesWatched = computed(() => repo.filesWatched);
  const loading = computed(() => repo.loading);
  const fetching = computed(() => repo.fetching);
  const trackedChanges = computed(() => repo.trackedChanges);

  // ── Reloading ──

  /** How many loads run that the window shows as loading. */
  let loads = 0;

  /** Shows the window as loading until the result is called. */
  function beginLoad() {
    const path = repos.current?.path;
    loads++;
    repo.loading = true;
    return () => {
      // `reset` ended the ones of an earlier repository.
      if (repos.current?.path !== path || !loads) return;
      if (!--loads) repo.loading = false;
    };
  }

  /** The parts of the repository, each read and written through the view-model that owns it. */
  const state = shownState({
    branches: part((path, since) => useBranchesVM().loadBranchInfo(path, since), (v) => useBranchesVM().applyBranchInfo(v)),
    graph: part((path, since) => useHistoryVM().loadGraphPage(path, { since }), (v) => useHistoryVM().applyGraphPage(v)),
    status: part((path, since) => useChangesVM().loadStatus(path, since), (v) => (repo.files = v)),
    operation: part((path, since) => useRewriteVM().loadOperationState(path, since), (v) => useRewriteVM().applyOperation(v)),
    stashes: part(
      (path, since) => syncApi.stashList(path, since).catch((): Answer<Stash[]> => ({ version: 0, stale: false, value: [] })),
      (v) => (repo.stashes = v),
    ),
  });

  /** The latest look whose followers were told; the same one can come as an event and as an answer. */
  let seen = 0;

  /** Shows what a look found. `lists`: the lists that are not saved are read again too. */
  async function follow(path: string, { look, versions }: Looked, lists = true) {
    await state.follow(path, versions, () => {
      if (look <= seen) return;
      seen = look;
      if (versions.status !== undefined) repo.version++;
      if (lists && versions.branches !== undefined) repo.checked++;
    });
  }

  /** Runs a load of the open repository; false when it failed or another repository was opened. */
  async function loadNow(work: (path: string) => Promise<void>, keepError = false): Promise<boolean> {
    const path = repos.current?.path;
    if (!path) return false;
    const here = () => repos.current?.path === path;
    const end = beginLoad();
    try {
      await work(path);
      if (here() && !keepError) notices.clearError();
      return here();
    } catch (e) {
      if (here()) notices.fail(e);
      return false;
    } finally {
      end();
    }
  }

  /**
   * Asks git about everything: a repository opens, the window got the focus, or Sync. Not after an
   * action: the backend looks again by itself (see `settled`). A successful one clears the error
   * bar, unless `keepError`. With `saved` (a repository opens) what the last run of the app saw
   * shows at once, before git is asked.
   */
  function refresh(opts: { keepError?: boolean; saved?: boolean } = {}): Promise<boolean> {
    return loadNow(async (path) => {
      if (opts.saved) {
        const stale = await state.openSaved(path, () => repo.version++);
        // The first time: git was asked, since nothing was saved.
        if (!stale || repos.current?.path !== path) return;
      }
      // Opening read the other lists a moment ago.
      await follow(path, await syncApi.lookAgain(path), !opts.saved);
    }, opts.keepError);
  }

  /**
   * Waits until the window shows what the app did so far. Only for what comes after an action and
   * needs its result (selecting the new commit, say): without it the result shows just as soon.
   * Clears the error bar, unless `keepError` (the error is from the action that just ran).
   */
  function settled(opts: { keepError?: boolean } = {}): Promise<boolean> {
    return loadNow(async (path) => follow(path, await syncApi.settled(path)), opts.keepError);
  }

  /** Loads one part again: the graph with other folds, or the branches when the forge names another default (`ask`). */
  function reload(domain: StateDomain, opts: { ask?: boolean } = {}): Promise<boolean> {
    return loadNow((path) => state.reload(path, domain, opts), true);
  }

  /** The operation on screen was set from an action's answer, so the next look loads it. */
  const outdated = (domain: StateDomain) => state.outdated(domain);

  /** Forgets the previous repository's data (another one opens). */
  function reset() {
    state.reset();
    held = null;
    seen = 0;
    loads = 0;
    repo.loading = false;
    useHistoryVM().resetGraph();
    useBranchesVM().applyBranchInfo(null);
    repo.files = [];
    repo.stashes = [];
    useRewriteVM().applyOperation(null);
  }

  // ── Fetching ──

  /**
   * A fetch nobody asked for (focus, timer): every remote with `full`, else only those that moved.
   * True when a remote branch moved; failures stay quiet, since no one is waiting for them.
   */
  async function backgroundFetch(full: boolean): Promise<boolean> {
    const current = repos.current;
    if (!current || repo.fetching) return false;
    try {
      const moved = await syncApi.backgroundFetch(current.path, full);
      return moved && repos.current?.path === current.path;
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
      return await useWorkVM().during("sync", async (p) => {
        await syncApi.fetchAll(current.path);
        p.part("look");
        await refresh();
        return true;
      });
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

  /**
   * Fetch, then pull; asks how when both sides have new commits. `how`: a rebase shows what it
   * would do first, a merge only asks when it would conflict.
   */
  async function pull(how?: "merge" | "rebase") {
    const current = repos.current;
    if (!current) return;
    const rewrite = useRewriteVM();
    const work = useWorkVM();
    const p = work.begin("pull");
    /** The fetch was the first half: the bar goes on. */
    const go = (mode: "ff" | "merge") =>
      run((r) => work.during(p, () => syncApi.pull(r, mode)), t("operations.what.pulling"));
    rewrite.setBusy(true);
    try {
      const d = await syncApi.pullCheck(current.path);
      if (d.behind === 0) {
        work.end(p);
        notices.say(
          d.ahead
            ? t("operations.upToDateAhead", { branch: d.branch, other: d.other, ahead: d.ahead })
            : t("operations.upToDate", { branch: d.branch, other: d.other }),
        );
        notices.clearError();
      } else if (d.ahead === 0) {
        rewrite.setBusy(false);
        await go("ff");
      } else if (how === "merge" && !d.conflicts.length) {
        rewrite.setBusy(false);
        await go("merge");
      } else {
        await settled();
        work.end(p);
        dialogs.open("sync", { mode: "pull", info: d, how: how === "rebase" ? how : undefined });
      }
    } catch (e) {
      work.fail(p);
      notices.fail(e);
    } finally {
      rewrite.setBusy(false);
    }
  }

  /**
   * Pull the checked-out branch in a given way (the Pull menu item's chips): without asking, except
   * that a rebase says first which commits it rewrites, and a merge which files would conflict.
   */
  function pullWith(mode: "ff" | "merge" | "rebase") {
    if (mode !== "ff") return void pull(mode);
    void run((r) => syncApi.pull(r, "ff"), t("operations.what.pulling"));
  }

  /** Pulls a branch that is not checked out and then switches to it, so its files are written once
   * instead of first as they were and then as they are. When it cannot be pulled, nothing changes. */
  async function pullAndSwitch(branch: string) {
    const branches = useBranchesVM();
    if (!(await branches.leaveDetached())) return;
    void run(async (r) => {
      await useWorkVM().during("pull", () => syncApi.pullBranch(r, branch));
      await branches.switchBranch(r, branch);
      return t("operations.pulledAndSwitched", { branch });
    }, t("operations.what.switching", { branch }));
  }

  /** Pull a branch that is not checked out: fast-forward it to its upstream without switching. */
  function pullBranch(branch: string) {
    void run((r) => useWorkVM().during("pull", () => syncApi.pullBranch(r, branch)), t("operations.what.pullingBranch", { branch }));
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

  /** The sync dialog: the commits only one side has. */
  const divergenceStory = (path: string, base: string) => syncApi.divergenceStory(path, base);

  /** The sync dialog: what rebasing onto `base` would rewrite, and the commit it would stop on. */
  const rebaseReceipt = (path: string, base: string) => syncApi.rebaseReceipt(path, base);
  const checkRebase = (path: string, base: string) => syncApi.checkRebase(path, base);

  /** The sync dialog's answer. */
  function sync(mode: "pull" | "update", how: "merge" | "rebase", other: string) {
    if (mode === "pull") void run((r) => useWorkVM().during("update", () => syncApi.pull(r, how)), t("operations.what.pulling"));
    else void run((r) => useWorkVM().during("update", () => syncApi.updateFrom(r, other, how)), t("operations.what.updating", { other }));
  }

  // ── Stashes ──

  function restoreAction(s: Stash) {
    return {
      label: t("operations.restoreStashed"),
      run: () => void run((r) => syncApi.stashApply(r, s.hash, true)),
    };
  }

  /** Uncommitted changes block `what`: offers to stash them, then `retry`, and to restore them after.
   * When `retry` gives false it failed, and they come back at once. */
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
      if ((await retry()) === false) {
        await putBack(current.path, s);
        return;
      }
      const done = notices.notice;
      notices.say(
        done ? t("operations.stashedAfter", { done, message: s.message }) : t("operations.stashed", { message: s.message }),
        { action: restoreAction(s) },
      );
    } catch (e) {
      notices.fail(e);
    }
    await settled({ keepError: !!notices.error });
  }

  /** After a failed action: the changes stashed for it come back, below the error that is shown. */
  async function putBack(path: string, s: Stash) {
    const failure = notices.error;
    try {
      await syncApi.stashApply(path, s.hash, true);
      notices.addNote(t("problems.putBack"));
    } catch {
      notices.addNote(t("problems.stashSafe", { message: s.message }));
    }
    await settled({ keepError: !!failure });
  }

  /** Runs `open` (usually opening a dialog) once the work tree is clean, offering to stash first. */
  function withCleanTree(what: string, open: () => unknown) {
    if (!repo.trackedChanges) return void open();
    void offerStash(what, async () => open());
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

  /** Clean: drops this stash without asking again. The Archive keeps it. */
  const dropStashNow = (s: Stash) => syncApi.stashDrop(repos.current?.path ?? "", s.hash);

  /** Discarded changes come back: their stash goes on the list again and is applied. */
  function bringBack(s: Stash) {
    void run(async (r) => {
      await syncApi.stashRestore(r, s.hash, s.message, s.branch);
      return syncApi.stashApply(r, s.hash, true);
    });
  }

  /** The stash dialog: stashes the uncommitted changes (with untracked files when asked). */
  const saveStash = (path: string, message: string, untracked: boolean) => syncApi.stashSave(path, message, untracked);

  /** The stash dialog made a stash. */
  function stashed(s: Stash) {
    notices.clearError();
    notices.say(t("operations.stashed", { message: s.message }), { action: restoreAction(s) });
  }

  // ── Keeping current without a click ──
  //
  // - Local changes: the backend looks again after everything the app did, and when the IDE or a
  //   terminal changed something (`state-changed`). Focus still asks, in case the files cannot be
  //   watched.
  // - Remote changes: on focus and every minute a quick check asks each remote for its branch tips
  //   and fetches the ones that moved, so a pull request merged on GitHub shows up within seconds.
  //   Every `fetchMinutes` all remotes are fetched. 0 turns both off.
  //
  // Nothing changes on screen while an action or a dialog is under way; what was found meanwhile
  // shows once it ends.

  /** What was found while the app was busy, shown when it is not. */
  let held: Looked | null = null;
  let lastCheck = 0;
  let lastFull = Date.now();

  const holding = () => dialogs.isOpen || repo.busy;
  const blocked = () => holding() || repo.loading || repo.fetching;

  async function showHeld() {
    const path = repos.current?.path;
    if (!held || !path || holding()) return;
    const found = held;
    held = null;
    try {
      await follow(path, found);
    } catch (e) {
      // Files change all the time: the next change tries again. Anything else is worth a word.
      if (found.versions.branches === undefined) console.debug("could not load the changes", e);
      else if (repos.current?.path === path) notices.fail(e);
    }
  }

  function onStateChange({ repo: path, look, versions }: StateChange) {
    if (path !== repos.current?.path) return;
    held = { look, versions: { ...held?.versions, ...versions } };
    void showHeld();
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
    // Files nobody watches are looked at here, whatever the setting says.
    if (settings.values.refreshOnFocus || !repo.filesWatched) void refresh({ keepError: true });
    if (settings.values.refreshOnFocus) {
      if (settings.values.githubOnFocus) useForgeVM().loadIfStale();
    }
  }

  let stopAuto: (() => void) | null = null;

  /** Starts keeping the open repository current (the app's window, once); `stopAutoSync` ends it. */
  function startAutoSync() {
    if (stopAuto) return;
    const stopHolding = watch(holding, (h) => !h && void showHeld());
    // One watcher, on whichever repository is open.
    const stopWatch = watch(
      () => repos.current?.path,
      (path) => {
        lastFull = Date.now();
        if (!path) {
          syncApi.unwatchRepo().catch(() => {});
          return;
        }
        const watched = (all: boolean) => {
          if (repos.current?.path === path) repo.filesWatched = all;
        };
        syncApi.watchRepo(path).then(
          (w) => watched(w === "everything"),
          (e) => {
            watched(false);
            console.debug("nothing is watched; looking on focus only", e);
          },
        );
      },
      { immediate: true },
    );
    window.addEventListener("focus", onFocus);
    const timer = setInterval(tick, CHECK_EVERY);
    let unlisten = () => {};
    let stopped = false;
    syncEvents.stateChanged(onStateChange).then(
      (u) => (stopped ? u() : (unlisten = u)),
      () => {}, // Not running in Tauri.
    );
    stopAuto = () => {
      stopped = true;
      stopHolding();
      stopWatch();
      window.removeEventListener("focus", onFocus);
      clearInterval(timer);
      unlisten();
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
    filesWatched,
    loading,
    fetching,
    trackedChanges,
    refresh,
    settled,
    reload,
    outdated,
    reset,
    backgroundFetch,
    fetch,
    syncNow,
    pull,
    pullWith,
    pullBranch,
    pullAndSwitch,
    updateFrom,
    updateCheck,
    divergenceStory,
    rebaseReceipt,
    checkRebase,
    sync,
    offerStash,
    withCleanTree,
    applyStash,
    dropStash,
    dropStashNow,
    bringBack,
    saveStash,
    stashed,
    startAutoSync,
    stopAutoSync,
  };
});
