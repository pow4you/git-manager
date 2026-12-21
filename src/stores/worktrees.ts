import { defineStore } from "pinia";
import { computed, ref } from "vue";
import type { Worktree } from "@/gateway/worktrees";

/**
 * The worktrees of the open repository. Plain state and what follows from it; the worktrees
 * view-model (`@/viewmodels/worktrees`) fills it.
 */
export const useWorktreesStore = defineStore("worktrees", () => {
  const list = ref<Worktree[]>([]);

  /** Only the main folder: the section says how to make one. */
  const onlyMain = computed(() => list.value.length <= 1);

  /** Branch name to the other worktree that has it checked out. */
  const byBranch = computed(() => {
    const map = new Map<string, Worktree>();
    for (const w of list.value) if (w.branch && !w.current) map.set(w.branch, w);
    return map;
  });

  return { list, onlyMain, byBranch };
});
