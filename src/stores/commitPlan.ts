import { defineStore } from "pinia";
import { computed, ref } from "vue";
import type { CommitPlan } from "@/gateway/changes";
import { useChangesStore } from "./changes";
import { useRepoStore } from "./repo";

/**
 * Committing from the Changes view. Commit writes what is staged as one commit to the checked-out
 * branch. Split cuts the changes into several commits on their branches. Plain state and getters;
 * the changes view-model (`plan`) works the split out in the background, commits and splits.
 */
export const useCommitPlanStore = defineStore("commitPlan", () => {
  const changes = useChangesStore();
  const repo = useRepoStore();

  /** The branch commits go to: the checked-out one, or the one an operation is on. */
  const branch = computed(() => repo.branchInfo?.head ?? repo.op?.branch ?? null);
  /** A commit being split into parts. */
  const splitting = computed(() => repo.op?.split ?? null);

  const canCommit = computed(() => !changes.busy && changes.stagedCount > 0);
  const canSplit = computed(() => !changes.busy && repo.files.length > 0);

  /** What Suggest split would do with what is staged, worked out while Changes is open. */
  const splitPreview = ref<CommitPlan | null>(null);

  /** What the commit dialog asked about and was told is fine, until the app closes. */
  const fine = ref(new Set<string>());

  return { fine, branch, splitting, canCommit, canSplit, splitPreview };
});
