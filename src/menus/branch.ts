// The branch menu: one for a branch, wherever it is clicked (the sidebar, the branch picker, the
// toolbar, a label in the graph). What is done most comes first, the rest is in submenus. Its parts
// are also the menus of the toolbar's Pull, Push and Reshape.
import type { Branch, BranchInfo, RefLabel } from "@/api";
import { nameInFolder } from "@/branchTree";
import type { DropDetail } from "@/drag";
import { t } from "@/i18n";
import { useDialogsStore } from "@/stores/dialogs";
import { useForgeVM } from "@/viewmodels/forge";
import { useMenuStore } from "@/stores/menu";
import { useWorktreesVM } from "@/viewmodels/worktrees";
import { copyLink, copyMenu, copyOne, openOnForge } from "./copy";
import { localOf, prOf, remoteOf } from "./forge";
import { hideItem } from "./graph";
import { ICONS } from "./icons";
import { openTagMenuOf } from "./tag";
import type { MenuEntry, MenuItem } from "./types";
import { after, sub, tidy } from "./types";
import { useHistoryVM } from "@/viewmodels/history";
import { useBranchesVM } from "@/viewmodels/branches";
import { useStacksVM } from "@/viewmodels/stacks";
import { useSyncVM } from "@/viewmodels/sync";
import { useRewriteVM } from "@/viewmodels/rewrite";
import { useChangesVM } from "@/viewmodels/changes";

/** Why nothing that changes the repository can run now, or false. */
export const blocked = () => (useRewriteVM().busy || useRewriteVM().opBlocked ? t("menus.blocked") : false);

/** What a branch's menu is about: a remote branch with a local side is that local branch, so
 * both open the same menu. */
function sameBranch(b: Branch, info: BranchInfo): Branch {
  return (b.kind === "remote" && localOf(b, info)) || b;
}

/** Fast-forward, rebase or merge what the remote has into the checked-out branch. */
export function pullItem(b: Branch): MenuItem[] {
  if (!b.isHead || !b.upstream) return [];
  return [
    {
      id: "pull",
      icon: ICONS.pull,
      label: t("menus.branch.pull"),
      disabled: blocked(),
      variants: (["ff", "rebase", "merge"] as const).map((mode) => ({
        label: t(`menus.branch.${mode}`),
        hint: t(`menus.branch.${mode}Hint`),
        command: mode === "ff" ? "git pull --ff-only" : `git pull --${mode === "rebase" ? "rebase" : "no-rebase"}`,
        run: () => useSyncVM().pullWith(mode),
      })),
    },
  ];
}

/** Bring what happened on the default branch into the checked-out feature branch. */
export function updateItem(b: Branch): MenuItem[] {
  const info = useBranchesVM().branchInfo;
  const def = info?.defaultBranch;
  const base = info?.defaultRemoteBranch ?? def;
  if (!b.isHead || !def || !base || b.branch === def) return [];
  return [
    {
      icon: ICONS.updateFrom,
      label: t("menus.branch.updateFrom", { base }),
      hint: t("menus.branch.updateFromHint", { base }),
      command: t("menus.branch.updateFromCmd", { base }),
      disabled: blocked(),
      run: () => void useSyncVM().updateFrom(base),
    },
  ];
}

/** Push now, at a set time, or commit by commit; nothing when there is nothing to push. The chip is
 * not remembered, so the label always pushes now. */
export function pushItem(b: Branch): MenuItem[] {
  const forge = useForgeVM();
  const remote = forge.pushRemote;
  if (b.kind !== "local" || (b.upstream && !b.ahead) || forge.canPublish) return [];
  const branch = b.branch;
  return [
    {
      icon: ICONS.push,
      label: t("menus.branch.pushTo", { remote }),
      variants: [
        {
          icon: ICONS.push,
          label: t("menus.branch.pushNow"),
          hint: t("menus.branch.pushHint", { remote }),
          command: `git push --set-upstream ${remote} ${branch}`,
          disabled: blocked(),
          run: () => forge.push(branch),
        },
        {
          icon: ICONS.pushLater,
          label: t("menus.branch.pushLater"),
          hint: t("menus.branch.pushLaterHint"),
          command: t("menus.branch.pushLaterCmd", { branch }),
          run: () => useDialogsStore().open("schedule", { mode: "push", branch }),
        },
        {
          icon: ICONS.drip,
          label: t("menus.branch.drip"),
          hint: t("menus.branch.dripHint"),
          command: t("menus.branch.dripCmd", { branch }),
          run: () => useDialogsStore().open("schedule", { mode: "drip", branch }),
        },
      ],
    },
  ];
}

