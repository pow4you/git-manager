import { defineStore } from "pinia";
import { ref, watch } from "vue";
import type { MenuEntry, MenuItem, MenuVariant } from "@/menus/types";
import { json, usePersisted } from "@/persisted";
import { useReposStore } from "./repos";
import { newest } from "@/newest";

export interface OpenMenu {
  x: number;
  y: number;
  title: string;
  items: MenuEntry[];
  /** As narrow as its labels allow, for a menu of a few short ones. */
  narrow?: boolean;
}

/** The one context menu that can be open, wherever it was opened from. */
export const useMenuStore = defineStore("menu", () => {
  const repos = useReposStore();
  const current = ref<OpenMenu | null>(null);
  /** The last variant used per item id, per repository path. */
  const lastVariant = usePersisted<Record<string, Record<string, string>>>("menu-variants", {}, json());
  /** Counts menu requests, so a slow one does not open after a newer one. */
  const token = newest();

  function open(x: number, y: number, title: string, items: MenuEntry[], narrow = false) {
    token.drop();
    current.value = { x, y, title, items, narrow };
  }

  /** Opens a menu whose items have to be loaded first; nothing opens if another was asked for meanwhile. */
  async function openAsync(x: number, y: number, load: () => Promise<{ title: string; items: MenuEntry[] } | null>) {
    const mine = token.begin();
    const m = await load();
    if (m && mine()) current.value = { x, y, ...m };
  }

  function close() {
    token.drop();
    current.value = null;
  }

  /** The variant the label runs: the last one used if it applies, else the first that does. */
  function defaultVariant(item: MenuItem): MenuVariant | undefined {
    const usable = (item.variants ?? []).filter((v) => !v.disabled);
    const last = item.id ? lastVariant.value[repos.current?.path ?? ""]?.[item.id] : undefined;
    return usable.find((v) => v.label === last) ?? usable.find((v) => v.preferred) ?? usable[0];
  }

  /** Runs a variant and makes it the item's default. */
  function runVariant(item: MenuItem, v: MenuVariant) {
    const path = repos.current?.path;
    if (item.id && path) lastVariant.value = { ...lastVariant.value, [path]: { ...lastVariant.value[path], [item.id]: v.label } };
    close();
    v.run();
  }

  // Another repository: a menu of the previous one does not stay open.
  watch(() => repos.current?.path, close);

  return { current, open, openAsync, close, defaultVariant, runVariant };
});
