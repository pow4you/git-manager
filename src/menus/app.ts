// Actions that belong to the whole repository rather than to one branch or commit: the top of the
// branch picker (the first few) and search everything (all). Each runs through the stores, like
// menu items.
import type { Component } from "vue";
import {
  Archive,
  ArrowDownToLine,
  ArrowUpFromLine,
  BrushCleaning,
  CalendarClock,
  Crosshair,
  FileDiff,
  FileStack,
  ListRestart,
  Magnet,
  Focus,
  GitBranch,
  GitBranchPlus,
  GitCommitHorizontal,
  GitGraph,
  HeartPulse,
  History,
  Layers,
  ListChecks,
  MessageCircleMore,
  PanelRight,
  Radar,
  RefreshCw,
  ScrollText,
  Search,
  SearchCode,
  Settings,
  Shuffle,
  SquareArrowOutUpRight,
  Trash2,
  ZoomIn,
  ZoomOut,
  Redo2,
  Undo2,
} from "@lucide/vue";
import { t } from "@/i18n";
import type { ShortcutId } from "@/shortcuts";
import { SHORTCUT_IDS, shortcutLabel } from "@/shortcuts";
import { useDialogsStore } from "@/stores/dialogs";
import { useForgeVM } from "@/viewmodels/forge";
import { useNoticesStore } from "@/stores/notices";
import { useUiStore } from "@/stores/ui";
import { useUndoVM } from "@/viewmodels/undo";
import { stepZoom, zoomLabel } from "@/zoom";
import { useAppVM } from "@/viewmodels/app";
import { useHistoryVM } from "@/viewmodels/history";
import { useChangesVM } from "@/viewmodels/changes";
import { useBranchesVM } from "@/viewmodels/branches";
import { useStacksVM } from "@/viewmodels/stacks";
import { useSyncVM } from "@/viewmodels/sync";
import { useRewriteVM } from "@/viewmodels/rewrite";

/** The actions the branch picker shows on top. */
export const PICKER_ACTIONS: readonly string[] = ["sync", "pull", "push", "commit", "newBranch"];

export interface AppAction {
  id: string;
  label: string;
  /** Its line icon, in the branch picker and in search. */
  icon: Component;
  /** The git command, shown as the tooltip. */
  command?: string;
  /** As shown on the right, "Ctrl+B". */
  shortcut?: string;
  /** Disabled, with the reason as tooltip. */
  disabled?: string | false;
  run: () => void;
}

