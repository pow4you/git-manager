// "Copy ›", the same in every menu: what there is to copy of the thing, one item each.
import { shortSha } from "@/format";
import { t } from "@/i18n";
import { useAppVM } from "@/viewmodels/app";
import { useForgeVM } from "@/viewmodels/forge";
import { ICONS } from "./icons";
import type { MenuEntry, MenuItem } from "./types";
import { sub } from "./types";

/** `what` names it in the menu ("Branch name") and in the notice after copying. */
export function copyOne(what: string, text: string | null | undefined, icon = ICONS.copyName): MenuItem[] {
  return text ? [{ icon, label: what, command: text.split("\n")[0], run: () => void useAppVM().copyText(text, what) }] : [];
}

export const copySha = (hash: string | null | undefined): MenuItem[] =>
  hash ? [...copyOne(t("menus.copy.shortSha"), shortSha(hash), ICONS.copySha), ...copyOne(t("menus.copy.fullSha"), hash, ICONS.copySha)] : [];

export const copyLink = (url: string | null | undefined) => copyOne(t("menus.copy.link"), url, ICONS.link);

export const copyMenu = (...items: MenuItem[][]): MenuEntry[] => sub(ICONS.copyName, t("menus.copy.title"), items.flat());

/** Opens its page on GitHub or GitLab; nothing when it has none. */
export function openOnForge(url: string | null | undefined): MenuItem[] {
  const forge = useForgeVM();
  return url ? [{ icon: ICONS.openOnForge, label: t("menus.common.openOn", { ...forge.words }), command: url, run: () => forge.open(url) }] : [];
}
