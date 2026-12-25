// The sidebar's own menu (its "..." button, or right-click on a section header): which sections
// show, giving them their natural heights back, and the repository's health.
import { t } from "@/i18n";
import type { MessageKey } from "@/i18n";
import { useForgeVM } from "@/viewmodels/forge";
import { useDialogsStore } from "@/stores/dialogs";
import { useMenuStore } from "@/stores/menu";
import type { SectionId } from "@/stores/sidebarSections";
import { useSidebarSectionsStore } from "@/stores/sidebarSections";
import type { MenuEntry } from "./types";
import { ICONS } from "./icons";
import { sub, tidy } from "./types";

export const SECTION_TITLES: Record<SectionId, MessageKey> = {
  local: "sidebar.sections.local",
  remote: "sidebar.sections.remote",
  worktrees: "sidebar.sections.worktrees",
  stashes: "sidebar.sections.stashes",
  pulls: "sidebar.sections.pulls",
  pipelines: "sidebar.sections.pipelines",
  tags: "sidebar.sections.tags",
  releases: "sidebar.sections.releases",
  archive: "sidebar.sections.archive",
};

/** A section's name; requests are "Merge requests" on GitLab. */
export function sectionTitle(id: SectionId): string {
  if (id === "pulls" && useForgeVM().status?.repo?.kind === "gitlab") return t("sidebar.sections.merges");
  return t(SECTION_TITLES[id]);
}

export function sectionsItems(clicked?: SectionId): MenuEntry[] {
  const sections = useSidebarSectionsStore();
  const items: MenuEntry[] = [];
  if (clicked)
    items.push(
      {
        icon: ICONS.wholeHeight,
        label: t(sections.maximized === clicked ? "menus.sections.restore" : "menus.sections.maximize"),
        hint: t("menus.sections.maximizeHint"),
        run: () => sections.toggleMaximized(clicked),
      },
      {
        icon: ICONS.hide,
        label: t("menus.sections.hide", { section: sectionTitle(clicked) }),
        run: () => sections.setHidden(clicked, true),
      },
      "separator",
    );
  items.push(
    ...sub(
      ICONS.showMenu,
      t("menus.sections.shown"),
      sections.available.map((id) => ({
        label: sectionTitle(id),
        checked: !sections.isHidden(id),
        hint: t("menus.sections.showHint"),
        run: () => sections.setHidden(id, !sections.isHidden(id)),
      })),
    ),
  );
  items.push({
    icon: ICONS.resetHeights,
    label: t("menus.sections.resetHeights"),
    disabled: sections.hasHeights ? false : t("menus.sections.noHeights"),
    run: () => sections.resetHeights(),
  });
  items.push("separator", { icon: ICONS.health, label: t("menus.app.health"), run: () => useDialogsStore().open("health") });
  return tidy(items);
}

export function openSectionsMenu(x: number, y: number, clicked?: SectionId) {
  useMenuStore().open(x, y, t("menus.sections.title"), sectionsItems(clicked));
}
