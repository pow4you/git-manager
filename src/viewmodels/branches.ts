// View-model: branches: what git says about the branches (the branch part of the repo store),
// favourites and sort order, switching, creating, renaming and deleting, parents, the period
// branches of a layout, naming, and Clean up. Reads the repo (branch part), branches and picker
// stores, asks the backend (`@/gateway/branches`) and writes what comes back into them. Views read
// this, never the stores.
//
// Besides the branches it has one part, read as `useBranchesVM().picker` (the toolbar branch
// picker, in `branchPicker.ts`).
//
// Actions that change the repository run through the operations store's `run` (its notice,
// "Stash and continue" and the reload after it), which moves with rewrite.
import { defineStore } from "pinia";
import { computed, watch } from "vue";
import type { Branch, BranchInfo, Target } from "@/gateway/branches";
import type { OperationState } from "@/gateway/rewrite";
import { branchesApi } from "@/gateway/branches";
import { toggleFavourite as toggled } from "@/branchOrder";
import type { SortMode } from "@/branchOrder";
import { t } from "@/i18n";
import { newest } from "@/newest";
import { useBranchesStore } from "@/stores/branches";
import { useDialogsStore } from "@/stores/dialogs";
import { useNoticesStore } from "@/stores/notices";
import { useOperationsStore } from "@/stores/operations";
import { useRepoStore } from "@/stores/repo";
import { useReposStore } from "@/stores/repos";
import { branchPicker } from "./branchPicker";
import { useSyncVM } from "./sync";

