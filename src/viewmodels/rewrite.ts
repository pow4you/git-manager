// View-model: rewrite: running an action that changes the repository (`run`: its notice, "Stash and
// continue" and the reload after it), the operation in progress (rebase, merge, cherry-pick,
// revert, a split) and its bar, and the actions that rewrite commits: merge, reshape, reorder,
// revert, reset, check out, move and copy, resplit and redate. Writes the operation part of the
// repo store, asks the backend (`@/gateway/rewrite`) and reloads through sync. Views read this,
// never the stores.
import { defineStore } from "pinia";
import { computed, reactive } from "vue";
import type { Row } from "@/gateway/history";
import type { OperationState, ResetMode, Resolved } from "@/gateway/rewrite";
import { rewriteApi } from "@/gateway/rewrite";
import type { Since } from "@/gateway/saved";
import { errorText, shortSha } from "@/format";
import { t } from "@/i18n";
import { isDirtyError } from "@/problems";
import type { ReshapePreset } from "@/stores/dialogs";
import { useDialogsStore } from "@/stores/dialogs";
import { useNoticesStore } from "@/stores/notices";
import { useRepoStore } from "@/stores/repo";
import { useReposStore } from "@/stores/repos";
import { useSettingsStore } from "@/stores/settings";
import { useUiStore } from "@/stores/ui";
import { useBranchesVM } from "./branches";
import { useChangesVM } from "./changes";
import { useHistoryVM } from "./history";
import { useSyncVM } from "./sync";
import type { WorkKind } from "@/progress";
import { useWorkVM } from "./work";

/** The backend's message for a plain single commit, which needs no notice. */
const ONE_COMMIT = "Created 1 commit.";

