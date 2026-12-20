// The menu of a worktree in the sidebar.
import type { Worktree } from "@/gateway/worktrees";
import { t } from "@/i18n";
import { useMenuStore } from "@/stores/menu";
import { useOperationsStore } from "@/stores/operations";
import { useSettingsStore } from "@/stores/settings";
import { useWorktreesVM } from "@/viewmodels/worktrees";
import { ICONS } from "./icons";
import type { MenuEntry } from "./types";
import { tidy } from "./types";

export function worktreeItems(w: Worktree): MenuEntry[] {
  const worktrees = useWorktreesVM();
  const ops = useOperationsStore();
  const ide = useSettingsStore().ideName;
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
    {
      icon: ICONS.openInIde,
      label: t("menus.worktree.openInIde", { ide }),
      disabled: w.missing ? t("menus.worktree.isMissing") : false,
      run: () => void worktrees.openInIde(w),
    },
    {
      icon: ICONS.reveal,
      label: t("menus.worktree.reveal"),
      disabled: w.missing ? t("menus.worktree.isMissing") : false,
      run: () => worktrees.reveal(w),
    },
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
    {
      icon: ICONS.copyName,
      label: t("menus.worktree.copyPath"),
      command: w.path,
      run: () => ops.copyText(w.path, t("menus.worktree.path")),
    },
    w.branch
      ? {
          icon: ICONS.copyName,
          label: t("menus.branch.copyName"),
          command: w.branch,
          run: () => ops.copyText(w.branch!, t("menus.branch.name")),
        }
      : "separator",
    w.head
      ? {
          icon: ICONS.copySha,
          label: t("menus.commit.copySha"),
          command: w.head,
          run: () => ops.copyText(w.head!, t("menus.commit.hash")),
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

export function openWorktreeMenu(w: Worktree, x: number, y: number) {
  useMenuStore().open(x, y, w.name, worktreeItems(w));
}
