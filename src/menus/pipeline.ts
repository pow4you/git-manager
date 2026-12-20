// The menu of a pipeline run in the Pipelines section.
import type { Pipeline } from "@/api";
import { t } from "@/i18n";
import { useForgeVM } from "@/viewmodels/forge";
import { useHistoryStore } from "@/stores/history";
import { useMenuStore } from "@/stores/menu";
import { useRepoStore } from "@/stores/repo";
import { copyShaItem, linkItem } from "./commit";
import { ICONS } from "./icons";
import type { MenuEntry } from "./types";
import { tidy } from "./types";

export function pipelineItems(p: Pipeline): MenuEntry[] {
  const forge = useForgeVM();
  const repo = useRepoStore();
  const words = forge.words;
  const failed = p.state === "failure" || p.state === "canceled";
  const inGraph = !!repo.graph?.rows.some((r) => r.hash === p.sha);
  return tidy([
    {
      icon: ICONS.pipeline,
      label: t("forge.menu.openPipeline", { ...words }),
      command: p.url,
      run: () => forge.open(p.url),
    },
    {
      icon: ICONS.runAgain,
      label: t("forge.menu.runAgain"),
      hint: t("forge.menu.runAgainHint", { ...words }),
      disabled: failed ? false : t("forge.menu.runAgainNot"),
      run: () => void forge.runAgain(p),
    },
    "separator",
    p.sha ? copyShaItem(p.sha) : "separator",
    linkItem(t("forge.menu.pipelineLink"), p.url, { copy: t("forge.menu.pipelineCopyHint"), open: t("forge.menu.pipelineOpenHint") }),
    "separator",
    {
      icon: ICONS.showInGraph,
      label: t("forge.menu.showCommit"),
      disabled: inGraph ? false : t("menus.common.notInGraph"),
      run: () => useHistoryStore().selectAndReveal(p.sha),
    },
  ]);
}

export function openPipelineMenu(p: Pipeline, x: number, y: number) {
  useMenuStore().open(x, y, `${p.name} #${p.number}`, pipelineItems(p));
}
