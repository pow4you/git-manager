// The menu of a release in the Releases section.
import type { Release } from "@/api";
import { t } from "@/i18n";
import { useForgeVM } from "@/viewmodels/forge";
import { useMenuStore } from "@/stores/menu";
import { useTagsVM } from "@/viewmodels/tags";
import { copyLink, copyMenu, copyOne, openOnForge } from "./copy";
import { ICONS } from "./icons";
import type { MenuEntry } from "./types";
import { tidy } from "./types";
import { useHistoryVM } from "@/viewmodels/history";

export function releaseItems(r: Release): MenuEntry[] {
  const forge = useForgeVM();
  const hash = useTagsVM().rows.find((x) => x.name === r.tag)?.hash ?? null;
  const inGraph = !!hash && !!useHistoryVM().graph?.rows.some((x) => x.hash === hash);
  const editNotes = { icon: ICONS.editNotes, label: t("forge.menu.editNotes"), hint: t("forge.menu.editNotesHint"), run: () => forge.editNotes(r) };
  return tidy([
    ...(r.draft
      ? [
          { icon: ICONS.publish, label: t("forge.menu.publish"), hint: t("forge.menu.publishHint"), run: () => void forge.publish(r) },
          editNotes,
          ...(r.id
            ? [{ icon: ICONS.attach, label: t("forge.menu.attachFiles"), hint: t("forge.menu.attachFilesHint"), run: () => forge.attachFiles(r) }]
            : []),
          "separator" as const,
        ]
      : [editNotes, "separator" as const]),
    ...openOnForge(r.url),
    {
      icon: ICONS.showInGraph,
      label: t("forge.menu.showTag"),
      disabled: inGraph ? false : t("menus.common.notInGraph"),
      run: () => hash && useHistoryVM().selectAndReveal(hash),
    },
    ...copyMenu(copyLink(r.url), copyOne(t("menus.copy.tag"), r.tag)),
    ...(r.draft && r.id
      ? [
          "separator" as const,
          {
            icon: ICONS.delete,
            label: t("forge.menu.deleteDraft"),
            hint: t("forge.menu.deleteDraftHint"),
            danger: true,
            run: () => void forge.deleteDraft(r),
          },
        ]
      : []),
  ]);
}

export function openReleaseMenu(r: Release, x: number, y: number) {
  useMenuStore().open(x, y, r.name, releaseItems(r));
}
