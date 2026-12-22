import { defineStore } from "pinia";
import { ref } from "vue";

/** The toolbar's repository picker: open or not, the search, the highlighted row. Plain state; the
 * repositories view-model (`picker`) builds the rows. */
export const useRepoPickerStore = defineStore("repoPicker", () => {
  const open = ref(false);
  const query = ref("");
  /** The path of the highlighted repository; null for the first. */
  const activePath = ref<string | null>(null);

  return { open, query, activePath };
});
