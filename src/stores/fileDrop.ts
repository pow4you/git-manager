import { defineStore } from "pinia";
import { computed, ref, shallowRef } from "vue";
import { useDialogsStore } from "./dialogs";

/** An open dialog that takes the files dropped on the window. */
interface Taker {
  /** The dialog's request id. */
  dialog: number;
  add: (paths: string[]) => void;
}

/**
 * Files and folders dragged over the window, and who gets them: the dialog on top when it takes
 * files, else nobody while a dialog is open, else the repository list (folders).
 */
export const useFileDropStore = defineStore("fileDrop", () => {
  const dialogs = useDialogsStore();
  /** Something is being dragged over the window. */
  const over = ref(false);
  const takers = shallowRef<Taker[]>([]);

  /** The dialog on top, when it takes files. */
  const taker = computed(() => takers.value.find((x) => x.dialog === dialogs.stack[dialogs.stack.length - 1]?.id) ?? null);
  /** Dropping a folder adds it as a repository. */
  const forRepositories = computed(() => !dialogs.isOpen);

  /** The dialog takes files from now on; answers the function that ends it. */
  function take(dialog: number, add: (paths: string[]) => void) {
    const mine = { dialog, add };
    takers.value = [...takers.value, mine];
    return () => {
      takers.value = takers.value.filter((x) => x !== mine);
    };
  }

  return { over, taker, forRepositories, take };
});
