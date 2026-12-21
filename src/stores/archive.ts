import { defineStore } from "pinia";
import { ref } from "vue";
import type { Archived } from "@/gateway/undo";

/**
 * The Archive: deleted branches, dropped stashes and detached work, kept for the days Settings
 * says, ready to restore. Plain state; the undo view-model (`@/viewmodels/undo`) fills it.
 */
export const useArchiveStore = defineStore("archive", () => {
  const items = ref<Archived[]>([]);
  return { items };
});
