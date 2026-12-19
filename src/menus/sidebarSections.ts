// The sidebar's own menu (its "..." button, or right-click on a section header): which sections
// show, and giving them their natural heights back.
import { t } from "@/i18n";
import type { MessageKey } from "@/i18n";
import { useForgeStore } from "@/stores/forge";
import { useMenuStore } from "@/stores/menu";
import type { SectionId } from "@/stores/sidebarSections";
import { useSidebarSectionsStore } from "@/stores/sidebarSections";
import type { MenuEntry } from "./types";
import { tidy } from "./types";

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
  if (id === "pulls" && useForgeStore().status?.repo?.kind === "gitlab") return t("sidebar.sections.merges");
  return t(SECTION_TITLES[id]);
}

export function sectionsItems(clicked?: SectionId): MenuEntry[] {
  const sections = useSidebarSectionsStore();
  const items: MenuEntry[] = [];
  if (clicked)
    items.push(
      {
        label: t(sections.maximized === clicked ? "menus.sections.restore" : "menus.sections.maximize"),
        hint: t("menus.sections.maximizeHint"),
        run: () => sections.toggleMaximized(clicked),
      },
      {
        label: t("menus.sections.hide", { section: sectionTitle(clicked) }),
        run: () => sections.setHidden(clicked, true),
      },
      "separator",
    );
  for (const id of sections.available)
    items.push({
      label: sectionTitle(id),
      checked: !sections.isHidden(id),
      hint: t("menus.sections.showHint"),
      run: () => sections.setHidden(id, !sections.isHidden(id)),
    });
  items.push("separator", {
    label: t("menus.sections.resetHeights"),
    disabled: sections.hasHeights ? false : t("menus.sections.noHeights"),
    run: () => sections.resetHeights(),
  });
  return tidy(items);
}

export function openSectionsMenu(x: number, y: number, clicked?: SectionId) {
  useMenuStore().open(x, y, t("menus.sections.title"), sectionsItems(clicked));
}
