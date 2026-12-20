// View-model: rewrite: the operation in progress (rebase, merge, cherry-pick, revert, a split) and
// the actions that rewrite commits. Started early with reading the operation's state, which sync's
// reload needs; the rest of the group moves here with its step.
import { defineStore } from "pinia";
import { computed } from "vue";
import type { OperationState } from "@/gateway/rewrite";
import { rewriteApi } from "@/gateway/rewrite";
import { useRepoStore } from "@/stores/repo";

export const useRewriteVM = defineStore("rewriteVM", () => {
  const repo = useRepoStore();

  const op = computed(() => repo.op);
  const opBlocked = computed(() => repo.opBlocked);
  const ownCommits = computed(() => repo.ownCommits);

  /** The operation in progress, as git says it now (for a reload, which applies it). */
  const loadOperationState = (path: string) => rewriteApi.operationState(path);

  function applyOperation(state: OperationState | null) {
    repo.op = state;
  }

  return { op, opBlocked, ownCommits, loadOperationState, applyOperation };
});