/** The branch's open request, or a new one. */
export function requestItem(b: Branch): MenuItem[] {
  const forge = useForgeVM();
  const info = useBranchesVM().branchInfo;
  const gh = forge.status?.repo;
  const pr = prOf(b, info, forge.status);
  if (pr)
    return [
      {
        icon: ICONS.pullRequest,
        label: t("menus.branch.openPr", { number: pr.number, ...forge.words }),
        command: pr.url,
        run: () => forge.open(pr.url),
      },
    ];
  if (!gh || b.kind !== "local" || b.branch === info?.defaultBranch) return [];
  return [
    {
      icon: ICONS.pullRequest,
      label: t("menus.branch.createPr", { ...forge.words }),
      hint: t("menus.branch.createPrHint", { ...forge.words }),
      command:
        gh.kind === "gitlab"
          ? `POST /projects/${encodeURIComponent(`${gh.owner}/${gh.name}`)}/merge_requests`
          : `POST /repos/${gh.owner}/${gh.name}/pulls`,
      run: () => useDialogsStore().open("createPr", { branch: b.branch }),
    },
  ];
}

/** Get onto the branch. One that follows a remote branch can be pulled first: it moves there before
 * its files are checked out, so they change once instead of twice. */
function switchItems(b: Branch): MenuEntry[] {
  const name = b.branch;
  const worktrees = useWorktreesVM();
  const elsewhere = worktrees.byBranch.get(name);
  if (b.isHead) return [];
  if (b.kind === "remote") {
    const taken = useBranchesVM().branchInfo?.branches.some((l) => l.kind === "local" && l.branch === name);
    return [
      {
        icon: ICONS.checkout,
        label: t("menus.branch.switchTo", { branch: name }),
        hint: t("menus.branch.checkOutHint", { remote: b.name }),
        command: `git switch ${name}`,
        disabled: taken ? t("menus.branch.nameTaken", { branch: name, remote: b.name }) : blocked(),
        run: () => void useBranchesVM().switchTo(name),
      },
    ];
  }
  if (elsewhere)
    return [
      {
        icon: ICONS.openWorktree,
        label: t("menus.branch.openWorktree", { name: elsewhere.name }),
        hint: t("menus.branch.openWorktreeHint", { branch: name, path: elsewhere.path }),
        run: () => void worktrees.open(elsewhere),
      },
    ];
  const only = {
    label: t("menus.branch.onlySwitch"),
    hint: t("menus.branch.switchHint", { branch: name }),
    command: `git switch ${name}`,
    run: () => void useBranchesVM().switchTo(name),
  };
  if (!b.upstream || b.upstreamGone) return [{ ...only, icon: ICONS.checkout, label: t("menus.branch.switchTo", { branch: name }), disabled: blocked() }];
  const own = b.ahead > 0 ? t("menus.branch.pullBranchAhead", { branch: name }) : false;
  const fetch = `git fetch ${b.upstream.split("/")[0]} ${name}:${name}`;
  return [
    {
      icon: ICONS.checkout,
      label: t("menus.branch.switchTo", { branch: name }),
      disabled: blocked(),
      variants: [
        {
          label: t("menus.branch.pullFirst"),
          hint: t("menus.branch.pullFirstHint", { branch: name, upstream: b.upstream }),
          command: `${fetch}; git switch ${name}`,
          disabled: own,
          // Not remembered: the label pulls first exactly when there is something to pull.
          preferred: b.behind > 0,
          run: () => void useSyncVM().pullAndSwitch(name),
        },
        { ...only, preferred: b.behind === 0 },
      ],
    },
    {
      icon: ICONS.pull,
      label: t("menus.branch.pullBranch"),
      hint: t("menus.branch.pullBranchHint", { branch: name, upstream: b.upstream }),
      command: fetch,
      disabled: own || blocked(),
      run: () => useSyncVM().pullBranch(name),
    },
  ];
}

