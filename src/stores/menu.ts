import { defineStore } from "pinia";
import { ref, watch } from "vue";
import type { MenuEntry } from "@/menus/types";
import { useReposStore } from "./repos";

export interface OpenMenu {
  x: number;
  y: number;
  title: string;
  items: MenuEntry[];
}

/** The one context menu that can be open, wherever it was opened from. */
export const useMenuStore = defineStore("menu", () => {
  const current = ref<OpenMenu | null>(null);
  /** Counts menu requests, so a slow one does not open after a newer one. */
  let token = 0;

  function open(x: number, y: number, title: string, items: MenuEntry[]) {
    token++;
    current.value = { x, y, title, items };
  }

  /** Opens a menu whose items have to be loaded first; nothing opens if another was asked for meanwhile. */
  async function openAsync(x: number, y: number, load: () => Promise<{ title: string; items: MenuEntry[] } | null>) {
    const mine = ++token;
    const m = await load();
    if (m && mine === token) current.value = { x, y, ...m };
  }

  function close() {
    token++;
    current.value = null;
  }

  // Another repository: a menu of the previous one does not stay open.
  watch(() => useReposStore().current?.path, close);

  return { current, open, openAsync, close };
});
