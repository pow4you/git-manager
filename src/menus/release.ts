// The menu of a release in the Releases section.
import type { Release } from "@/api";
import { t } from "@/i18n";
import { useForgeWorkStore } from "@/stores/forgeWork";
import { useHistoryStore } from "@/stores/history";
import { useMenuStore } from "@/stores/menu";
import { useOperationsStore } from "@/stores/operations";
import { useRepoStore } from "@/stores/repo";
import { useTagsStore } from "@/stores/tags";
import { linkItem } from "./commit";
import { ICONS } from "./icons";
import type { MenuEntry } from "./types";
import { tidy } from "./types";

export function releaseItems(r: Release): MenuEntry[] {
  const work = useForgeWorkStore();
  const ops = useOperationsStore();
  const repo = useRepoStore();
  const hash = useTagsStore().rows.find((x) => x.name === r.tag)?.hash ?? null;
  const inGraph = !!hash && !!repo.graph?.rows.some((x) => x.hash === hash);
  return tidy([
    ...(r.draft
      ? [
          { icon: ICONS.publish, label: t("forge.menu.publish"), hint: t("forge.menu.publishHint"), run: () => void work.publish(r) },
          ...(r.id
            ? [{ icon: ICONS.attach, label: t("forge.menu.attachFiles"), hint: t("forge.menu.attachFilesHint"), run: () => work.attachFiles(r) }]
            : []),
          "separator" as const,
        ]
      : []),
    linkItem(t("forge.menu.releaseLink"), r.url, { copy: t("forge.menu.releaseCopyHint"), open: t("forge.menu.releaseOpenHint") }),
    {
      icon: ICONS.copyName,
      label: t("menus.tag.copyName"),
      command: r.tag,
      run: () => ops.copyText(r.tag, t("menus.tag.name")),
    },
    "separator",
    {
      icon: ICONS.showInGraph,
      label: t("forge.menu.showTag"),
      disabled: inGraph ? false : t("menus.common.notInGraph"),
      run: () => hash && useHistoryStore().selectAndReveal(hash),
    },
    ...(r.draft && r.id
      ? [
          "separator" as const,
          {
            icon: ICONS.delete,
            label: t("forge.menu.deleteDraft"),
            hint: t("forge.menu.deleteDraftHint"),
            danger: true,
            run: () => void work.deleteDraft(r),
          },
        ]
      : []),
  ]);
}

export function openReleaseMenu(r: Release, x: number, y: number) {
  useMenuStore().open(x, y, r.name, releaseItems(r));
}