/** Merge ›: into its parent, the checked-out and the default branch, and what would conflict. */
function mergeItems(b: Branch, info: BranchInfo): MenuEntry[] {
  const source = b.kind === "remote" ? b.name : b.branch;
  const targets = new Set([b.kind === "local" ? info.parents?.[b.branch] : null, info.head, info.defaultBranch]);
  const into = (from: string, target: string): MenuItem => ({
    icon: ICONS.merge,
    label: t("menus.branch.mergeInto", { source: from, target }),
    hint: t("menus.branch.mergeIntoHint", { source: from, target }),
    command: t("menus.branch.mergeIntoCmd", { source: from, target }),
    disabled: blocked(),
    run: () => useRewriteVM().merge(from, target),
  });
  const remote = remoteOf(b, info);
  return [
    ...updateItem(b),
    ...[...targets].flatMap((target) => (target && target !== source ? [into(source, target)] : [])),
    // The remote has more than the branch here: that can go in as it is.
    ...(b.kind === "local" && !b.isHead && b.behind > 0 && remote && info.head ? [into(remote.name, info.head)] : []),
    "separator",
    ...(b.isHead
      ? [
          {
            icon: ICONS.radar,
            label: t("menus.app.radar"),
            hint: t("menus.branch.radarHint"),
            command: "git merge-tree HEAD <branch>",
            run: () => useDialogsStore().open("radar"),
          },
        ]
      : []),
  ];
}

/** Commits ›: change or divide the branch's own commits. Also the menu of the toolbar's Reshape. */
export function commitsItems(b: Branch): MenuEntry[] {
  if (b.kind !== "local") return [];
  const name = b.branch;
  const info = useBranchesVM().branchInfo;
  const rewrite = useRewriteVM();
  const absorb = useChangesVM().absorb;
  const items: MenuEntry[] = [];
  if (b.isHead)
    items.push(
      {
        icon: ICONS.commits,
        label: t("menus.branch.reshape"),
        hint: t("toolbar.reshapeTitle"),
        command: "git rebase -i",
        disabled: blocked(),
        run: () => void rewrite.reshape(null),
      },
      {
        icon: ICONS.absorb,
        label: t("menus.branch.absorb"),
        hint: t("menus.branch.absorbHint"),
        disabled: absorb.can ? false : blocked() || t("menus.app.absorbNothing"),
        run: () => absorb.open(),
      },
    );
  if (!b.upstream || b.ahead > 0)
    items.push({
      icon: ICONS.redate,
      label: t("menus.branch.redate"),
      command: t("menus.branch.redateCmd"),
      disabled: blocked(),
      run: () => useDialogsStore().open("redate", { branch: name }),
    });
  if (name !== info?.defaultBranch)
    items.push(
      "separator",
      {
        icon: ICONS.resplit,
        label: t("menus.branch.resplit"),
        command: t("menus.branch.resplitCmd"),
        run: () => rewrite.resplit(name),
      },
      {
        icon: ICONS.intoChildren,
        label: t("menus.branch.intoChildren"),
        command: t("menus.branch.intoChildrenCmd"),
        run: () => rewrite.resplit(name, { intoChildren: true }),
      },
    );
  return items;
}

/** Stack ›: for a branch that others stand on, or that stands on one. */
function stackItems(b: Branch, info: BranchInfo): MenuEntry[] {
  const stacks = useStacksVM();
  const forge = useForgeVM();
  const dialogs = useDialogsStore();
  const name = b.branch;
  if (b.kind !== "local" || !stacks.inStack(name)) return [];
  const parent = info.parents?.[name];
  const carries = Object.values(info.parents ?? {}).includes(name);
  return [
    {
      icon: ICONS.syncStack,
      label: t("menus.branch.syncStack"),
      hint: t("menus.branch.syncStackHint"),
      disabled: blocked(),
      run: () => dialogs.open("syncStack", { branch: name }),
    },
    {
      icon: ICONS.checkStack,
      label: t("menus.branch.checkStack"),
      hint: t("menus.branch.checkStackHint"),
      run: () => dialogs.open("checkStack", { branch: name }),
    },
    ...(forge.status?.repo && (carries || (parent && stacks.inStack(parent)))
      ? [
          {
            icon: ICONS.pullRequest,
            label: t("menus.branch.stackRequests", { ...forge.words }),
            hint: t("menus.branch.stackRequestsHint", { ...forge.words }),
            run: () => dialogs.open("stackRequests", { branch: name }),
          },
        ]
      : []),
  ];
}

