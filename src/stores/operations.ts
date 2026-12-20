import { defineStore } from "pinia";
import { computed, ref } from "vue";
import type { OperationState, ResetMode, Row } from "@/api";
import { api } from "@/api";
import { t } from "@/i18n";
import { useDialogsStore } from "./dialogs";
import type { ReshapePreset } from "./dialogs";
import { useNoticesStore } from "./notices";
import { useRepoStore } from "./repo";
import { useReposStore } from "./repos";
import { useSettingsStore } from "./settings";
import { useUiStore } from "./ui";
import { useHistoryVM } from "@/viewmodels/history";
import { useChangesVM } from "@/viewmodels/changes";
import { useBranchesVM } from "@/viewmodels/branches";
import { useSyncVM } from "@/viewmodels/sync";
import { errorText } from "@/format";

/** git's and this app's ways of saying that uncommitted changes are in the way. */
function isDirtyError(text: string): boolean {
  return /uncommitted changes|commit your changes or stash them|would be overwritten|unstaged changes|local changes/i.test(text);
}

/** The backend's message for a plain single commit, which needs no notice. */
const ONE_COMMIT = "Created 1 commit.";

/**
 * Everything that changes the repository: running git actions, the confirmations before them,
 * the operation in progress (rebase, merge, ...) and the dialogs the actions open.
 */
export const useOperationsStore = defineStore("operations", () => {
  const notices = useNoticesStore();
  const repos = useReposStore();
  const repo = useRepoStore();
  const settings = useSettingsStore();
  const dialogs = useDialogsStore();
  const ui = useUiStore();

  /** An action started from the toolbar or a bar is running. */
  const busy = ref(false);

  // ----- Running actions -----

  /** After an operation: conflicts or a split continue in Changes. */
  function afterOperation(state: OperationState | null) {
    if (state) repo.op = state;
    if (state?.conflicted.length || state?.split) ui.view = "changes";
  }

  /**
   * Runs an action and reloads; a string it returns becomes the notice. With `stashAs`, an action
   * that uncommitted changes block offers "Stash and continue": the changes are stashed, the
   * action runs again, and the notice offers to restore them.
   */
  async function run(action: (repo: string) => Promise<unknown>, stashAs?: string) {
    const current = repos.current;
    if (!current) return;
    busy.value = true;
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
      busy.value = false;
      await useSyncVM().refresh({ keepError: failed });
      if (repo.op?.split || repo.op?.conflicted.length) ui.view = "changes";
    }
  }

  // ----- The operation in progress -----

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

  const continueOp = () => run(api.operationContinue);
  const abortOp = () => run(api.operationAbort);

  // ----- Branches -----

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
    await useSyncVM().refresh();
    useBranchesVM().afterMerge(state);
  }

  function resplit(branch: string, opts: { base?: string | null; moveOff?: boolean; intoChildren?: boolean } = {}) {
    dialogs.open("resplit", { branch, ...opts });
  }

  /** The banner's "Move to branches": commits that landed on a protected branch. */
  function moveStrayCommits() {
    const b = repo.strayCommits;
    if (b?.upstream) resplit(b.branch, { base: b.upstream, moveOff: true });
  }

  // ----- Commits -----

  function reshape(base: string | null, preset: ReshapePreset | null = null) {
    useSyncVM().withCleanTree(t("operations.what.reshaping"), () => dialogs.open("reshape", { base, preset }));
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
    reshape(`${own[oldest]}^`, { order: order.slice(0, oldest + 1).reverse() });
  }

  async function revert(row: Row) {
    const merge = row.parents.length > 1;
    const branch = repo.branchInfo?.head ?? t("operations.revert.currentBranch");
    // Conflict check before acting: a failed check only loses the warning, never the revert.
    const path = repos.current?.path;
    const files = path ? await api.checkRevert(path, row.hash).catch(() => [] as string[]) : [];
    const ok = await dialogs.confirm({
      title: t("operations.revert.title"),
      message: t(merge ? "operations.revert.messageMerge" : "operations.revert.message", { branch, subject: row.subject }),
      conflicts: { message: t("operations.revert.conflicts", { ide: settings.ideName }, files.length), files },
      command: `git revert --no-edit ${merge ? "-m 1 " : ""}${row.hash.slice(0, 7)}`,
      confirmLabel: t("operations.revert.confirm"),
      note: t("operations.revert.note"),
    });
    if (!ok) return;
    void run(async (r) => {
      const state = await api.revertCommit(r, row.hash);
      return state.conflicted.length ? "" : t("operations.reverted", { subject: row.subject });
    }, t("operations.what.reverting"));
  }

  async function resetTo(row: Row, mode: ResetMode = "mixed") {
    const branch = repo.branchInfo?.head ?? t("operations.reset.theBranch");
    const hash = row.hash.slice(0, 7);
    const ok = await dialogs.confirm({
      title: t("operations.reset.title", { branch, hash }),
      message: t(`operations.reset.${mode === "mixed" ? "message" : mode}`, { branch, subject: row.subject }),
      warning: t("operations.reset.warning"),
      command: `git reset --${mode} ${hash}`,
      confirmLabel: t("operations.reset.confirm", { branch }),
      danger: true,
      note: t("operations.undoNote"),
    });
    if (ok) void run((r) => api.resetTo(r, row.hash, mode));
  }

  function checkout(row: Row) {
    return checkoutRevision(row.hash, row.hash.slice(0, 7), row.subject);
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
    if (ok && (await useBranchesVM().leaveDetached())) void run((r) => api.checkoutCommit(r, rev), t("operations.what.checkingOut"));
  }

  function moveCommit(hash: string, target: string) {
    void run((r) => api.moveCommit(r, hash, target), t("operations.what.moving"));
  }

  function copyCommit(hash: string, target: string) {
    void run(async (r) => {
      const state = await api.copyCommit(r, hash, target);
      return state.conflicted.length ? "" : t("operations.copiedTo", { target });
    }, t("operations.what.copying", { target }));
  }

  /** The commit button or the review sheet wrote commits: say what was made and select the tip. */
  async function committed(message: string) {
    useChangesVM().clearMessage();
    await useSyncVM().refresh();
    if (message !== ONE_COMMIT) notices.say(message);
    useHistoryVM().selectHead();
  }

  // ----- Other -----

  async function copyText(text: string, what: string) {
    try {
      await navigator.clipboard.writeText(text);
      notices.say(t("operations.copied", { what }));
    } catch (e) {
      notices.fail(e);
    }
  }

  async function openInIde(file?: string, line?: number) {
    const current = repos.current;
    if (!current) return;
    try {
      await api.openInIde(current.path, file, line);
    } catch (e) {
      notices.fail(e);
    }
  }

  return {
    busy,
    message,
    title,
    canContinue,
    run,
    afterOperation,
    continueOp,
    abortOp,
    merge,
    merged,
    resplit,
    moveStrayCommits,
    reshape,
    reorder,
    revert,
    resetTo,
    checkout,
    checkoutRevision,
    moveCommit,
    copyCommit,
    committed,
    copyText,
    openInIde,
  };
});
