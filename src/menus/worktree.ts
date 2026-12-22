// The menu of a worktree in the sidebar.
import type { Worktree } from "@/gateway/worktrees";
import { t } from "@/i18n";
import { useMenuStore } from "@/stores/menu";
import { useWorktreesVM } from "@/viewmodels/worktrees";
import { ICONS } from "./icons";
import { copyPathItem, openInItems } from "./openIn";
import type { MenuEntry } from "./types";
import { tidy } from "./types";
import { useAppVM } from "@/viewmodels/app";

export function worktreeItems(w: Worktree): MenuEntry[] {
  const worktrees = useWorktreesVM();
  const inGraph = worktrees.inGraph(w);
  const removeBlocked = w.main ? t("menus.worktree.isMain") : w.current ? t("menus.worktree.isOpen") : false;

  return tidy([
    {
      icon: ICONS.openWorktree,
      label: t("menus.worktree.open"),
      hint: t("menus.worktree.openHint"),
      disabled: w.current ? t("menus.worktree.isOpen") : w.missing ? t("menus.worktree.isMissing") : false,
      run: () => void worktrees.open(w),
    },
    ...openInItems(
      { ide: () => worktrees.openInIde(w), terminal: () => worktrees.openInTerminal(w), folder: () => worktrees.openFolder(w) },
      w.missing && t("menus.worktree.isMissing"),
    ),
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
    "separator",
    copyPathItem(w.path),
    w.branch
      ? {
          icon: ICONS.copyName,
          label: t("menus.branch.copyName"),
          command: w.branch,
          run: () => useAppVM().copyText(w.branch!, t("menus.branch.name")),
        }
      : "separator",
    w.head
      ? {
          icon: ICONS.copySha,
          label: t("menus.commit.copySha"),
          command: w.head,
          run: () => useAppVM().copyText(w.head!, t("menus.commit.hash")),
        }
      : "separator",
    "separator",
    {
      icon: ICONS.showInGraph,
      label: t("menus.common.showInGraph"),
      disabled: inGraph ? false : t("menus.common.notInGraph"),
      run: () => worktrees.show(w),
    },
  ]);
}

/** The same menu on the row another worktree has in the graph. */
export function openWorktreeRowMenu(path: string, x: number, y: number) {
  const w = useWorktreesVM().list.find((o) => o.path === path);
  if (w) openWorktreeMenu(w, x, y);
}

export function openWorktreeMenu(w: Worktree, x: number, y: number) {
  useMenuStore().open(x, y, w.name, worktreeItems(w));
}
