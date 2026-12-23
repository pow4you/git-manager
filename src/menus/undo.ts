// The menu of the toolbar's Undo and Redo buttons: both, and the timeline they walk.
import { History, Redo2, Undo2 } from "@lucide/vue";
import { t } from "@/i18n";
import { useDialogsStore } from "@/stores/dialogs";
import { useMenuStore } from "@/stores/menu";
import { useRewriteVM } from "@/viewmodels/rewrite";
import { useUndoVM } from "@/viewmodels/undo";
import type { MenuEntry } from "./types";

export function undoItems(): MenuEntry[] {
  const vm = useUndoVM();
  const busy = useRewriteVM().busy && t("menus.blocked");
  return [
    {
      icon: Undo2,
      label: t("toolbar.undo"),
      hint: vm.undoWhat ? t("menus.app.undo", { what: vm.undoWhat }) : undefined,
      disabled: busy || (!vm.undoWhat && t("menus.app.nothingToUndo")),
      run: () => void vm.undo(),
    },
    {
      icon: Redo2,
      label: t("toolbar.redo"),
      hint: vm.redoWhat ? t("menus.app.redo", { what: vm.redoWhat }) : undefined,
      disabled: busy || (!vm.redoWhat && t("menus.app.nothingToRedo")),
      run: () => void vm.redo(),
    },
    "separator",
    { icon: History, label: t("menus.app.openTimeline"), run: () => useDialogsStore().open("timeline") },
  ];
}

export const openUndoMenu = (x: number, y: number) => useMenuStore().open(x, y, t("menus.app.timeline"), undoItems(), true);
