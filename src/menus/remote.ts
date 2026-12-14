// The menu of a remote's name in the Remote section.
import { t } from "@/i18n";
import { useGithubStore } from "@/stores/github";
import { useMenuStore } from "@/stores/menu";
import { useOperationsStore } from "@/stores/operations";
import { useTagsStore } from "@/stores/tags";
import { linkItem } from "./commit";
import { ICONS } from "./icons";
import type { MenuEntry } from "./types";
import { tidy } from "./types";

export function remoteItems(remote: string): MenuEntry[] {
  const ops = useOperationsStore();
  const tags = useTagsStore();
  const gh = useGithubStore().status?.repo ?? null;
  return tidy([
    {
      icon: ICONS.push,
      label: t("menus.remote.pushTags"),
      hint: t("menus.remote.pushTagsHint", { remote }),
      command: `git push ${remote} --tags`,
      run: () => tags.pushAll(remote),
    },
    "separator",
    {
      icon: ICONS.copyName,
      label: t("menus.remote.copyName"),
      command: remote,
      run: () => ops.copyText(remote, t("menus.remote.name")),
    },
    gh && gh.remote === remote
      ? linkItem(t("menus.remote.link"), gh.webUrl, { copy: t("menus.remote.copyLinkHint"), open: t("menus.remote.openHint") })
      : "separator",
  ]);
}

export function openRemoteMenu(remote: string, x: number, y: number) {
  useMenuStore().open(x, y, remote, remoteItems(remote));
}
