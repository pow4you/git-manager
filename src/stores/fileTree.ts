import { defineStore } from "pinia";
import { ref } from "vue";
import { readStored, writeStored } from "@/persisted";

const NONE: ReadonlySet<string> = new Set();

/** The folders collapsed in each file tree, kept per view and repository (e.g. `changes:<repo>`). */
export const useFileTreeStore = defineStore("fileTree", () => {
  const collapsed = ref(new Map<string, ReadonlySet<string>>());

  /** Reads a tree's collapsed folders from storage, once. */
  function load(key: string) {
    if (collapsed.value.has(key)) return;
    const saved = readStored<unknown>(`tree:${key}`, []);
    collapsed.value.set(key, new Set(Array.isArray(saved) ? (saved as string[]) : []));
  }

  const of = (key: string): ReadonlySet<string> => collapsed.value.get(key) ?? NONE;

  function toggle(key: string, folder: string) {
    const next = new Set(of(key));
    if (next.has(folder)) next.delete(folder);
    else next.add(folder);
    collapsed.value.set(key, next);
    writeStored(`tree:${key}`, [...next]);
  }

  return { load, of, toggle };
});