/** New from here ›: a branch, a branch under this one, a folder with it checked out. */
function newItems(b: Branch, info: BranchInfo): MenuEntry[] {
  const dialogs = useDialogsStore();
  const start = b.kind === "remote" ? b.name : b.branch;
  const branch: MenuItem = {
    icon: ICONS.createBranch,
    label: t("menus.new.branch"),
    hint: t("menus.branch.newFromHereHint"),
    command: `git branch <name> ${start}`,
    run: () => dialogs.open("branch", { mode: "create", start, parent: (b.kind === "local" && info.parents?.[start]) || undefined }),
  };
  if (b.kind === "remote") return [{ ...branch, label: t("menus.branch.newFromHere") }];
  const taken = b.isHead || useWorktreesVM().byBranch.has(start);
  return sub(ICONS.newFromHere, t("menus.new.title"), [
    branch,
    {
      icon: ICONS.newChild,
      label: t("menus.branch.newChild"),
      hint: t("menus.branch.newChildHint"),
      command: `git branch <name> ${start}; git config branch.<name>.gm-parent ${start}`,
      run: () => dialogs.open("branch", { mode: "create", start, parent: start }),
    },
    {
      icon: ICONS.openWorktree,
      label: t("menus.new.worktree"),
      hint: t(taken ? "menus.branch.newWorktreeTakenHint" : "menus.branch.newWorktreeHint", { branch: start }),
      command: taken ? `git worktree add -b <name> <folder> ${start}` : `git worktree add <folder> ${start}`,
      run: () => useWorktreesVM().create(start),
    },
  ]);
}

/** Organise ›: its name and its place, here and in the lists. */
function organiseItems(b: Branch, clicked: Branch, info: BranchInfo): MenuEntry[] {
  const branches = useBranchesVM();
  const name = b.branch;
  if (b.kind === "remote") return [favouriteItem(clicked), hideItem(b)];
  const auto = !!info.branchOff?.includes(name);
  return [
    {
      icon: ICONS.rename,
      label: t("menus.branch.rename"),
      command: `git branch -m ${name} <new name>`,
      run: () => useDialogsStore().open("branch", { mode: "rename", from: name }),
    },
    {
      icon: ICONS.parent,
      label: t(info.parents?.[name] ? "menus.branch.changeParent" : "menus.branch.putUnderParent"),
      command: `git config branch.${name}.gm-parent <parent>`,
      run: () => useDialogsStore().open("parent", { branch: name }),
    },
    {
      icon: ICONS.autoBranch,
      label: t(auto ? "menus.branch.commitHere" : "menus.branch.autoBranch"),
      command: auto ? `git config branch.${name}.gm-branch-off false` : `git config --unset branch.${name}.gm-branch-off`,
      run: () => void branches.setBranchOff(name, !auto),
    },
    "separator",
    favouriteItem(clicked),
    hideItem(b),
  ];
}

/** Delete, with a chip for each place it is in. Not remembered: the label deletes where it was clicked. */
function deleteItem(b: Branch, clicked: Branch, info: BranchInfo): MenuItem {
  const branches = useBranchesVM();
  const remote = remoteOf(b, info);
  const there = {
    label: t("menus.common.remote"),
    hint: t("menus.branch.deleteRemoteHint"),
    command: remote ? `git push ${remote.remote} --delete ${remote.branch}` : undefined,
    disabled: remote ? (false as const) : t("menus.branch.noRemote", { branch: b.branch }),
    preferred: clicked.kind === "remote",
    run: () => void branches.deleteRemoteBranch(b, false),
  };
  const checkedOut = b.isHead ? t("menus.branch.checkedOut", { branch: b.branch }) : false;
  return {
    icon: ICONS.delete,
    label: t("menus.branch.delete"),
    danger: true,
    variants:
      b.kind === "remote"
        ? [there]
        : [
            {
              label: t("menus.common.local"),
              hint: t("menus.branch.deleteLocalHint"),
              command: `git branch -D ${b.branch}`,
              disabled: checkedOut,
              run: () => void branches.deleteBranch(b),
            },
            there,
            {
              label: t("menus.common.both"),
              hint: t("menus.branch.deleteBothHint"),
              disabled: checkedOut || there.disabled,
              run: () => void branches.deleteRemoteBranch(b, true),
            },
          ],
  };
}

