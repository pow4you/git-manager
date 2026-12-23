import { defineStore } from "pinia";
import { ref } from "vue";
import type { CommitCheck } from "@/gateway/runs";
import type { StackFit } from "@/gateway/stacks";

/** What is known about the open repository's stacks. Plain state, written by the stacks
 * view-model. */
export const useStacksStore = defineStore("stacks", () => {
  /** How each branch would come out of a rebase, by name. */
  const fits = ref<Record<string, StackFit>>({});
  /** The newest result of each checked commit, by hash. */
  const checks = ref<Record<string, CommitCheck>>({});
  /** Unchecked commits of stacks that have a checked one. */
  const untested = ref(new Set<string>());

  return { fits, checks, untested };
});
