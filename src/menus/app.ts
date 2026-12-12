// Actions that belong to the whole repository rather than to one branch or commit: the top of the
// branch picker (the first few) and search everything (all). Each runs through the stores, like
// menu items.
import { t } from "@/i18n";
import { useGithubStore } from "@/stores/github";
import { useOperationsStore } from "@/stores/operations";
import { useRepoStore } from "@/stores/repo";
import { useUiStore } from "@/stores/ui";

/** The actions the branch picker shows on top. */
export const PICKER_ACTIONS: readonly string[] = ["fetch", "pull", "push", "commit", "newBranch"];

export interface AppAction {
  id: string;
  label: string;
  /** The git command, shown as the tooltip. */
  command?: string;
  /** As shown on the right, "Ctrl+B". */
  shortcut?: string;
  /** Disabled, with the reason as tooltip. */
  disabled?: string | false;
  run: () => void;
}

export function appActions(): AppAction[] {
  const ops = useOperationsStore();
  const repo = useRepoStore();
  const github = useGithubStore();
  const ui = useUiStore();
  const head = repo.headBranch;
  const blocked = ops.busy || repo.opBlocked ? t("menus.blocked") : false;

  const out: AppAction[] = [
    {
      id: "fetch",
      label: t("menus.app.fetch"),
      command: "git fetch --all --prune",
      disabled: repo.fetching ? t("toolbar.fetching") : false,
      run: () => void ops.fetch(),
    },
  ];
  if (head && !github.canPublish)
    out.push({
      id: "pull",
      label: t("menus.app.pull"),
      command: head.upstream ? t("toolbar.pullTitle", { upstream: head.upstream, branch: head.branch }) : undefined,
      disabled: blocked || (!head.upstream && t("toolbar.pullNoUpstream", { branch: head.branch })),
      run: () => void ops.pull(),
    });
  if (head && github.canPush)
    out.push({
      id: "push",
      label: t("menus.app.push"),
      command: t("toolbar.pushTitle", { remote: github.pushRemote ?? "", branch: head.branch }),
      disabled: blocked,
      run: () => ops.push(head.branch),
    });
  out.push(
    { id: "commit", label: t("menus.app.commit"), run: () => ui.startCommit() },
    { id: "newBranch", label: t("menus.app.newBranch"), command: "git switch -c <name>", run: () => ops.newBranch() },
  );
  return out;
}
