// The menu of a pull request in the Pull requests section.
import type { PullRequest } from "@/api";
import { t } from "@/i18n";
import { useGithubStore } from "@/stores/github";
import { useHistoryStore } from "@/stores/history";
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
  const github = useGithubStore();
  const branches = repo.branchInfo?.branches ?? [];
  const local = branches.find((b) => b.kind === "local" && b.branch === pr.head);
  const remote = branches.find((b) => b.kind === "remote" && b.branch === pr.head && b.remote === github.status?.repo?.remote);
  const shown = local ?? remote;
  return tidy([
    {
      icon: ICONS.pullRequest,
      label: t("menus.pull.open"),
      command: pr.url,
      run: () => github.open(pr.url),
    },
    local && !local.isHead
      ? {
          icon: ICONS.checkout,
          label: t("menus.branch.switchTo", { branch: pr.head }),
          command: `git switch ${pr.head}`,
          run: () => ops.switchTo(pr.head),
        }
      : !local && remote
        ? {
            icon: ICONS.checkout,
            label: t("menus.branch.checkOutAsLocal", { branch: pr.head }),
            command: `git switch ${pr.head}`,
            run: () => ops.switchTo(pr.head),
          }
        : "separator",
    "separator",
    {
      icon: ICONS.copyName,
      label: t("menus.branch.copyName"),
      command: pr.head,
      run: () => ops.copyText(pr.head, t("menus.branch.name")),
    },
    linkItem(t("menus.pull.link"), pr.url, { copy: t("menus.pull.copyLinkHint"), open: t("menus.pull.openHint") }),
    "separator",
    {
      icon: ICONS.showInGraph,
      label: t("menus.common.showInGraph"),
      disabled: shown ? false : t("menus.pull.notHere", { branch: pr.head }),
      run: () => shown && useHistoryStore().showBranch(shown),
    },
  ]);
}

export function openPullRequestMenu(pr: PullRequest, x: number, y: number) {
  useMenuStore().open(x, y, `#${pr.number}`, pullRequestItems(pr));
}
