import { defineStore } from "pinia";
import { computed } from "vue";
import type { Branch } from "@/api";
import type { Favourites, SortMode } from "@/branchOrder";
import {
  NO_FAVOURITES,
  SORT_MODES,
  branchComparator,
  isFavourite as favouriteIn,
  recentBranches,
} from "@/branchOrder";
import { oneOf, usePersisted } from "@/persisted";
import { useRepoStore } from "./repo";
import { useReposStore } from "./repos";

/** Favourite branches, the sort order and the recently used branches, for the picker and the
 * sidebar. Plain state and getters; the branches view-model stars and unstars. */
export const useBranchesStore = defineStore("branches", () => {
  const repo = useRepoStore();
  const repos = useReposStore();

  const sortMode = usePersisted<SortMode>("branch-sort", "recent", oneOf(SORT_MODES));

  /** Per repository path: the changes from the default favourites. */
  const favouritesByRepo = usePersisted<Record<string, Favourites>>("favourite-branches", {});
  const favourites = computed(() => (repos.current && favouritesByRepo.value[repos.current.path]) || NO_FAVOURITES);

  function isFavourite(b: Branch): boolean {
    const info = repo.branchInfo;
    return !!info && favouriteIn(b, info, favourites.value);
  }

  /** Favourites first, then by the sort mode. */
  const compare = computed(() => branchComparator(sortMode.value, isFavourite, repo.branchInfo?.recent ?? []));

  /** The checked-out branch and the last ones checked out, five in all. */
  const recent = computed(() => (repo.branchInfo ? recentBranches(repo.branchInfo) : []));

  return { sortMode, favouritesByRepo, favourites, isFavourite, compare, recent };
});
