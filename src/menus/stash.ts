// The menu of a stash, in the sidebar and on its row in the graph.
import type { Stash } from "@/api";
import { t } from "@/i18n";
import { useMenuStore } from "@/stores/menu";
import { useOperationsStore } from "@/stores/operations";
import { useRepoStore } from "@/stores/repo";
import type { MenuEntry } from "./types";

export function stashItems(s: Stash): MenuEntry[] {
  const ops = useOperationsStore();
  const blocked = useRepoStore().opBlocked ? t("menus.stash.blocked") : false;
  return [
    {
      label: t("menus.stash.apply"),
      command: t("menus.stash.applyCmd", { name: s.name }),
      disabled: blocked,
      run: () => ops.applyStash(s, false),
    },
    {
      label: t("menus.stash.pop"),
      command: t("menus.stash.popCmd", { name: s.name }),
      disabled: blocked,
      run: () => ops.applyStash(s, true),
    },
    "separator",
    { label: t("menus.stash.drop"), command: `git stash drop ${s.name}`, danger: true, run: () => void ops.dropStash(s) },
  ];
}

export function openStashMenu(s: Stash, x: number, y: number) {
  useMenuStore().open(x, y, s.message, stashItems(s));
}
