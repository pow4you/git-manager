import { defineStore } from "pinia";
import { ref } from "vue";

/** The folders collapsed in each file tree, per view and repository (e.g. `changes:<repo>`).
 * Plain state; the changes view-model (`tree`) reads and keeps them. */
export const useFileTreeStore = defineStore("fileTree", () => {
  const collapsed = ref(new Map<string, ReadonlySet<string>>());
  return { collapsed };
});
