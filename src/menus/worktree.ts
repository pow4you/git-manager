// The menu of a worktree in the sidebar.
import type { Worktree } from "@/gateway/worktrees";
import { t } from "@/i18n";
import { useMenuStore } from "@/stores/menu";
import { useWorktreesVM } from "@/viewmodels/worktrees";
import { ICONS } from "./icons";
import { copyMenu, copyOne, copySha } from "./copy";
import { openInItems } from "./openIn";
import type { MenuEntry } from "./types";
import { sub, tidy } from "./types";

export function worktreeItems(w: Worktree): MenuEntry[] {
  const worktrees = useWorktreesVM();
  const inGraph = worktrees.inGraph(w);
  const removeBlocked = w.main ? t("menus.worktree.isMain") : w.current ? t("menus.worktree.isOpen") : false;

  const missing: string | false = w.missing && t("menus.worktree.isMissing");
  return tidy([
    ...(w.current
      ? []
      : [
          {
            icon: ICONS.openWorktree,
            label: t("menus.worktree.open"),
            hint: t("menus.worktree.openHint"),
            disabled: missing,
            run: () => void worktrees.open(w),
          },
        ]),
    ...sub(
      ICONS.openIn,
      t("menus.openIn.title"),
      openInItems(
        { ide: () => worktrees.openInIde(w), terminal: () => worktrees.openInTerminal(w), folder: () => worktrees.openFolder(w) },
        missing,
      ),
    ),
    "separator",
    {
      icon: ICONS.showInGraph,
      label: t("menus.common.showInGraph"),
      disabled: inGraph ? false : t("menus.common.notInGraph"),
      run: () => worktrees.show(w),
    },
    ...copyMenu(copyOne(t("menus.copy.path"), w.path), copyOne(t("menus.copy.branch"), w.branch), copySha(w.head)),
    "separator",
    {
      icon: ICONS.delete,
      label: t(w.missing ? "menus.worktree.forget" : "menus.worktree.remove"),
      hint: t(w.missing ? "menus.worktree.forgetHint" : "menus.worktree.removeHint"),
      command: w.missing ? "git worktree prune" : `git worktree remove ${w.path}`,
      danger: true,
      disabled: removeBlocked,
      run: () => void worktrees.remove(w),
    },
  ]);
}

/** The same menu where only the folder is known: its row in the graph. */
export function openWorktreeRowMenu(path: string, x: number, y: number) {
  const w = useWorktreesVM().list.find((o) => o.path === path);
  if (w) openWorktreeMenu(w, x, y);
}

export function openWorktreeMenu(w: Worktree, x: number, y: number) {
  useMenuStore().open(x, y, w.name, worktreeItems(w));
}
