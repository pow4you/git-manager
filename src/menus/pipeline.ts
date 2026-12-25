// The menu of a pipeline run in the Pipelines section.
import type { Pipeline } from "@/api";
import { t } from "@/i18n";
import { useForgeVM } from "@/viewmodels/forge";
import { useMenuStore } from "@/stores/menu";
import { copyLink, copyMenu, copySha, openOnForge } from "./copy";
import { ICONS } from "./icons";
import type { MenuEntry } from "./types";
import { tidy } from "./types";
import { useHistoryVM } from "@/viewmodels/history";

export function pipelineItems(p: Pipeline): MenuEntry[] {
  const forge = useForgeVM();
  const words = forge.words;
  const failed = p.state === "failure" || p.state === "canceled";
  const inGraph = !!useHistoryVM().graph?.rows.some((r) => r.hash === p.sha);
  return tidy([
    ...openOnForge(p.url),
    {
      icon: ICONS.runAgain,
      label: t("forge.menu.runAgain"),
      hint: t("forge.menu.runAgainHint", { ...words }),
      disabled: failed ? false : t("forge.menu.runAgainNot"),
      run: () => void forge.runAgain(p),
    },
    "separator",
    {
      icon: ICONS.showInGraph,
      label: t("forge.menu.showCommit"),
      disabled: inGraph ? false : t("menus.common.notInGraph"),
      run: () => useHistoryVM().selectAndReveal(p.sha),
    },
    ...copyMenu(copyLink(p.url), copySha(p.sha)),
  ]);
}

export function openPipelineMenu(p: Pipeline, x: number, y: number) {
  useMenuStore().open(x, y, `${p.name} #${p.number}`, pipelineItems(p));
}
