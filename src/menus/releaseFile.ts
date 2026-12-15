// The menu of a release's file in the Releases section.
import type { Release, ReleaseFile } from "@/api";
import { t } from "@/i18n";
import { useForgeWorkStore } from "@/stores/forgeWork";
import { useGithubStore } from "@/stores/github";
import { useMenuStore } from "@/stores/menu";
import { useOperationsStore } from "@/stores/operations";
import { ICONS } from "./icons";
import type { MenuEntry } from "./types";
import { tidy } from "./types";

export function releaseFileItems(r: Release, f: ReleaseFile): MenuEntry[] {
  const github = useGithubStore();
  const ops = useOperationsStore();
  return tidy([
    { icon: ICONS.download, label: t("forge.menu.download"), hint: t("forge.menu.downloadHint"), command: f.url, run: () => github.open(f.url) },
    {
      icon: ICONS.link,
      label: t("forge.menu.fileLink"),
      hint: t("forge.menu.fileCopyHint"),
      command: f.url,
      run: () => ops.copyText(f.url, t("menus.common.copied")),
    },
    ...(r.draft && r.id
      ? [
          "separator" as const,
          {
            icon: ICONS.delete,
            label: t("forge.menu.deleteFile"),
            hint: t("forge.menu.deleteFileHint"),
            danger: true,
            run: () => void useForgeWorkStore().deleteFile(r, f),
          },
        ]
      : []),
  ]);
}

export function openReleaseFileMenu(r: Release, f: ReleaseFile, x: number, y: number) {
  useMenuStore().open(x, y, f.name, releaseFileItems(r, f));
}
