// "Open in" an IDE, a terminal or the file manager: its items, for any menu that has them, and
// the menus of the toolbar's button and of a file in a file tree.
import type { TreeFile } from "@/fileTree";
import { t } from "@/i18n";
import { pathIn } from "@/paths";
import { useMenuStore } from "@/stores/menu";
import { useAppVM } from "@/viewmodels/app";
import { useChangesVM } from "@/viewmodels/changes";
import { useRewriteVM } from "@/viewmodels/rewrite";
import { useRepositoriesVM } from "@/viewmodels/repositories";
import { ICONS } from "./icons";
import type { MenuEntry, MenuItem } from "./types";

/** What the items run. A view-model with its own kind of thing (a worktree) passes its own. */
export interface OpenIn {
  ide: () => unknown;
  terminal: () => unknown;
  folder: () => unknown;
}

/** The three items; `disabled` is why none of them applies (the file was deleted). */
export function openInItems(open: OpenIn, disabled: string | false = false): MenuItem[] {
  return [
    { icon: ICONS.openInIde, label: t("menus.openIn.ide", { ide: useAppVM().ideName }), disabled, run: () => void open.ide() },
    { icon: ICONS.openInTerminal, label: t("menus.openIn.terminal"), disabled, run: () => void open.terminal() },
    { icon: ICONS.openFolder, label: t("menus.openIn.folder"), disabled, run: () => void open.folder() },
  ];
}

function copyPathItem(path: string): MenuItem {
  return {
    icon: ICONS.copyName,
    label: t("menus.openIn.copyPath"),
    command: path,
    run: () => useAppVM().copyText(path, t("menus.openIn.path")),
  };
}

function pathItems(path: string, disabled: string | false = false): MenuEntry[] {
  const app = useAppVM();
  const open = { ide: () => app.openInIde(path), terminal: () => app.openInTerminal(path), folder: () => app.openFolder(path) };
  return [...openInItems(open, disabled), "separator", copyPathItem(path)];
}

/** The open repository's folder, from the toolbar. */
export function openRepoOpenInMenu(x: number, y: number) {
  const repo = useRepositoriesVM().current;
  if (repo) useMenuStore().open(x, y, repo.name, pathItems(repo.path));
}

/** A file's items: a binary one opens in its own application or shows in its folder first, a text file in the IDE. */
function fileItems(path: string, binary: boolean, disabled: string | false): MenuEntry[] {
  const [ide, terminal, folder, ...rest] = pathItems(path, disabled);
  const application: MenuItem = { icon: ICONS.openFile, label: t("menus.openIn.application"), disabled, run: () => void useAppVM().openFile(path) };
  return binary ? [application, folder, ide, terminal, ...rest] : [ide, application, terminal, folder, ...rest];
}

/** A file of the open repository: a commit's, or one of the changes, which can be discarded. */
export function openFileMenu(file: Pick<TreeFile, "path" | "status" | "lines" | "noOpen" | "check">, x: number, y: number) {
  const repo = useRepositoriesVM().current;
  if (!repo) return;
  const deleted = file.noOpen || file.status === "D" ? t("files.deleted") : false;
  const items = fileItems(pathIn(repo.path, file.path), !!file.lines?.binary, deleted);
  // Only files of the work tree can be staged; a commit's files have nothing to discard.
  if (file.check !== undefined)
    items.push("separator", {
      icon: ICONS.discard,
      label: t("menus.openIn.discard"),
      hint: t("menus.openIn.discardHint"),
      danger: true,
      disabled: useRewriteVM().opBlocked ? t("menus.blocked") : false,
      run: () => useChangesVM().askDiscard([file.path]),
    });
  useMenuStore().open(x, y, file.path.split("/").pop() ?? file.path, items);
}