/** The one menu of a branch, wherever it is clicked: the lists, the picker, the toolbar, the graph. */
export function branchItems(clicked: Branch): MenuEntry[] {
  const forge = useForgeVM();
  const info = useBranchesVM().branchInfo;
  if (!info) return [];
  const b = sameBranch(clicked, info);
  const remote = remoteOf(b, info);
  const gh = forge.status?.repo ?? null;
  const url = gh && remote?.remote === gh.remote ? forge.webLink("tree", remote.branch) : null;
  return tidy([
    ...switchItems(b),
    ...pullItem(b),
    ...pushItem(b),
    ...requestItem(b),
    "separator",
    ...newItems(b, info),
    ...sub(ICONS.mergeMenu, t("menus.branch.mergeMenu"), mergeItems(b, info), { gathers: true }),
    ...sub(ICONS.commits, t("menus.branch.commitsMenu"), commitsItems(b), { gathers: true }),
    ...sub(ICONS.stack, t("menus.branch.stackMenu"), stackItems(b, info), { gathers: true }),
    ...sub(ICONS.organise, t("menus.branch.organise"), organiseItems(b, clicked, info), { gathers: true }),
    "separator",
    { icon: ICONS.showInGraph, label: t("menus.common.showInGraph"), run: () => useHistoryVM().showBranch(clicked) },
    ...openOnForge(url),
    ...copyMenu(
      b.kind === "local" ? copyOne(t("menus.copy.branch"), b.branch) : [],
      copyOne(t("menus.copy.remoteBranch"), remote?.name),
      copyLink(url),
    ),
    "separator",
    deleteItem(b, clicked, info),
  ]);
}

function favouriteItem(b: Branch): MenuItem {
  const on = useBranchesVM().isFavourite(b);
  return {
    icon: ICONS.favourite,
    label: t(on ? "menus.branch.unfavourite" : "menus.branch.favourite"),
    hint: t("menus.branch.favouriteHint"),
    run: () => useBranchesVM().toggleFavourite(b),
  };
}

/** `first` runs before the chosen item: the branch picker closes. */
export function openBranchMenu(b: Branch, x: number, y: number, first?: () => void) {
  const info = useBranchesVM().branchInfo;
  useMenuStore().open(x, y, (info ? sameBranch(b, info) : b).name, after(first, branchItems(b)));
}

/** The checked-out branch's menu, from the toolbar. */
export function openHeadMenu(x: number, y: number) {
  const head = useBranchesVM().headBranch;
  if (head) openBranchMenu(head, x, y);
}

/** A label on a graph row opens the same menu as the sidebar: a branch's or a tag's. */
export function openRefMenu(label: RefLabel, x: number, y: number) {
  const list = useBranchesVM().branchInfo?.branches ?? [];
  const b = list.find((o) => (label.kind === "remote" ? o.kind === "remote" && o.name === label.name : o.kind === "local" && o.branch === label.name));
  if (label.kind !== "tag") return b && openBranchMenu(b, x, y);
  openTagMenuOf(label.name, x, y);
}

/** Double-click on a branch row: switch to it. A branch checked out in another worktree opens that
 * worktree; a remote branch switches to its local branch, made to track it if there is none yet. */
export function switchToBranch(b: Branch) {
  const worktrees = useWorktreesVM();
  const name = b.branch;
  const elsewhere = worktrees.byBranch.get(name);
  if (elsewhere) return void worktrees.open(elsewhere);
  if (b.kind === "local" && b.isHead) return;
  if (b.kind === "remote" && useBranchesVM().branchInfo?.head === name) return;
  useBranchesVM().switchTo(name);
}

/** A branch dropped on a folder of local branches (or on the Local header): renamed into it with
 * `git branch -m`, undoable like any rename. Remote branches and no-op drops do nothing. */
export function dropIntoFolder(d: DropDetail, folder: string) {
  const branch = d.payload.id;
  if (!useBranchesVM().branchInfo?.branches.some((b) => b.kind === "local" && b.branch === branch)) return;
  // Let go over a branch row (the dragged one itself, say): that is not a drop on the section.
  if (!folder && document.elementFromPoint(d.x, d.y)?.closest("[data-drop-id]")) return;
  const name = nameInFolder(branch, folder);
  if (name === branch) return;
  useBranchesVM().renameChecked(branch, name);
}
