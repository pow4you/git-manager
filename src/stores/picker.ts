import { defineStore } from "pinia";
import { computed, ref } from "vue";
import type { Branch, Tag } from "@/gateway/branches";
import type { AppAction } from "@/menus/app";
import { usePersisted } from "@/persisted";

/** One line of the branch picker. */
export type PickerRow =
  | { kind: "group"; key: string; label: string; count: number; open: boolean }
  | { kind: "action"; key: string; action: AppAction; positions: readonly number[] }
  /** `text` is what is shown; its first `dim` letters (the folder, while searching) are muted. */
  | { kind: "branch"; key: string; b: Branch; text: string; dim: number; depth: number; positions: readonly number[] }
  | { kind: "folder"; key: string; label: string; path: string; depth: number; count: number; open: boolean }
  | { kind: "tag"; key: string; tag: Tag; positions: readonly number[] };

export interface PickerOptions {
  /** Names with `/` as folders that fold; otherwise one flat list. */
  folders: boolean;
  recent: boolean;
  tags: boolean;
}

/** The toolbar branch picker (Ctrl+B): open or not, the query, the highlighted row, its options
 * and folds. Plain state; the branches view-model (`picker`) builds the rows and runs a pick. */
export const usePickerStore = defineStore("picker", () => {
  const open = ref(false);
  const query = ref("");
  /** The key of the highlighted row; null for the first. */
  const activeKey = ref<string | null>(null);

  const options = usePersisted<PickerOptions>("picker-options", { folders: true, recent: true, tags: true });
  /** Folded groups and folders. Tags start folded: a repository can have hundreds. */
  const foldedList = usePersisted<string[]>("picker-folded", ["group:tags"]);
  const folded = computed(() => new Set(foldedList.value));

  return { open, query, activeKey, options, foldedList, folded };
});
