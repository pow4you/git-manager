import { defineStore } from "pinia";
import { ref } from "vue";
import type { Progress } from "@/progress";

/** The work the user waits for: one at a time, the latest. */
export const useWorkStore = defineStore("work", () => {
  const now = ref<Progress | null>(null);
  /** A dialog shows its bar, so the one under the toolbar does not. */
  const inDialog = ref(false);
  return { now, inDialog };
});
