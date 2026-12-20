// The menu of a stash, in the sidebar and on its row in the graph.
import type { Stash } from "@/api";
import { t } from "@/i18n";
import { useMenuStore } from "@/stores/menu";
import { useOperationsStore } from "@/stores/operations";
import { copyShaItem } from "./commit";
import { ICONS } from "./icons";
import type { MenuEntry } from "./types";
import { useRewriteVM } from "@/viewmodels/rewrite";
import { useSyncVM } from "@/viewmodels/sync";

export function stashItems(s: Stash): MenuEntry[] {
  const ops = useOperationsStore();
  const blocked = useRewriteVM().opBlocked ? t("menus.stash.blocked") : false;
  return [
    {
      icon: ICONS.apply,
      label: t("menus.stash.apply"),
      hint: t("menus.stash.applyHint"),
      command: t("menus.stash.applyCmd", { name: s.name }),
      disabled: blocked,
      run: () => useSyncVM().applyStash(s, false),
    },
    {
      icon: ICONS.pop,
      label: t("menus.stash.pop"),
      hint: t("menus.stash.popHint"),
      command: t("menus.stash.popCmd", { name: s.name }),
      disabled: blocked,
      run: () => useSyncVM().applyStash(s, true),
    },
    "separator",
    {
      icon: ICONS.delete,
      label: t("menus.stash.delete"),
      hint: t("menus.stash.dropHint"),
      command: `git stash drop ${s.name}`,
      danger: true,
      run: () => void useSyncVM().dropStash(s),
    },
    "separator",
    copyShaItem(s.hash),
    {
      icon: ICONS.copyMessage,
      label: t("menus.commit.copyMessage"),
      hint: t("menus.commit.copyMessageHint"),
      command: s.message,
      run: () => ops.copyText(s.message, t("menus.commit.message")),
    },
  ];
}

export function openStashMenu(s: Stash, x: number, y: number) {
  useMenuStore().open(x, y, s.message, stashItems(s));
}
