// The menu of a pull or merge request in the Pull requests section.
import type { PullRequest } from "@/api";
import { t } from "@/i18n";
import { forkBranch, useForgeVM } from "@/viewmodels/forge";
import { useMenuStore } from "@/stores/menu";
import { useOperationsStore } from "@/stores/operations";
import { useRepoStore } from "@/stores/repo";
import { linkItem } from "./commit";
import { ICONS } from "./icons";
import type { MenuEntry } from "./types";
import { tidy } from "./types";

export function pullRequestItems(pr: PullRequest): MenuEntry[] {
  const ops = useOperationsStore();
  const repo = useRepoStore();
  const forge = useForgeVM();
  const remote = forge.status?.repo?.remote ?? "origin";
  const local = forge.localBranchOf(pr);
  const inGraph = !!repo.graph?.rows.some((r) => r.hash === pr.headSha);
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
    {
      icon: ICONS.pullRequest,
      label: t("menus.pull.open", { ...forge.words }),
      command: pr.url,
      run: () => forge.open(pr.url),
    },
    linkItem(t("menus.pull.link", { ...forge.words }), pr.url, {
      copy: t("menus.pull.copyLinkHint", { ...forge.words }),
      open: t("menus.pull.openHint", { ...forge.words }),
    }),
    {
      icon: ICONS.copyName,
      label: t("menus.branch.copyName"),
      command: pr.head,
      run: () => ops.copyText(pr.head, t("menus.branch.name")),
    },
    "separator",
    {
      icon: ICONS.showInGraph,
      label: t("forge.menu.show"),
      hint: inGraph ? undefined : t("forge.menu.showFetchHint"),
      command: inGraph ? undefined : forge.fetchCommand(pr),
      run: () => void forge.show(pr),
    },
  ]);
}

export function openPullRequestMenu(pr: PullRequest, x: number, y: number) {
  useMenuStore().open(x, y, `${useForgeVM().words.sign}${pr.number}`, pullRequestItems(pr));
}
