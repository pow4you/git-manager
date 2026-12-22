import { defineStore } from "pinia";
import { computed, ref } from "vue";
import type { BranchInfo, FileStatus, Graph, OperationState, Stash } from "@/api";
import { branchingFor, resolveRoles } from "@/layout";
import { json, usePersisted } from "@/persisted";
import { useReposStore } from "./repos";
import { useSettingsStore } from "./settings";

/**
 * What git says about the open repository: branches, history, uncommitted files, stashes and the
 * operation in progress. Plain state and getters, written by the view-models of the groups that
 * own each part: branches (branch info, group counts), history (the graph and its folds), sync
 * (reloading everything, files, stashes) and rewrite (the operation).
 */
export const useRepoStore = defineStore("repo", () => {
  const repos = useReposStore();
  const settings = useSettingsStore();

  const branchInfo = ref<BranchInfo | null>(null);
  const graph = ref<Graph | null>(null);
  /** The next page of older commits is loading. */
  const loadingOlder = ref(false);
  /** Folded merges per repository path. */
  const foldedByRepo = usePersisted<Record<string, string[]>>("folded-merges", {}, json());
  const folded = computed(() => new Set(foldedByRepo.value[repos.current?.path ?? ""] ?? []));
  /** Branches left out of the graph per repository path, by full ref name. */
  const hiddenByRepo = usePersisted<Record<string, string[]>>("hidden-branches", {}, json());
  const hidden = computed(() => hiddenByRepo.value[repos.current?.path ?? ""] ?? []);
  /** Repository paths whose graph shows only the checked-out branch and what it came from. */
  const onlyByRepo = usePersisted<Record<string, boolean>>("only-this-branch", {}, json());
  const onlyThisBranch = computed(() => !!onlyByRepo.value[repos.current?.path ?? ""]);
  const files = ref<FileStatus[]>([]);
  const stashes = ref<Stash[]>([]);
  const op = ref<OperationState | null>(null);
  /** Goes up whenever the files were looked at again, so open diffs reload too. */
  const version = ref(0);
  /** Goes up when everything was looked at again: the lists that are not saved follow it (worktrees, tags on the remotes, the Archive). */
  const checked = ref(0);
  /** Changed files are noticed as they change; else they are looked at when the window gets the focus. */
  const filesWatched = ref(true);
  const loading = ref(false);
  const fetching = ref(false);
  /** An action started from the toolbar or a bar is running. */
  const busy = ref(false);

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

  /** Branches whose commits fall into independent groups ("3 changes" in the sidebar), by name. */
  const groupCounts = ref<Record<string, number>>({});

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
    loadingOlder,
    foldedByRepo,
    folded,
    hiddenByRepo,
    hidden,
    onlyByRepo,
    onlyThisBranch,
    files,
    stashes,
    op,
    version,
    checked,
    filesWatched,
    loading,
    fetching,
    busy,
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
    dismissedStray,
    groupCounts,
    ownCommits,
  };
});
