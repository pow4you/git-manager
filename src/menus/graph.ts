// What the graph shows: its menu on the column titles, its items in search, the item that hides a branch,
// and the menu of the hidden ones.
import type { Branch } from "@/api";
import { t } from "@/i18n";
import { useMenuStore } from "@/stores/menu";
import { useHistoryVM } from "@/viewmodels/history";
import { ICONS } from "./icons";
import type { MenuEntry, MenuItem } from "./types";

/** Fold every merge of the graph, or unfold them all. */
function foldItems(): MenuEntry[] {
  const history = useHistoryVM();
  const rows = history.graph?.rows ?? [];
  const items: MenuEntry[] = [];
  if (rows.some((r) => r.parents.length > 1 && !r.stash && r.folded === null))
    items.push({ icon: ICONS.foldAll, label: t("menus.commit.foldAll"), hint: t("menus.commit.foldAllHint"), run: () => history.foldAll(true) });
  if (history.folded.size)
    items.push({ icon: ICONS.unfoldAll, label: t("menus.commit.unfoldAll"), hint: t("menus.commit.unfoldAllHint"), run: () => history.foldAll(false) });
  return items;
}

/** Everything about what the graph shows. */
export function graphItems(): MenuEntry[] {
  const scope = useHistoryVM().scope;
  const items: MenuEntry[] = [
    scope.only
      ? { icon: ICONS.show, label: t("menus.graph.allBranches"), run: () => void scope.setOnly(false) }
      : { icon: ICONS.onlyThisBranch, label: t("menus.graph.only"), hint: t("menus.graph.onlyHint"), run: () => void scope.setOnly(true) },
  ];
  if (scope.hidden.length) items.push({ icon: ICONS.show, label: t("menus.graph.showHidden"), run: () => void scope.showAll() });
  return [...items, ...foldItems()];
}

/** Hide a branch from the graph, or show it again. */
export function hideItem(b: Branch): MenuItem {
  const scope = useHistoryVM().scope;
  if (scope.isHidden(b)) return { icon: ICONS.show, label: t("menus.graph.show"), run: () => void scope.showBranch(b) };
  return {
    icon: ICONS.hide,
    label: t("menus.graph.hide"),
    hint: t("menus.graph.hideHint"),
    disabled: b.isHead ? t("menus.graph.headShows") : false,
    run: () => void scope.hide(b),
  };
}

/** The hidden branches, each to show again. */
export function openHiddenMenu(x: number, y: number) {
  const scope = useHistoryVM().scope;
  useMenuStore().open(x, y, t("menus.graph.hiddenTitle"), [
    ...scope.hidden.map((h) => ({ icon: ICONS.show, label: h.name, hint: t("menus.graph.show"), run: () => void scope.show(h.refs) })),
    "separator",
    { icon: ICONS.show, label: t("menus.graph.showHidden"), run: () => void scope.showAll() },
  ]);
}

/** What the graph shows, from its column titles. */
export function openGraphMenu(x: number, y: number) {
  useMenuStore().open(x, y, t("menus.graph.title"), graphItems());
}