export function appActions(): AppAction[] {
  const forge = useForgeVM();
  const ui = useUiStore();
  const dialogs = useDialogsStore();
  const settings = useAppVM();
  const head = useBranchesVM().headBranch;
  const zoom = settings.values.zoom;
  const blocked = useRewriteVM().busy || useRewriteVM().opBlocked ? t("menus.blocked") : false;

  const out: AppAction[] = [
    {
      id: "sync",
      icon: RefreshCw,
      label: t("menus.app.sync"),
      command: "git fetch --all --prune",
      disabled: useSyncVM().fetching ? t("toolbar.syncing") : false,
      run: () => void useSyncVM().syncNow(),
    },
  ];
  if (head && !forge.canPublish)
    out.push({
      id: "pull",
      icon: ArrowDownToLine,
      label: t("menus.app.pull"),
      command: head.upstream ? t("toolbar.pullTitle", { upstream: head.upstream, branch: head.branch }) : undefined,
      disabled: blocked || (!head.upstream && t("toolbar.pullNoUpstream", { branch: head.branch })),
      run: () => void useSyncVM().pull(),
    });
  if (head && forge.canPush)
    out.push({
      id: "push",
      icon: ArrowUpFromLine,
      label: t("menus.app.push"),
      command: t("toolbar.pushTitle", { remote: forge.pushRemote ?? "", branch: head.branch }),
      disabled: blocked,
      run: () => useForgeVM().push(head.branch),
    });
  out.push(
    { id: "commit", icon: GitCommitHorizontal, label: t("menus.app.commit"), run: () => ui.startCommit() },
    { id: "newBranch", icon: GitBranchPlus, label: t("menus.app.newBranch"), command: "git switch -c <name>", run: () => useBranchesVM().newBranch() },
    {
      id: "stash",
      icon: Archive,
      label: t("menus.app.stash"),
      command: "git stash push",
      disabled: useSyncVM().files.length ? false : t("sidebar.noChangesToStash"),
      run: () => dialogs.open("stash"),
    },
    {
      id: "discard",
      icon: Trash2,
      label: t("menus.app.discard"),
      disabled: blocked || (useSyncVM().files.length ? false : t("changes.clean")),
      run: () => useChangesVM().askDiscard(),
    },
    {
      id: "radar",
      icon: Radar,
      label: t("menus.app.radar"),
      command: "git merge-tree HEAD <branch>",
      disabled: useBranchesVM().branchInfo?.head ? false : t("menus.detached"),
      run: () => dialogs.open("radar"),
    },
    {
      id: "syncStack",
      icon: Layers,
      label: t("menus.app.syncStack"),
      disabled: blocked || (head && useStacksVM().inStack(head.branch) ? false : t("menus.app.noStack")),
      run: () => head && dialogs.open("syncStack", { branch: head.branch }),
    },
    {
      id: "checkStack",
      icon: ListChecks,
      label: t("menus.app.checkStack"),
      disabled: head && useStacksVM().inStack(head.branch) ? false : t("menus.app.noStack"),
      run: () => head && dialogs.open("checkStack", { branch: head.branch }),
    },
    {
      id: "bisect",
      icon: SearchCode,
      label: t("menus.app.bisect"),
      run: () => dialogs.open("bisect"),
    },
    {
      id: "absorb",
      icon: Magnet,
      label: t("menus.app.absorb"),
      disabled: useChangesVM().absorb.can ? false : blocked || t("menus.app.absorbNothing"),
      run: () => useChangesVM().absorb.open(),
    },
    { id: "recordings", icon: ListRestart, label: t("menus.app.recordings"), command: "git rerere", run: () => useRewriteVM().recordings.open() },
    {
      id: "reshape",
      icon: Shuffle,
      label: t("menus.app.reshape"),
      command: t("toolbar.reshapeTitle"),
      disabled: !useBranchesVM().branchInfo?.head ? t("menus.detached") : useRewriteVM().op?.kind !== "none" ? t("menus.blocked") : false,
      run: () => void useRewriteVM().reshape(null),
    },
  );
  if (useRewriteVM().op?.undo)
    out.push({
      id: "undo",
      icon: Undo2,
      label: t("menus.app.undo", { what: useRewriteVM().op?.undo ?? "" }),
      disabled: useRewriteVM().busy ? t("menus.blocked") : false,
      run: () => void useUndoVM().undo(),
    });
  if (useRewriteVM().op?.redo)
    out.push({
      id: "redo",
      icon: Redo2,
      label: t("menus.app.redo", { what: useRewriteVM().op?.redo ?? "" }),
      disabled: useRewriteVM().busy ? t("menus.blocked") : false,
      run: () => void useUndoVM().redo(),
    });
  if (useRewriteVM().op?.rewrote)
    out.push({
      id: "patches",
      icon: FileStack,
      label: t("operations.showPatches"),
      command: "git range-diff",
      run: () => useRewriteVM().showPatches(),
    });
  out.push(
    { id: "cleanup", icon: BrushCleaning, label: t("menus.app.cleanup"), run: () => dialogs.open("cleanup") },
    { id: "timeline", icon: History, label: t("menus.app.timeline"), run: () => dialogs.open("timeline") },
    { id: "health", icon: HeartPulse, label: t("menus.app.health"), run: () => dialogs.open("health") },
    {
      id: "openInIde",
      icon: SquareArrowOutUpRight,
      label: t("toolbar.openInIde", { ide: settings.ideName }),
      run: () => void useAppVM().openRepoInIde(),
    },
    {
      id: "branchPicker",
      icon: GitBranch,
      label: t("menus.app.branchPicker"),
      shortcut: shortcutLabel("branchPicker"),
      run: () => useBranchesVM().picker.show(),
    },
    {
      id: "graphSearch",
      icon: Search,
      label: t("menus.app.graphSearch"),
      shortcut: shortcutLabel("graphSearch"),
      run: () => useHistoryVM().graphSearch.show(),
    },
    { id: "showChanges", icon: FileDiff, label: t("menus.app.showChanges"), run: () => ui.show("changes") },
    { id: "showHistory", icon: GitGraph, label: t("menus.app.showHistory"), run: () => ui.show("history") },
    { id: "showQueue", icon: CalendarClock, label: t("menus.app.showQueue"), run: () => ui.show("queue") },
    {
      id: "onlyThisBranch",
      icon: Focus,
      label: t(useHistoryVM().scope.only ? "menus.graph.allBranches" : "menus.graph.only"),
      command: t("menus.graph.onlyHint"),
      run: () => {
        ui.show("history");
        void useHistoryVM().scope.setOnly(!useHistoryVM().scope.only);
      },
    },
    {
      id: "selectHead",
      icon: Crosshair,
      label: t("menus.app.selectHead"),
      run: () => {
        ui.show("history");
        useHistoryVM().selectHead();
      },
    },
    {
      id: "toggleDetail",
      icon: PanelRight,
      label: t(ui.detailHidden ? "menus.app.showDetail" : "menus.app.hideDetail"),
      run: () => {
        ui.detailHidden = !ui.detailHidden;
        ui.show("history");
      },
    },
    {
      id: "gitLog",
      icon: ScrollText,
      label: t(ui.view === "log" ? "menus.app.closeGitLog" : "menus.app.gitLog"),
      command: t("menus.app.gitLogHint"),
      run: () => {
        void useAppVM().gitLog.load();
        ui.toggleLog();
      },
    },
    {
      id: "zoomIn",
      icon: ZoomIn,
      label: t("menus.app.zoomIn", { level: zoomLabel(stepZoom(zoom, 1)) }),
      disabled: stepZoom(zoom, 1) === zoom ? t("menus.app.zoomMax") : false,
      run: () => settings.zoom(1),
    },
    {
      id: "zoomOut",
      icon: ZoomOut,
      label: t("menus.app.zoomOut", { level: zoomLabel(stepZoom(zoom, -1)) }),
      disabled: stepZoom(zoom, -1) === zoom ? t("menus.app.zoomMin") : false,
      run: () => settings.zoom(-1),
    },
    {
      id: "zoomReset",
      icon: Search,
      label: t("menus.app.zoomReset"),
      disabled: zoom === 1 ? t("menus.app.zoomAtReset") : false,
      run: () => settings.zoom(0),
    },
    { id: "settings", icon: Settings, label: t("menus.app.settings"), run: () => ui.openSettings() },
    { id: "feedback", icon: MessageCircleMore, label: t("menus.app.feedback"), run: () => useAppVM().feedback.open() },
  );
  // Every action with a shortcut shows it.
  for (const a of out) if (!a.shortcut && isShortcut(a.id)) a.shortcut = shortcutLabel(a.id);
  return out;
}

/** Shortcuts that work without a repository open. */
const ANYTIME = new Set<ShortcutId>(["zoomIn", "zoomOut", "zoomReset"]);

const isShortcut = (id: string): id is ShortcutId => (SHORTCUT_IDS as string[]).includes(id);

/**
 * Keyboard handlers for every action with a shortcut: each runs the action as the picker would,
 * or says why it cannot run now. Actions that are not offered (Push without a remote) do nothing.
 */
export function appShortcuts(ready: () => boolean): Partial<Record<ShortcutId, () => void>> {
  const handlers: Partial<Record<ShortcutId, () => void>> = {};
  for (const id of SHORTCUT_IDS) {
    handlers[id] = () => {
      if (!ready() && !ANYTIME.has(id)) return;
      const action = appActions().find((a) => a.id === id);
      if (!action) return;
      if (action.disabled) useNoticesStore().say(action.disabled);
      else action.run();
    };
  }
  return handlers;
}
