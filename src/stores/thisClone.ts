import { defineStore } from "pinia";
import { computed, ref } from "vue";
import type { CloneState } from "@/gateway/repositories";

/**
 * What the open repository holds less of than the whole repository (a shallow, partial,
 * single-branch or sparse clone), for the This clone part of the sidebar. Plain state; the
 * repositories view-model reads it again after every look at the repository.
 */
export const useThisCloneStore = defineStore("thisClone", () => {
  const state = ref<CloneState | null>(null);

  /** Whether the clone holds less than the whole repository. */
  const partial = computed(() => {
    const s = state.value;
    return !!s && !!(s.shallowSince || s.filter || s.singleBranch || s.folders);
  });

  return { state, partial };
});
