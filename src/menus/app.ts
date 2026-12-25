// Actions that belong to the whole repository rather than to one branch or commit: the top of the
// branch picker (the first few) and search everything (all). Each runs through the stores, like
// menu items.
import type { Component } from "vue";
import type { Settings as AppSettings } from "@/api";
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
  Clock,
  CloudDownload,
  FolderOpen,
  FolderPlus,
  History as Back,
  ListTree,
  MoreHorizontal,
  PackageOpen,
  Play,
  Split,
  SquareTerminal,
  SunMoon,
  Tag,
  Wand,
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
import { shortSha } from "@/format";
import { stepZoom, zoomLabel } from "@/zoom";
import { useAppVM } from "@/viewmodels/app";
import { useHistoryVM } from "@/viewmodels/history";
import { useChangesVM } from "@/viewmodels/changes";
import { useBranchesVM } from "@/viewmodels/branches";
import { useStacksVM } from "@/viewmodels/stacks";
import { useSyncVM } from "@/viewmodels/sync";
import { useRewriteVM } from "@/viewmodels/rewrite";
import { useRepositoriesVM } from "@/viewmodels/repositories";
import { useTagsVM } from "@/viewmodels/tags";
import { useWorktreesVM } from "@/viewmodels/worktrees";
import { WORK_TREE } from "@/viewmodels/history";
import { openRowMenu } from "./commit";
import { openSectionsMenu } from "./sidebarSections";

/** The actions the branch picker shows on top. */
export const PICKER_ACTIONS: readonly string[] = ["sync", "pull", "push", "commit", "newBranch"];

/** The headings of the actions in search everything, in order. */
export const ACTION_TOPICS = ["everyday", "commits", "stack", "create", "repository", "view", "app"] as const;
export type ActionTopic = (typeof ACTION_TOPICS)[number];

/** Which heading an action is under; one that is not listed is under "app". */
const TOPICS: Record<Exclude<ActionTopic, "app">, readonly string[]> = {
  everyday: ["sync", "pull", "push", "commit", "suggestStage", "split", "later", "stash", "discard", "undo", "redo", "patches", "branchPicker"],
  commits: ["reshape", "absorb", "commitMenu", "bisect", "runCommand", "radar", "recordings"],
  stack: ["syncStack", "checkStack"],
  create: ["newBranch", "newTag", "newWorktree", "newRelease", "runPipeline", "newWorkflow"],
  repository: ["timeline", "comeBack", "cleanup", "health", "openInIde", "openInTerminal", "openFolder", "publish", "addExisting", "clone", "newRepo"],
  view: ["showChanges", "showHistory", "showQueue", "graphSearch", "onlyThisBranch", "selectHead", "toggleDetail", "sections", "gitLog", "zoomIn", "zoomOut", "zoomReset"],
};

export const topicOf = (a: AppAction): ActionTopic => ACTION_TOPICS.find((topic) => topic !== "app" && TOPICS[topic].includes(a.id)) ?? "app";

const THEMES: AppSettings["theme"][] = ["system", "light", "dark"];

