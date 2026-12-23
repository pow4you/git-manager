// Part of the history view-model: change IDs: the change the selected commit is a version of, the
// commits whose change went two ways, and what the history dialog reads. Built by `useHistoryVM`
// and read as `useHistoryVM().changes`. Bringing a version back is the rewrite view-model's.
import { computed, reactive, watch } from "vue";
import type { Branch } from "@/gateway/branches";
import type { ChangeVersion, historyApi } from "@/gateway/history";
import { newest } from "@/newest";
import { useHistoryStore } from "@/stores/history";
import { useRepoStore } from "@/stores/repo";
import { useReposStore } from "@/stores/repos";
import { useForgeVM } from "./forge";

export function changeIds(api: typeof historyApi) {
  const repo = useRepoStore();
  const history = useHistoryStore();
  const repos = useReposStore();
  const path = () => repos.current?.path ?? "";

  const current = computed(() => history.change);
  const diverged = computed(() => new Set(history.diverged));

  // The commit's place among the versions changes with the refs, so both follow the graph.
  const changeToken = newest();
  watch([() => history.detail?.hash, () => repo.graph], async ([hash], [before]) => {
    const mine = changeToken.begin();
    if (hash !== before) history.change = null;
    // A stash is no change.
    if (!hash || !path() || repo.stashes.some((s) => s.hash === hash)) return;
    try {
      const found = await api.changeOf(path(), hash);
      if (mine()) history.change = found;
    } catch {
      if (mine()) history.change = null;
    }
  });
  const divergedToken = newest();
  watch([() => repo.graph, path], async ([graph, at], [, before]) => {
    const mine = divergedToken.begin();
    if (!graph || at !== before) history.diverged = [];
    if (!graph || !at) return;
    try {
      const found = await api.divergedChanges(at);
      if (mine()) history.diverged = found;
    } catch {
      if (mine()) history.diverged = [];
    }
  });

  /** The branches that have a version, as the branch list knows them. */
  const branchesOf = (v: ChangeVersion): Branch[] =>
    v.on.flatMap((ref) => repo.branchInfo?.branches.find((b) => b.fullRef === ref) ?? []);

  /** The requests of the branches that have any version of a change, so a rewritten commit keeps its request. */
  function requestsOf(versions: ChangeVersion[]) {
    const all = versions.flatMap(branchesOf).flatMap((b) => useForgeVM().requestOf(b) ?? []);
    return all.filter((r, i) => all.findIndex((x) => x.number === r.number) === i);
  }

  /** The version that is the change now: the checked-out branch's, else another local branch's. */
  function versionHere(versions: ChangeVersion[]): ChangeVersion | null {
    const head = `refs/heads/${repo.branchInfo?.head}`;
    return versions.find((v) => v.on.includes(head)) ?? versions.find((v) => v.on.some((r) => r.startsWith("refs/heads/"))) ?? null;
  }

  return reactive({
    current,
    isDiverged: (hash: string) => diverged.value.has(hash),
    history: (hash: string) => api.changeHistory(path(), hash),
    difference: (old: string, now: string) => api.versionDifference(path(), old, now),
    patch: (hash: string) => api.versionPatch(path(), hash),
    branchesOf,
    requestsOf,
    versionHere,
  });
}
