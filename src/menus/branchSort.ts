// The sort menu of the branch lists: recently used, recently committed or by name.
import type { SortMode } from "@/branchOrder";
import { SORT_MODES } from "@/branchOrder";
import type { MessageKey } from "@/i18n";
import { t } from "@/i18n";
import { useBranchesStore } from "@/stores/branches";
import { useMenuStore } from "@/stores/menu";
import type { MenuEntry } from "./types";

const LABELS: Record<SortMode, MessageKey> = {
  recent: "sidebar.sort.recent",
  committed: "sidebar.sort.committed",
  name: "sidebar.sort.name",
};

export function branchSortItems(): MenuEntry[] {
  const branches = useBranchesStore();
  return SORT_MODES.map((mode) => ({
    label: t(LABELS[mode]),
    checked: branches.sortMode === mode,
    run: () => (branches.sortMode = mode),
  }));
}

export function openBranchSortMenu(x: number, y: number) {
  useMenuStore().open(x, y, t("sidebar.sort.title"), branchSortItems());
}
