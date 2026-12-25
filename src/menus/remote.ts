// The menu of a remote's name in the Remote section.
import type { Remote } from "@/gateway/remotes";
import { t } from "@/i18n";
import { useForgeVM } from "@/viewmodels/forge";
import { useMenuStore } from "@/stores/menu";
import { useNoticesStore } from "@/stores/notices";
import { useTagsVM } from "@/viewmodels/tags";
import { copyMenu, copyOne, openOnForge } from "./copy";
import { ICONS } from "./icons";
import type { MenuEntry } from "./types";
import { tidy } from "./types";
import { useRemotesVM } from "@/viewmodels/remotes";
import { useRewriteVM } from "@/viewmodels/rewrite";

export function remoteItems(r: Remote): MenuEntry[] {
  const remote = r.name;
  const tags = useTagsVM();
  const remotes = useRemotesVM();
  const gh = useForgeVM().status?.repo ?? null;
  const url = gh?.remote === remote ? gh.webUrl : null;
  const blocked = useRewriteVM().busy ? t("menus.blocked") : false;
  return tidy([
    {
      icon: ICONS.push,
      label: t("menus.remote.pushTags"),
      hint: t("menus.remote.pushTagsHint", { remote }),
      command: `git push ${remote} --tags`,
      run: () => tags.pushAll(remote),
    },
    {
      icon: ICONS.mainRemote,
      label: t("menus.remote.useAsMain"),
      hint: t("menus.remote.useAsMainHint"),
      command: `git config checkout.defaultRemote ${remote}`,
      disabled: r.main ? t("menus.remote.isMain", { remote }) : blocked,
      run: () => void remotes.useAsMain(r),
    },
    "separator",
    ...openOnForge(url),
    ...copyMenu(copyOne(t("menus.copy.remote"), remote), copyOne(t("menus.copy.url"), r.url, ICONS.link)),
    "separator",
    {
      icon: ICONS.delete,
      label: t("menus.remote.remove"),
      hint: t("menus.remote.removeHint"),
      command: `git remote remove ${remote}`,
      danger: true,
      disabled: blocked,
      run: () => void remotes.remove(r),
    },
  ]);
}

/** Asks for the remote first: its address and what follows it are not kept. */
export function openRemoteMenu(remote: string, x: number, y: number) {
  void useMenuStore().openAsync(x, y, async () => {
    try {
      const r = (await useRemotesVM().list()).find((o) => o.name === remote);
      return r ? { title: remote, items: remoteItems(r) } : null;
    } catch (e) {
      useNoticesStore().fail(e);
      return null;
    }
  });
}