export interface AppAction {
  id: string;
  label: string;
  /** Other words people look for it by: "squash" for Reshape. */
  words?: string;
  /** Its line icon, in the branch picker and in search. */
  icon: Component;
  /** The git command, shown as the tooltip. */
  command?: string;
  /** As shown on the right, "Ctrl+B". */
  shortcut?: string;
  /** Disabled, with the reason as tooltip. */
  disabled?: string | false;
  /** `at`: where it was picked, for a menu it opens. */
  run: (at?: { x: number; y: number }) => void;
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
  const repo = useRepositoriesVM().current;
  const history = useHistoryVM();
  const changes = useChangesVM();
  const hasCommits = !!useBranchesVM().branchInfo?.headHash;
  const noCommits = hasCommits ? false : t("menus.app.noCommits");
  const row = history.graph?.rows.find((r) => r.hash === history.selected && r.hash !== WORK_TREE);
  const headHash = useBranchesVM().branchInfo?.headHash ?? "";
  if (repo)
    out.push(
      {
        id: "suggestStage",
        icon: ListTree,
        label: t("menus.app.suggestStage"),
        command: t("changes.suggestStageTitle"),
        disabled: blocked || (changes.plan.canSplit ? false : t("changes.clean")),
        run: () => (ui.show("changes"), changes.suggestStage()),
      },
      {
        id: "split",
        icon: Split,
        label: t("menus.app.split"),
        disabled: blocked || (changes.plan.canSplit ? false : t("changes.clean")),
        run: () => void changes.plan.suggestSplit(),
      },
      {
        id: "later",
        icon: Clock,
        label: t("menus.app.later"),
        disabled: blocked || (changes.plan.canCommit ? false : t("menus.app.stageFirst")),
        run: () => void changes.plan.later(),
      },
      {
        id: "commitMenu",
        icon: MoreHorizontal,
        label: row ? t("menus.app.commitMenu", { sha: shortSha(row.hash) }) : t("menus.app.commitMenuNone"),
        disabled: row ? false : t("menus.app.selectCommit"),
        run: (at) => row && openRowMenu(row, at?.x ?? 0, at?.y ?? 0),
      },
      {
        id: "runCommand",
        icon: SquareTerminal,
        label: t("menus.app.runCommand"),
        disabled: noCommits,
        run: () => dialogs.open("runCommand", { hash: headHash, label: shortSha(headHash) }),
      },
      { id: "newTag", icon: Tag, label: t("menus.new.tag"), command: "git tag", disabled: noCommits, run: () => useTagsVM().create(headHash, shortSha(headHash)) },
      { id: "newWorktree", icon: FolderPlus, label: t("menus.new.worktree"), command: "git worktree add", disabled: noCommits, run: () => useWorktreesVM().create(head?.branch ?? headHash) },
      { id: "comeBack", icon: Back, label: t("menus.app.comeBack"), run: () => dialogs.open("timeline", { tab: "back" }) },
      { id: "openInTerminal", icon: SquareTerminal, label: t("menus.openIn.terminal"), run: () => void settings.openInTerminal(repo.path) },
      { id: "openFolder", icon: FolderOpen, label: t("menus.openIn.folder"), run: () => void settings.openFolder(repo.path) },
      { id: "sections", icon: ListTree, label: t("menus.app.sections"), run: (at) => openSectionsMenu(at?.x ?? 0, at?.y ?? 0) },
    );
  if (forge.status?.repo) {
    out.push(
      { id: "newRelease", icon: PackageOpen, label: t("menus.new.release"), run: () => forge.newRelease() },
      { id: "runPipeline", icon: Play, label: t("menus.app.runPipeline"), run: () => forge.openRunPipeline() },
    );
    if (forge.status.repo.kind !== "gitlab") out.push({ id: "newWorkflow", icon: Wand, label: t("menus.pipelines.newWorkflow"), run: () => dialogs.open("newWorkflow") });
  }
  if (repo && forge.canPublish)
    out.push({ id: "publish", icon: ArrowUpFromLine, label: t("toolbar.publish"), command: t("toolbar.publishTitle"), disabled: blocked, run: () => dialogs.open("publish") });
  out.push(
    { id: "addExisting", icon: FolderOpen, label: t("menus.app.addExisting"), run: () => void useRepositoriesVM().addExisting() },
    { id: "clone", icon: CloudDownload, label: t("menus.app.clone"), command: "git clone", run: () => dialogs.open("clone") },
    { id: "newRepo", icon: FolderPlus, label: t("menus.app.newRepo"), command: "git init", run: () => dialogs.open("newRepo") },
    ...THEMES.filter((theme) => theme !== settings.values.theme).map((theme) => ({
      id: `theme-${theme}`,
      icon: SunMoon,
      label: t(`menus.app.themes.${theme}`),
      run: () => void settings.saveSettings({ ...settings.values, theme }),
    })),
  );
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
  // Under each heading in the order it lists them; the rest as they come.
  const place = new Map(Object.values(TOPICS).flat().map((id, i) => [id, i]));
  out.sort((a, b) => (place.get(a.id) ?? place.size) - (place.get(b.id) ?? place.size));
  // Every action with a shortcut shows it, and one that goes by other names is found by them.
  for (const a of out) {
    if (!a.shortcut && isShortcut(a.id)) a.shortcut = shortcutLabel(a.id);
    if (hasWords(a.id)) a.words = t(`menus.words.${a.id}`);
  }
  return out;
}

const WORDS = [
  "sync", "pull", "commit", "split", "later", "stash", "discard", "undo", "reshape", "absorb", "commitMenu", "bisect", "runCommand", "radar",
  "recordings", "syncStack", "newWorktree", "runPipeline", "timeline", "comeBack", "cleanup", "health", "sections", "gitLog", "theme-dark",
] as const;
const hasWords = (id: string): id is (typeof WORDS)[number] => (WORDS as readonly string[]).includes(id);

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