export const useRewriteVM = defineStore("rewriteVM", () => {
  const repo = useRepoStore();
  const repos = useReposStore();
  const notices = useNoticesStore();
  const dialogs = useDialogsStore();
  const settings = useSettingsStore();
  const ui = useUiStore();

  const op = computed(() => repo.op);
  const opBlocked = computed(() => repo.opBlocked);
  const ownCommits = computed(() => repo.ownCommits);
  /** An action started from the toolbar or a bar is running. */
  const busy = computed(() => repo.busy);

  function setBusy(on: boolean) {
    repo.busy = on;
  }

  /** The operation in progress (for a reload, which applies it); `since` says which saved answer will do. */
  const loadOperationState = (path: string, since?: Since) => rewriteApi.operationState(path, since);

  function applyOperation(state: OperationState | null) {
    repo.op = state;
  }

  // ── Running actions ──

  /**
   * After an action: when it rewrote commits, the notice offers to compare the old and new patches.
   * `before` is `op.rewrote` from before it. Not after an Undo, which only uncovers an older one.
   */
  function offerPatches(before: string | null) {
    const now = repo.op?.rewrote;
    if (!now || now === before || repo.op?.redo) return;
    const said = notices.notice ?? t("operations.rewrote", { what: repo.op?.undo ?? "" });
    // A notice that already offers something keeps it; the action is in the app menu too.
    if (notices.action?.for === said) return;
    notices.say(said, { url: notices.url, action: { label: t("operations.showPatches"), run: showPatches } });
  }

  const rewroteNow = () => repo.op?.rewrote ?? null;
  const showPatches = () => void dialogs.open("patches");

  /** After an operation: conflicts or a split continue in Changes. */
  function afterOperation(state: OperationState | null) {
    if (state) {
      const before = rewroteNow();
      repo.op = state;
      useSyncVM().outdated("operation");
      offerPatches(before);
    }
    if (state?.conflicted.length || state?.split) ui.view = "changes";
  }

  /**
   * Runs an action and waits until its result shows; a string it returns becomes the notice. With `stashAs`, an action
   * that uncommitted changes block offers "Stash and continue": the changes are stashed, the
   * action runs again, and the notice offers to restore them. Gives whether it worked; when it asks
   * about a stash, that goes on by itself.
   */
  async function run(action: (repo: string) => Promise<unknown>, stashAs?: string): Promise<boolean> {
    const current = repos.current;
    if (!current) return false;
    const before = rewroteNow();
    repo.busy = true;
    notices.dismissNotice();
    let failed = false;
    try {
      const result = await action(current.path);
      notices.clearError();
      // An action set with the same message (Restore it) stays with it.
      if (typeof result === "string" && result) notices.say(result);
    } catch (e) {
      if (stashAs && isDirtyError(errorText(e))) void useSyncVM().offerStash(stashAs, () => run(action));
      else {
        notices.fail(e);
        failed = true;
      }
    } finally {
      repo.busy = false;
      await useSyncVM().settled({ keepError: failed });
      if (!failed && repos.current?.path === current.path) offerPatches(before);
      if (repo.op?.split || repo.op?.conflicted.length) ui.view = "changes";
    }
    return !failed;
  }

  // ── The operation in progress ──

  const opName = computed(() => {
    const s = repo.op;
    if (!s || s.kind === "none") return "";
    const name = t(`operations.kind.${s.kind}`);
    return s.total ? t("operations.withStep", { what: name, done: s.done, total: s.total }) : name;
  });

  /** What a split is splitting, quoted, with the step. */
  const splitName = computed(() => {
    const s = repo.op;
    if (!s?.split) return "";
    const quoted = t("operations.quoted", { text: s.split.subject });
    return s.total ? t("operations.withStep", { what: quoted, done: s.done, total: s.total }) : quoted;
  });

  /** The operation bar's text; empty when nothing is in progress. */
  const message = computed(() => {
    const s = repo.op;
    if (!s || s.kind === "none") return "";
    if (s.conflicted.length) {
      const recorded = new Set(s.recorded.map((r) => r.path));
      if (s.conflicted.every((p) => recorded.has(p))) return t("operations.bar.recorded", { what: opName.value }, s.conflicted.length);
      return t("operations.bar.conflicts", { what: opName.value, ide: settings.ideName }, s.conflicted.length);
    }
    if (s.split) {
      const left = s.trackedChanges + s.untracked;
      return left
        ? t("operations.bar.splitLeft", { what: splitName.value }, left)
        : t("operations.bar.split", { what: splitName.value });
    }
    return t("operations.bar.inProgress", { what: opName.value });
  });

  /** A short form of the bar, for the work tree row in the graph. */
  const title = computed(() => {
    const s = repo.op;
    if (!s || s.kind === "none") return "";
    if (s.conflicted.length) return t("operations.title.conflicts", { what: opName.value });
    if (s.split) return t("operations.title.split", { what: splitName.value });
    return t("operations.title.inProgress", { what: opName.value });
  });

  const canContinue = computed(() => {
    const s = repo.op;
    if (!s || s.kind === "none" || s.conflicted.length) return false;
    return !s.split || s.trackedChanges === 0;
  });

  const continueOp = () => run((r) => useWorkVM().during("update", () => rewriteApi.operationContinue(r)));
  const abortOp = () => run(rewriteApi.operationAbort);

  // ── Conflicts resolved from a recording ──

  /** Brings one conflict back; asks first when the file was changed since. */
  async function undoRecorded(file: Resolved) {
    const ok =
      !file.edited ||
      (await dialogs.confirm({
        title: t("operations.recorded.title"),
        message: t("operations.recorded.message", { file: file.path }),
        confirmLabel: t("operations.recorded.confirm"),
        danger: true,
      }));
    if (ok) await run((r) => rewriteApi.undoRecorded(r, file.path));
  }

  const recordings = {
    /** Of the step in progress. */
    used: computed(() => repo.op?.recorded ?? []),
    undo: undoRecorded,
    open: () => void dialogs.open("recordings"),
    list: (path: string) => rewriteApi.listRecordings(path),
    forget: (path: string, ids: string[]) => rewriteApi.forgetRecordings(path, ids),
  };

  // ── Merging and resplitting ──

  /** Merging into the checked-out branch runs in the work tree, so it needs a clean one. */
  function merge(source: string, target: string) {
    const open = () => dialogs.open("merge", { source, target });
    if (target === repo.branchInfo?.head) useSyncVM().withCleanTree(t("operations.what.merging", { target }), open);
    else open();
  }

  /** The merge dialog finished. */
  async function merged(state: OperationState, source: string, target: string) {
    afterOperation(state);
    if (!state.conflicted.length && state.kind === "none") notices.say(t("operations.merged", { source, target }));
    await useSyncVM().settled();
    useBranchesVM().afterMerge(state);
  }

  function resplit(branch: string, opts: { base?: string | null; moveOff?: boolean; intoChildren?: boolean; sorted?: boolean } = {}) {
    dialogs.open("resplit", { branch, ...opts });
  }

  /** The resplit dialog finished. */
  async function resplitted(message: string) {
    const path = repos.current?.path;
    const before = rewroteNow();
    notices.say(message);
    await useSyncVM().settled();
    if (repos.current?.path === path) offerPatches(before);
  }

  /** The banner's "Move to branches": commits that landed on a protected branch. */
  function moveStrayCommits() {
    const b = repo.strayCommits;
    if (b?.upstream) resplit(b.branch, { base: b.upstream, moveOff: true });
  }

  // ── Commits ──

  /** `from`: the oldest commit to change; null for the branch's own commits. */
  function reshape(from: string | null, preset: ReshapePreset | null = null) {
    dialogs.open("reshape", { from, preset });
  }

  /** Switches to a branch and opens Reshape there. */
  async function reshapeOn(branch: string, from: string | null) {
    await useBranchesVM().switchTo(branch);
    if (repo.branchInfo?.head === branch) reshape(from);
  }

  /** A commit dragged onto another in the graph takes its place; Reshape opens with that order. */
  function reorder(dragged: string, onto: string) {
    const own = repo.ownCommits;
    const from = own.indexOf(dragged);
    const to = own.indexOf(onto);
    if (from < 0 || to < 0 || from === to) return;
    const order = own.slice();
    order.splice(from, 1);
    order.splice(to, 0, dragged);
    const oldest = Math.max(from, to);
    reshape(own[oldest], { order: order.slice(0, oldest + 1).reverse() });
  }

  async function revert(row: Row) {
    const isMerge = row.parents.length > 1;
    const branch = repo.branchInfo?.head ?? t("operations.revert.currentBranch");
    // Conflict check before acting: a failed check only loses the warning, never the revert.
    const path = repos.current?.path;
    const files = path ? await rewriteApi.checkRevert(path, row.hash).catch(() => [] as string[]) : [];
    const ok = await dialogs.confirm({
      title: t("operations.revert.title"),
      message: t(isMerge ? "operations.revert.messageMerge" : "operations.revert.message", { branch, subject: row.subject }),
      conflicts: { message: t("operations.revert.conflicts", { ide: settings.ideName }, files.length), files },
      command: `git revert --no-edit ${isMerge ? "-m 1 " : ""}${shortSha(row.hash)}`,
      confirmLabel: t("operations.revert.confirm"),
      note: t("operations.revert.note"),
    });
    if (!ok) return;
    void run(async (r) => {
      const state = await rewriteApi.revertCommit(r, row.hash);
      return state.conflicted.length ? "" : t("operations.reverted", { subject: row.subject });
    }, t("operations.what.reverting"));
  }

  async function resetTo(row: Row, mode: ResetMode = "mixed") {
    const branch = repo.branchInfo?.head ?? t("operations.reset.theBranch");
    const hash = shortSha(row.hash);
    const ok = await dialogs.confirm({
      title: t("operations.reset.title", { branch, hash }),
      message: t(`operations.reset.${mode === "mixed" ? "message" : mode}`, { branch, subject: row.subject }),
      warning: t("operations.reset.warning"),
      command: `git reset --${mode} ${hash}`,
      confirmLabel: t("operations.reset.confirm", { branch }),
      danger: true,
      note: t("operations.undoNote"),
    });
    if (ok) void run((r) => rewriteApi.resetTo(r, row.hash, mode));
  }

  function checkout(row: Row) {
    return checkoutRevision(row.hash, shortSha(row.hash), row.subject);
  }

  /** Checks out a commit, a tag or a SHA prefix without a branch (detached), after asking. */
  async function checkoutRevision(rev: string, shown: string, subject: string) {
    const ok = await dialogs.confirm({
      title: t("operations.checkout.title", { hash: shown }),
      message: t("operations.checkout.message", { subject }),
      warning: t("operations.checkout.warning"),
      command: `git switch --detach ${shown}`,
      confirmLabel: t("operations.checkout.confirm"),
    });
    if (ok && (await useBranchesVM().leaveDetached())) void run((r) => rewriteApi.checkoutCommit(r, rev), t("operations.what.checkingOut"));
  }

  function moveCommit(hash: string, target: string) {
    void run((r) => rewriteApi.moveCommit(r, hash, target), t("operations.what.moving"));
  }

  function copyCommit(hash: string, target: string) {
    void run(async (r) => {
      const state = await rewriteApi.copyCommit(r, hash, target);
      return state.conflicted.length ? "" : t("operations.copiedTo", { target });
    }, t("operations.what.copying", { target }));
  }

  /** What bringing `version` of a change back in place of `now` would do. */
  const checkRestoreVersion = (now: string, version: string, files: string[]) =>
    rewriteApi.checkRestoreVersion(repos.current?.path ?? "", now, version, files);

  function restoreVersion(now: string, version: string, files: string[], pushedToo: boolean) {
    return run((r) => rewriteApi.restoreVersion(r, now, version, files, pushedToo), t("operations.what.restoringVersion"));
  }

  /** The commit button or the review sheet wrote commits: say what was made and select the tip. */
  async function committed(message: string) {
    useChangesVM().clearMessage();
    await useSyncVM().settled();
    if (message !== ONE_COMMIT) notices.say(message);
    useHistoryVM().selectHead();
  }

  // ── For the dialogs and menus that work these out themselves (merge, reshape, redate, resplit,
  // move or copy a commit, the commit menu) ──

  type Api = typeof rewriteApi;
  /** The gateway function itself, called through here so the dialogs need no gateway. */
  const pass = <K extends keyof Api>(k: K): Api[K] =>
    ((...a: unknown[]) => (rewriteApi[k] as (...x: unknown[]) => unknown)(...a)) as Api[K];

  /** The same for one that may take long: with a progress bar. */
  const waited = <K extends keyof Api>(kind: WorkKind, k: K): Api[K] =>
    ((...a: unknown[]) => useWorkVM().during(kind, () => (rewriteApi[k] as (...x: unknown[]) => Promise<unknown>)(...a))) as Api[K];

  return {
    op,
    opBlocked,
    ownCommits,
    busy,
    setBusy,
    loadOperationState,
    applyOperation,
    run,
    afterOperation,
    message,
    title,
    canContinue,
    continueOp,
    abortOp,
    recordings: reactive(recordings),
    merge,
    merged,
    resplit,
    resplitted,
    showPatches,
    moveStrayCommits,
    reshape,
    reshapeOn,
    reorder,
    revert,
    resetTo,
    checkout,
    checkoutRevision,
    moveCommit,
    copyCommit,
    checkRestoreVersion,
    restoreVersion,
    committed,
    /** The commit menu: which branches have the commit, and what moving it would do. */
    commitContext: pass("commitContext"),
    checkCommitTargets: pass("checkCommitTargets"),
    /** The move and copy dialog: moves or copies at once (`moveCommit` above asks the run first). */
    moveCommitNow: pass("moveCommit"),
    copyCommitNow: pass("copyCommit"),
    operationState: async (path: string) => (await rewriteApi.operationState(path)).value,
    mergePreview: pass("mergePreview"),
    conflictRadar: pass("conflictRadar"),
    mergeBranch: pass("mergeBranch"),
    loadReshape: pass("reshapeLoad"),
    checkReshape: pass("checkReshape"),
    reshapeReceipt: pass("reshapeReceipt"),
    patchChanges: pass("patchChanges"),
    applyReshape: waited("reshape", "reshapeApply"),
    loadRedate: pass("redateLoad"),
    applyRedate: pass("redateApply"),
    loadResplit: pass("resplitLoad"),
    previewResplit: pass("resplitPreview"),
    createResplit: waited("resplit", "resplitCreate"),
  };
});
