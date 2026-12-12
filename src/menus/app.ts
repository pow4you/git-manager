// Actions that belong to the whole repository rather than to one branch or commit: the top of the
// branch picker (the first few) and search everything (all). Each runs through the stores, like
// menu items.
import { t } from "@/i18n";
import { shortcutLabel } from "@/shortcuts";
import { useDialogsStore } from "@/stores/dialogs";
import { useGithubStore } from "@/stores/github";
import { useOperationsStore } from "@/stores/operations";
import { useRepoStore } from "@/stores/repo";
import { useSettingsStore } from "@/stores/settings";
import { useGraphSearchStore } from "@/stores/graphSearch";
import { usePickerStore } from "@/stores/picker";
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
  const dialogs = useDialogsStore();
  const settings = useSettingsStore();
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
    {
      id: "stash",
      label: t("menus.app.stash"),
      command: "git stash push",
      disabled: repo.files.length ? false : t("sidebar.noChangesToStash"),
      run: () => dialogs.open("stash"),
    },
    {
      id: "reshape",
      label: t("menus.app.reshape"),
      command: t("toolbar.reshapeTitle"),
      disabled: !repo.branchInfo?.head ? t("menus.detached") : repo.op?.kind !== "none" ? t("menus.blocked") : false,
      run: () => void ops.reshape(null),
    },
  );
  if (repo.op?.undo)
    out.push({
      id: "undo",
      label: t("menus.app.undo", { what: repo.op.undo }),
      disabled: ops.busy ? t("menus.blocked") : false,
      run: () => void ops.undo(),
    });
  out.push(
    { id: "cleanup", label: t("menus.app.cleanup"), run: () => dialogs.open("cleanup") },
    { id: "refresh", label: t("menus.app.refresh"), command: t("toolbar.refreshTitle"), run: () => ops.reload() },
    {
      id: "openInIde",
      label: t("toolbar.openInIde", { ide: settings.ideName }),
      run: () => void ops.openInIde(),
    },
    {
      id: "branchPicker",
      label: t("menus.app.branchPicker"),
      shortcut: shortcutLabel("branchPicker"),
      run: () => usePickerStore().show(),
    },
    {
      id: "graphSearch",
      label: t("menus.app.graphSearch"),
      shortcut: shortcutLabel("graphSearch"),
      run: () => useGraphSearchStore().show(),
    },
    { id: "showChanges", label: t("menus.app.showChanges"), run: () => ui.show("changes") },
    { id: "showHistory", label: t("menus.app.showHistory"), run: () => ui.show("history") },
    { id: "showQueue", label: t("menus.app.showQueue"), run: () => ui.show("queue") },
    { id: "settings", label: t("menus.app.settings"), run: () => ui.openSettings() },
  );
  return out;
}
