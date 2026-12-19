import { defineStore } from "pinia";
import { computed, ref } from "vue";
import type { Branch, OperationState, ResetMode, Row, Stash, Target } from "@/api";
import { api, errorText } from "@/api";
import { t } from "@/i18n";
import { useChangesStore } from "./changes";
import { useDialogsStore } from "./dialogs";
import type { ReshapePreset } from "./dialogs";
import { useForgeStore } from "./forge";
import { useHistoryStore } from "./history";
import { useNoticesStore } from "./notices";
import { useRepoStore } from "./repo";
import { useReposStore } from "./repos";
import { useSettingsStore } from "./settings";
import { useUiStore } from "./ui";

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
  const forge = useForgeStore();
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
      if (stashAs && isDirtyError(errorText(e))) void offerStash(stashAs, () => run(action));
      else {
        notices.fail(e);
        failed = true;
      }
    } finally {
      busy.value = false;
      await repo.refresh({ keepError: failed });
      if (repo.op?.split || repo.op?.conflicted.length) ui.view = "changes";
    }
  }

  function restoreAction(s: Stash) {
    return {
      label: t("operations.restoreStashed"),
      run: () => void run((r) => api.stashApply(r, s.hash, true)),
    };
  }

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
      const s = await api.stashSave(current.path, message, false);
      await retry();
      const done = notices.notice;
      notices.say(
        done ? t("operations.stashedAfter", { done, message: s.message }) : t("operations.stashed", { message: s.message }),
        { action: restoreAction(s) },
      );
    } catch (e) {
      notices.fail(e);
    }
    await repo.refresh({ keepError: !!notices.error });
  }

  /** Runs `open` (usually opening a dialog) once the work tree is clean, offering to stash first. */
  function withCleanTree(what: string, open: () => void) {
    if (!repo.trackedChanges) return open();
    void offerStash(what, open);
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

  /** The checked-out branch for the branch switcher. */
  const headLabel = computed(() => {
    const info = repo.branchInfo;
    if (!info) return "";
    if (repo.op?.kind === "rebase" && repo.op.branch) return t("operations.headLabel.rebasing", { branch: repo.op.branch });
    if (info.head) return info.head;
    return info.headHash
      ? t("operations.headLabel.detached", { hash: info.headHash.slice(0, 8) })
      : t("operations.headLabel.noCommits");
  });

  const continueOp = () => run(api.operationContinue);
  const abortOp = () => run(api.operationAbort);
  const undo = () => run(api.undoLast);
  const redo = () => run(api.redoLast);

  // ----- Syncing -----

  /** Fetch, then pull; asks how when both sides have new commits. */
  async function pull() {
    const current = repos.current;
    if (!current) return;
    busy.value = true;
    try {
      const d = await api.pullCheck(current.path);
      if (d.behind === 0) {
        notices.say(
          d.ahead
            ? t("operations.upToDateAhead", { branch: d.branch, other: d.other, ahead: d.ahead })
            : t("operations.upToDate", { branch: d.branch, other: d.other }),
        );
        await repo.refresh();
      } else if (d.ahead === 0) {
        busy.value = false;
        await run((r) => api.pull(r, "ff"), t("operations.what.pulling"));
      } else {
        await repo.refresh();
        dialogs.open("sync", { mode: "pull", info: d });
      }
    } catch (e) {
      notices.fail(e);
    } finally {
      busy.value = false;
    }
  }

  /** Pull the checked-out branch in a given way, without asking (the Pull menu item's chips). */
  function pullWith(mode: "ff" | "merge" | "rebase") {
    void run((r) => api.pull(r, mode), t("operations.what.pulling"));
  }

  /** Pull a branch that is not checked out: fast-forward it to its upstream without switching. */
  function pullBranch(branch: string) {
    void run((r) => api.pullBranch(r, branch), t("operations.what.pullingBranch", { branch }));
  }

  /** "Update from main": asks how to bring `base` in. */
  async function updateFrom(base: string) {
    const current = repos.current;
    if (!current) return;
    try {
      const info = await api.updateCheck(current.path, base);
      const bases = [repo.branchInfo?.defaultRemoteBranch, repo.branchInfo?.defaultBranch].filter((b): b is string => !!b);
      dialogs.open("sync", { mode: "update", info, bases });
    } catch (e) {
      notices.fail(e);
    }
  }

  /** The sync dialog's answer. */
  function sync(mode: "pull" | "update", how: "merge" | "rebase", other: string) {
    if (mode === "pull") void run((r) => api.pull(r, how), t("operations.what.pulling"));
    else void run((r) => api.updateFrom(r, other, how), t("operations.what.updating", { other }));
  }

  /** Sync: fetch every remote, reload branches, history and changes, then PRs and checks. */
  async function syncNow() {
    if (await repo.fetch()) void forge.load();
  }

  function push(branch: string) {
    void run(async (r) => {
      const msg = await api.pushBranch(r, branch);
      void forge.load();
      return msg;
    });
  }

  // ----- Branches -----

  /**
   * Before leaving a detached HEAD whose commits no branch has: offers a branch for them first.
   * True to go ahead; on "Create branch" the branch dialog opens instead.
   */
  async function leaveDetached(): Promise<boolean> {
    const info = repo.branchInfo;
    const n = info?.detachedWork ?? 0;
    if (!n || !info?.headHash) return true;
    const answer = await dialogs.choose({
      title: t("operations.leaveDetached.title", n),
      message: t("operations.leaveDetached.message"),
      confirmLabel: t("operations.leaveDetached.branch"),
      other: t("operations.leaveDetached.anyway"),
    });
    if (answer === true) dialogs.open("branch", { mode: "create", start: info.headHash });
    return answer === "other";
  }

  async function switchTo(branch: string) {
    if (!(await leaveDetached())) return;
    void run(async (r) => {
      await api.switchBranch(r, branch);
      return t("operations.switched", { branch });
    }, t("operations.what.switching", { branch }));
  }

  /** New branch from the sidebar or the branch switcher: under the checked-out branch when it has
   * child branches, else from where the layout starts new work. */
  function newBranch() {
    const head = repo.branchInfo?.head ?? null;
    if (repo.headHasChildren && head) dialogs.open("branch", { mode: "create", start: head, parent: head });
    else dialogs.open("branch", { mode: "create", start: repo.roles?.startFrom ?? head ?? "HEAD", parent: undefined });
  }

  async function setBranchOff(branch: string, on: boolean) {
    const current = repos.current;
    if (!current) return;
    try {
      await api.setBranchOff(current.path, branch, on ? null : false);
      notices.say(t(on ? "operations.branchOff.on" : "operations.branchOff.off", { branch }));
      await repo.refresh();
    } catch (e) {
      notices.fail(e);
    }
  }

  async function deleteBranch(b: Branch) {
    const base = repo.branchInfo?.defaultBranch ?? t("operations.deleteBranch.defaultBranch");
    const ok = await dialogs.confirm({
      title: t("operations.deleteBranch.title", { branch: b.branch }),
      message: t(b.merged ? "operations.deleteBranch.merged" : "operations.deleteBranch.unmerged", { branch: b.branch, base }),
      warning: b.merged ? undefined : t("operations.deleteBranch.warning"),
      command: `git branch -D ${b.branch}`,
      confirmLabel: t("operations.deleteBranch.confirm", { branch: b.branch }),
      danger: true,
      note: t("operations.undoNote"),
    });
    if (ok) void run((r) => api.deleteBranch(r, b.branch));
  }

  /**
   * Delete a branch's remote branch, or both it and the local one. The remote branch of a local
   * branch is its upstream; a remote branch is itself.
   */
  async function deleteRemoteBranch(b: Branch, alsoLocal: boolean) {
    const remoteName = b.kind === "remote" ? b.name : b.upstream;
    const remote = repo.branchInfo?.branches.find((x) => x.kind === "remote" && x.name === remoteName);
    if (!remote?.remote) return;
    const local = alsoLocal && b.kind === "local" ? b : null;
    const ok = await dialogs.confirm({
      title: t(local ? "operations.deleteBranch.titleBoth" : "operations.deleteBranch.title", {
        branch: remote.name,
        local: b.branch,
      }),
      message: t("operations.deleteBranch.remote", { branch: remote.name }),
      warning: t("operations.deleteBranch.remoteWarning"),
      command: `git push ${remote.remote} --delete ${remote.branch}${local ? `; git branch -D ${local.branch}` : ""}`,
      confirmLabel: t("operations.deleteBranch.confirm", { branch: local ? b.branch : remote.name }),
      danger: true,
    });
    if (!ok) return;
    const targets: Target[] = [{ kind: "remote", remote: remote.remote, branch: remote.branch, hash: remote.hash }];
    if (local) targets.push({ kind: "local", remote: null, branch: local.branch, hash: local.hash });
    void run(async (r) => {
      const out = await api.deleteBranches(r, targets);
      const failed = out.find((o) => !o.ok);
      if (failed) throw new Error(failed.message);
      return out.map((o) => o.message).join("\n");
    });
  }

  /** Merging into the checked-out branch runs in the work tree, so it needs a clean one. */
  function merge(source: string, target: string) {
    const open = () => dialogs.open("merge", { source, target });
    if (target === repo.branchInfo?.head) withCleanTree(t("operations.what.merging", { target }), open);
    else open();
  }

  /** After closing an ended period, start the current one if it does not exist yet. */
  let startPeriodAfterMerge = false;

  /** The merge dialog finished. */
  async function merged(state: OperationState, source: string, target: string) {
    afterOperation(state);
    const startNext = startPeriodAfterMerge;
    startPeriodAfterMerge = false;
    if (!state.conflicted.length && state.kind === "none") notices.say(t("operations.merged", { source, target }));
    await repo.refresh();
    if (startNext && state.kind === "none" && !state.conflicted.length && repo.roles && !repo.roles.hasCurrentPeriod) startPeriod();
  }

  /** Create this period's work branch from the integration branch and switch to it. */
  function startPeriod() {
    const r = repo.roles;
    if (!r?.currentPeriod || !r.integration) return;
    const name = r.currentPeriod;
    const from = r.integration;
    void run(async (path) => {
      await api.createBranch(path, name, from, true);
      return t("operations.started", { name, from });
    }, t("operations.what.starting", { name }));
  }

  function closePeriod(branch: string) {
    const r = repo.roles;
    if (!r?.integration) return;
    startPeriodAfterMerge = !r.hasCurrentPeriod;
    dialogs.open("merge", { source: branch, target: r.integration });
  }

  /** Promote along the chain; a target that does not exist yet is created from the source. */
  function promote(source: string, target: string) {
    if (repo.localBranches.includes(target)) {
      dialogs.open("merge", { source, target });
      return;
    }
    void run(async (path) => {
      await api.createBranch(path, target, source, false);
      return t("operations.created", { target, source });
    }, t("operations.what.creating", { target }));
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
    withCleanTree(t("operations.what.reshaping"), () => dialogs.open("reshape", { base, preset }));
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
    if (ok && (await leaveDetached())) void run((r) => api.checkoutCommit(r, rev), t("operations.what.checkingOut"));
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
    useChangesStore().clearMessage();
    await repo.refresh();
    if (message !== ONE_COMMIT) notices.say(message);
    useHistoryStore().selectHead();
  }

  // ----- Stashes -----

  function applyStash(s: Stash, pop: boolean) {
    void run((r) => api.stashApply(r, s.hash, pop));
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
      const dropped = await api.stashDrop(r, s.hash);
      const message = t("operations.dropped", { message: dropped.message });
      notices.say(message, {
        action: {
          label: t("operations.restoreDropped"),
          run: () => void run((p) => api.stashRestore(p, dropped.hash, dropped.message, dropped.branch)),
        },
      });
      return message;
    });
  }

  /** The stash dialog made a stash. */
  async function stashed(s: Stash) {
    notices.say(t("operations.stashed", { message: s.message }), { action: restoreAction(s) });
    await repo.refresh();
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
    headLabel,
    run,
    afterOperation,
    withCleanTree,
    continueOp,
    abortOp,
    undo,
    redo,
    pull,
    pullWith,
    pullBranch,
    updateFrom,
    syncNow,
    sync,
    push,
    switchTo,
    newBranch,
    setBranchOff,
    deleteBranch,
    deleteRemoteBranch,
    merge,
    merged,
    startPeriod,
    closePeriod,
    promote,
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
    applyStash,
    dropStash,
    stashed,
    copyText,
    openInIde,
  };
});