export const useBranchesVM = defineStore("branchesVM", () => {
  const repo = useRepoStore();
  const repos = useReposStore();
  const order = useBranchesStore();
  const dialogs = useDialogsStore();
  const notices = useNoticesStore();
  /** Until rewrite has its view-model: runs an action, says its outcome and reloads. */
  const run = (action: (repo: string) => Promise<unknown>, stashAs?: string) => useOperationsStore().run(action, stashAs);

  // ── What git says about the branches ──

  const branchInfo = computed(() => repo.branchInfo);
  const localBranches = computed(() => repo.localBranches);
  const remoteBranchNames = computed(() => repo.remoteBranchNames);
  const headBranch = computed(() => repo.headBranch);
  const hasRemote = computed(() => repo.hasRemote);
  const roles = computed(() => repo.roles);
  const headProtected = computed(() => repo.headProtected);
  const headHasChildren = computed(() => repo.headHasChildren);
  const strayCommits = computed(() => repo.strayCommits);
  const groupCounts = computed(() => repo.groupCounts);

  /** The branches of a repository, as git says them now (for a full reload, which applies it). */
  const loadBranchInfo = (path: string) => branchesApi.listBranches(path);

  /** A full reload's branches. */
  function applyBranchInfo(info: BranchInfo | null) {
    repo.branchInfo = info;
  }

  /** Reloads the branches only; `still` says whether the answer is still wanted when it comes. */
  async function reloadBranchInfo(path: string, still: () => boolean = () => true) {
    const fresh = await branchesApi.listBranches(path);
    if (still()) repo.branchInfo = fresh;
  }

  /** The banner's ×: hides the stray commits of this branch tip. */
  function dismissStray() {
    const b = repo.strayCommits;
    if (b) repo.dismissedStray = new Set([...repo.dismissedStray, `${b.branch}@${b.hash}`]);
  }

  // Branches whose commits fall into independent groups ("3 changes" in the sidebar): asked for
  // each new tip after every reload, remembered per tip.
  const groupCache = new Map<string, number>();
  const groupToken = newest();
  async function loadGroupCounts(info: BranchInfo | null) {
    const current = repos.current;
    if (!current || !info) return;
    const r = repo.roles;
    const candidates = info.branches.filter(
      (b) => b.kind === "local" && !b.merged && b.branch !== info.defaultBranch && !r?.protected.has(b.branch),
    );
    const key = (b: { branch: string; hash: string }) => `${current.path}|${b.branch}@${b.hash}`;
    const todo = candidates.filter((b) => !groupCache.has(key(b))).map((b) => b.branch);
    const mine = groupToken.begin();
    if (todo.length) {
      try {
        const found = new Map(await branchesApi.branchGroups(current.path, todo));
        for (const b of candidates) if (todo.includes(b.branch)) groupCache.set(key(b), found.get(b.branch) ?? 0);
      } catch {
        return;
      }
    }
    if (!mine()) return;
    const out: Record<string, number> = {};
    for (const b of candidates) {
      const n = groupCache.get(key(b)) ?? 0;
      if (n > 1) out[b.branch] = n;
    }
    repo.groupCounts = out;
  }
  watch(() => repo.branchInfo, (info) => void loadGroupCounts(info));

  // ── Favourites and order ──

  const sortMode = computed(() => order.sortMode);
  const recent = computed(() => order.recent);
  const compare = computed(() => order.compare);
  const isFavourite = (b: Branch) => order.isFavourite(b);

  function setSortMode(mode: SortMode) {
    order.sortMode = mode;
  }

  function toggleFavourite(b: Branch) {
    const info = repo.branchInfo;
    const path = repos.current?.path;
    if (!info || !path) return;
    const next = toggled(b, info, order.favourites);
    const all = { ...order.favouritesByRepo };
    if (next.starred.length || next.unstarred.length) all[path] = next;
    else delete all[path];
    order.favouritesByRepo = all;
  }

  // ── Switching ──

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
      await branchesApi.switchBranch(r, branch);
      return t("operations.switched", { branch });
    }, t("operations.what.switching", { branch }));
  }

  /** The merge dialog: switches to the branch merged into first. */
  const switchBranch = (path: string, branch: string) => branchesApi.switchBranch(path, branch);

  // ── Creating, renaming, parents ──

  /** New branch from the sidebar or the branch switcher: under the checked-out branch when it has
   * child branches, else from where the layout starts new work. */
  function newBranch() {
    const head = repo.branchInfo?.head ?? null;
    if (repo.headHasChildren && head) dialogs.open("branch", { mode: "create", start: head, parent: head });
    else dialogs.open("branch", { mode: "create", start: repo.roles?.startFrom ?? head ?? "HEAD", parent: undefined });
  }

  /** A branch name for work described by this commit subject, by the naming pattern. */
  const nameFor = (path: string, subject: string) => branchesApi.branchNameFor(path, subject);
  /** Why a branch name cannot be used (`from` is the branch being renamed), or null. */
  const nameProblem = (path: string, name: string, from: string | null) => branchesApi.branchNameProblem(path, name, from);
  /** Branch names a naming pattern makes from these commit subjects. */
  const branchNamePreview = (pattern: string, words: number, subjects: string[]) =>
    branchesApi.branchNamePreview(pattern, words, subjects);

  /** The branch dialog: creates a branch at `start`, switching to it with `switchTo`. */
  const create = (path: string, name: string, start: string, switchTo: boolean, parent: string | null) =>
    branchesApi.createBranch(path, name, start, switchTo, parent);
  const rename = (path: string, from: string, to: string) => branchesApi.renameBranch(path, from, to);

  /** Renames a branch after checking the new name (a branch dropped on a folder). */
  function renameChecked(branch: string, name: string) {
    void run(async (r) => {
      const problem = await branchesApi.branchNameProblem(r, name, branch);
      if (problem) throw new Error(problem);
      return branchesApi.renameBranch(r, branch, name);
    });
  }

  /** The parent dialog: the branch's parent, or none. */
  const setParent = (path: string, branch: string, parent: string | null) => branchesApi.setBranchParent(path, branch, parent);

  async function setBranchOff(branch: string, on: boolean) {
    const current = repos.current;
    if (!current) return;
    try {
      await branchesApi.setBranchOff(current.path, branch, on ? null : false);
      notices.say(t(on ? "operations.branchOff.on" : "operations.branchOff.off", { branch }));
      await useSyncVM().refresh();
    } catch (e) {
      notices.fail(e);
    }
  }

  // ── Deleting and Clean up ──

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
    if (ok) void run((r) => branchesApi.deleteBranch(r, b.branch));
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
      const out = await branchesApi.deleteBranches(r, targets);
      const failed = out.find((o) => !o.ok);
      if (failed) throw new Error(failed.message);
      return out.map((o) => o.message).join("\n");
    });
  }

  /** Clean up: branches that look done or stale, older than `staleDays`. */
  const cleanupCandidates = (path: string, staleDays: number) => branchesApi.cleanupCandidates(path, staleDays);
  /** Clean up: deletes these branches, local and remote; one outcome each. */
  const deleteTargets = (path: string, targets: Target[]) => branchesApi.deleteBranches(path, targets);
  /** Clean up: puts a deleted branch back. */
  const restore = (path: string, target: Target) => branchesApi.restoreBranch(path, target);

  // ── Periods and promoting, for a layout ──

  /** After closing an ended period, start the current one if it does not exist yet. */
  let startPeriodAfterMerge = false;

  /** Create this period's work branch from the integration branch and switch to it. */
  function startPeriod() {
    const r = repo.roles;
    if (!r?.currentPeriod || !r.integration) return;
    const name = r.currentPeriod;
    const from = r.integration;
    void run(async (path) => {
      await branchesApi.createBranch(path, name, from, true);
      return t("operations.started", { name, from });
    }, t("operations.what.starting", { name }));
  }

  function closePeriod(branch: string) {
    const r = repo.roles;
    if (!r?.integration) return;
    startPeriodAfterMerge = !r.hasCurrentPeriod;
    dialogs.open("merge", { source: branch, target: r.integration });
  }

  /** A merge finished (after its reload): a closed period's successor starts if it is still missing. */
  function afterMerge(state: OperationState) {
    const startNext = startPeriodAfterMerge;
    startPeriodAfterMerge = false;
    if (startNext && state.kind === "none" && !state.conflicted.length && repo.roles && !repo.roles.hasCurrentPeriod) startPeriod();
  }

  /** Promote along the chain; a target that does not exist yet is created from the source. */
  function promote(source: string, target: string) {
    if (repo.localBranches.includes(target)) {
      dialogs.open("merge", { source, target });
      return;
    }
    void run(async (path) => {
      await branchesApi.createBranch(path, target, source, false);
      return t("operations.created", { target, source });
    }, t("operations.what.creating", { target }));
  }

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

  const picker = branchPicker(switchTo);

  return {
    branchInfo,
    localBranches,
    remoteBranchNames,
    headBranch,
    hasRemote,
    roles,
    headProtected,
    headHasChildren,
    strayCommits,
    groupCounts,
    headLabel,
    loadBranchInfo,
    applyBranchInfo,
    reloadBranchInfo,
    dismissStray,
    sortMode,
    recent,
    compare,
    isFavourite,
    setSortMode,
    toggleFavourite,
    leaveDetached,
    switchTo,
    switchBranch,
    newBranch,
    nameFor,
    nameProblem,
    branchNamePreview,
    create,
    rename,
    renameChecked,
    setParent,
    setBranchOff,
    deleteBranch,
    deleteRemoteBranch,
    cleanupCandidates,
    deleteTargets,
    restore,
    startPeriod,
    closePeriod,
    afterMerge,
    promote,
    picker,
  };
});
