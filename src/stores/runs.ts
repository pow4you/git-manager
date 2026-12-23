import { defineStore } from "pinia";
import { ref } from "vue";
import type { BisectMarks } from "@/gateway/runs";

/** The bisect under way in each repository, by its path, so that closing the dialog keeps it.
 * Plain state, written by the runs view-model. */
export const useRunsStore = defineStore("runs", () => {
  const bisects = ref<Record<string, BisectMarks>>({});
  return { bisects };
});
