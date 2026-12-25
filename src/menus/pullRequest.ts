// The menu of a pull or merge request in the Pull requests section.
import type { PullRequest } from "@/api";
import { t } from "@/i18n";
import { forkBranch, useForgeVM } from "@/viewmodels/forge";
import { useMenuStore } from "@/stores/menu";
import { copyLink, copyMenu, copyOne, openOnForge } from "./copy";
import { ICONS } from "./icons";
import type { MenuEntry } from "./types";
import { tidy } from "./types";
import { useHistoryVM } from "@/viewmodels/history";

export function pullRequestItems(pr: PullRequest): MenuEntry[] {
  const forge = useForgeVM();
  const remote = forge.status?.repo?.remote ?? "origin";
  const local = forge.localBranchOf(pr);
  const inGraph = !!useHistoryVM().graph?.rows.some((r) => r.hash === pr.headSha);
  const branch = pr.fork ? forkBranch(pr) : pr.head;
  return tidy([
    {
      icon: ICONS.checkout,
      label: pr.fork ? t("forge.menu.checkOutFork", { branch }) : t("forge.menu.checkOut"),
      hint: pr.fork ? t("forge.menu.checkOutForkHint", { remote, branch }) : t("forge.menu.checkOutHint"),
      command: pr.fork && !local ? `${forge.fetchCommand(pr)}\ngit switch -c ${branch} refs/pull/${remote}/${pr.number}` : `git switch ${branch}`,
      disabled: local?.isHead ? t("forge.menu.alreadyOn", { branch }) : false,
      run: () => forge.checkOut(pr),
    },
    "separator",
    ...openOnForge(pr.url),
    {
      icon: ICONS.showInGraph,
      label: t("forge.menu.show"),
      hint: inGraph ? undefined : t("forge.menu.showFetchHint"),
      command: inGraph ? undefined : forge.fetchCommand(pr),
      run: () => void forge.show(pr),
    },
    ...copyMenu(copyLink(pr.url), copyOne(t("menus.copy.branch"), pr.head)),
  ]);
}

export function openPullRequestMenu(pr: PullRequest, x: number, y: number) {
  useMenuStore().open(x, y, `${useForgeVM().words.sign}${pr.number}`, pullRequestItems(pr));
}
