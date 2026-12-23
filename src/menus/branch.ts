// The branch menu, opened from the sidebar and from branch labels on graph rows.
import type { Branch, RefLabel } from "@/api";
import { nameInFolder } from "@/branchTree";
import type { DropDetail } from "@/drag";
import { t } from "@/i18n";
import { useDialogsStore } from "@/stores/dialogs";
import { useForgeVM } from "@/viewmodels/forge";
import { useMenuStore } from "@/stores/menu";
import { useWorktreesVM } from "@/viewmodels/worktrees";
import { linkItem } from "./commit";
import { prOf } from "./forge";
import { hideItem } from "./graph";
import { ICONS } from "./icons";
import type { MenuEntry } from "./types";
import { tidy } from "./types";
import { useHistoryVM } from "@/viewmodels/history";
import { useBranchesVM } from "@/viewmodels/branches";
import { useStacksVM } from "@/viewmodels/stacks";
import { useSyncVM } from "@/viewmodels/sync";
import { useRewriteVM } from "@/viewmodels/rewrite";
import { useAppVM } from "@/viewmodels/app";

export function branchItems(b: Branch): MenuEntry[] {
  const forge = useForgeVM();
  const dialogs = useDialogsStore();
  const worktrees = useWorktreesVM();
  const info = useBranchesVM().branchInfo;
  if (!info) return [];
  const head = info.head;
  const def = info.defaultBranch;
  const gh = forge.status?.repo ?? null;
  const pr = prOf(b, info, forge.status);
  const remoteBranch = b.kind === "remote" ? b : info.branches.find((x) => x.kind === "remote" && x.name === b.upstream);

  const sync: MenuEntry[] = [];
  const mergeRebase: MenuEntry[] = [];
  const branching: MenuEntry[] = [];
  const onForge: MenuEntry[] = [];
  const del: MenuEntry[] = [];
  const copy: MenuEntry[] = [];
  const links: MenuEntry[] = [];

  const mergeTargets = new Set<string>();
  const mergeInto = (source: string, target: string | null) => {
    if (!target || target === source || mergeTargets.has(target)) return;
    mergeTargets.add(target);
    mergeRebase.push({
      icon: ICONS.merge,
      label: t("menus.branch.mergeInto", { target }),
      hint: t("menus.branch.mergeIntoHint", { source, target }),
      command: t("menus.branch.mergeIntoCmd", { source, target }),
      run: () => useRewriteVM().merge(source, target),
    });
  };
  if (pr)
    onForge.push({
      icon: ICONS.pullRequest,
      label: t("menus.branch.openPr", { number: pr.number, ...forge.words }),
      command: pr.url,
      run: () => forge.open(pr.url),
    });
  if (gh && remoteBranch?.remote === gh.remote) {
    const url = forge.webLink("tree", remoteBranch.branch) ?? "";
    const words = forge.words;
    links.push(
      linkItem(t("menus.branch.link"), url, { copy: t("menus.branch.copyLinkHint", { ...words }), open: t("menus.branch.openHint", { ...words }) }),
    );
  }

  if (b.kind === "remote") {
    if (!info.branches.some((l) => l.kind === "local" && l.branch === b.branch))
      sync.push({
        icon: ICONS.checkout,
        label: t("menus.branch.checkOutAsLocal", { branch: b.branch }),
        command: `git switch ${b.branch}`,
        run: () => useBranchesVM().switchTo(b.branch),
      });
    mergeInto(b.name, head);
    mergeInto(b.name, def);
    branching.push({
      icon: ICONS.createBranch,
      label: t("menus.branch.newFromHere"),
      hint: t("menus.branch.newFromHereHint"),
      command: `git branch <name> ${b.name}`,
      run: () => dialogs.open("branch", { mode: "create", start: b.name }),
    });
    del.push({
      id: "deleteBranch",
      icon: ICONS.delete,
      label: t("menus.branch.delete"),
      danger: true,
      variants: [
        {
          label: t("menus.common.remote"),
          hint: t("menus.branch.deleteRemoteHint"),
          command: `git push ${b.remote} --delete ${b.branch}`,
          run: () => void useBranchesVM().deleteRemoteBranch(b, false),
        },
      ],
    });
    copy.push({
      icon: ICONS.copyName,
      label: t("menus.branch.copyName"),
      hint: t("menus.branch.copyRemoteHint", { remote: b.name }),
      run: () => useAppVM().copyText(b.name, t("menus.branch.name")),
    });
  } else {
    const name = b.branch;
    const parent = info.parents?.[name] ?? null;
    const unpushed = !b.upstream || b.ahead > 0;
    const noRemote = remoteBranch ? false : t("menus.branch.noRemote", { branch: name });
    const checkedOut = b.isHead ? t("menus.branch.checkedOut", { branch: name }) : false;

    const elsewhere = worktrees.byBranch.get(name);
    if (elsewhere)
      sync.push({
        icon: ICONS.openWorktree,
        label: t("menus.branch.openWorktree", { name: elsewhere.name }),
        hint: t("menus.branch.openWorktreeHint", { branch: name, path: elsewhere.path }),
        run: () => void worktrees.open(elsewhere),
      });
    else if (!b.isHead)
      sync.push({
        icon: ICONS.checkout,
        label: t("menus.branch.switchTo", { branch: name }),
        hint: t("menus.branch.switchHint", { branch: name }),
        command: `git switch ${name}`,
        run: () => useBranchesVM().switchTo(name),
      });
    if (b.isHead && b.upstream)
      sync.push({
        id: "pull",
        icon: ICONS.pull,
        label: t("menus.branch.pull"),
        variants: (["ff", "rebase", "merge"] as const).map((mode) => ({
          label: t(`menus.branch.${mode}`),
          hint: t(`menus.branch.${mode}Hint`),
          command: mode === "ff" ? "git pull --ff-only" : `git pull --${mode === "rebase" ? "rebase" : "no-rebase"}`,
          run: () => useSyncVM().pullWith(mode),
        })),
      });
    // A branch that is not checked out anywhere can catch up with its remote in place.
    else if (b.upstream && !elsewhere)
      sync.push({
        icon: ICONS.pull,
        label: t("menus.branch.pullBranch"),
        hint: t("menus.branch.pullBranchHint", { branch: name, upstream: b.upstream }),
        command: `git fetch ${remoteBranch?.remote ?? "origin"} ${name}:${name}`,
        disabled: b.ahead > 0 ? t("menus.branch.pullBranchAhead", { branch: name }) : false,
        run: () => useSyncVM().pullBranch(name),
      });
    // The checked-out feature branch can take in what happened on the default branch.
    const base = info.defaultRemoteBranch ?? def;
    if (b.isHead && def && name !== def && base)
      sync.push({
        icon: ICONS.updateFrom,
        label: t("menus.branch.updateFrom", { base }),
        hint: t("menus.branch.updateFromHint", { base }),
        command: t("menus.branch.updateFromCmd", { base }),
        run: () => void useSyncVM().updateFrom(base),
      });
    if (useStacksVM().inStack(name))
      sync.push(
        {
          icon: ICONS.syncStack,
          label: t("menus.branch.syncStack"),
          hint: t("menus.branch.syncStackHint"),
          run: () => dialogs.open("syncStack", { branch: name }),
        },
        {
          icon: ICONS.checkStack,
          label: t("menus.branch.checkStack"),
          hint: t("menus.branch.checkStackHint"),
          run: () => dialogs.open("checkStack", { branch: name }),
        },
      );
    if (gh && unpushed)
      sync.push({
        icon: ICONS.push,
        label: t("menus.branch.pushTo", { remote: gh.remote }),
        hint: t("menus.branch.pushHint", { remote: gh.remote }),
        command: `git push --set-upstream ${gh.remote} ${name}`,
        run: () => useForgeVM().push(name),
      });
    if (unpushed)
      sync.push(
        {
          icon: ICONS.pushLater,
          label: t("menus.branch.pushLater"),
          command: t("menus.branch.pushLaterCmd", { branch: name }),
          run: () => dialogs.open("schedule", { mode: "push", branch: name }),
        },
        {
          icon: ICONS.drip,
          label: t("menus.branch.drip"),
          command: t("menus.branch.dripCmd", { branch: name }),
          run: () => dialogs.open("schedule", { mode: "drip", branch: name }),
        },
        {
          icon: ICONS.redate,
          label: t("menus.branch.redate"),
          command: t("menus.branch.redateCmd"),
          run: () => dialogs.open("redate", { branch: name }),
        },
      );

    if (b.isHead)
      mergeRebase.push({
        icon: ICONS.radar,
        label: t("menus.app.radar"),
        hint: t("menus.branch.radarHint"),
        command: "git merge-tree HEAD <branch>",
        run: () => dialogs.open("radar"),
      });
    mergeInto(name, parent);
    mergeInto(name, def);
    mergeInto(name, head);
    if (name !== def)
      mergeRebase.push(
        {
          icon: ICONS.resplit,
          label: t("menus.branch.resplit"),
          command: t("menus.branch.resplitCmd"),
          run: () => useRewriteVM().resplit(name),
        },
        {
          icon: ICONS.intoChildren,
          label: t("menus.branch.intoChildren"),
          command: t("menus.branch.intoChildrenCmd"),
          run: () => useRewriteVM().resplit(name, { intoChildren: true }),
        },
      );

    branching.push(
      {
        icon: ICONS.createBranch,
        label: t("menus.branch.newFromHere"),
        hint: t("menus.branch.newFromHereHint"),
        command: `git branch <name> ${name}`,
        run: () => dialogs.open("branch", { mode: "create", start: name, parent: parent ?? undefined }),
      },
      {
        icon: ICONS.newChild,
        label: t("menus.branch.newChild"),
        hint: t("menus.branch.newChildHint"),
        command: `git branch <name> ${name}; git config branch.<name>.gm-parent ${name}`,
        run: () => dialogs.open("branch", { mode: "create", start: name, parent: name }),
      },
      {
        icon: ICONS.openWorktree,
        label: t("menus.branch.newWorktree"),
        hint: t(b.isHead || elsewhere ? "menus.branch.newWorktreeTakenHint" : "menus.branch.newWorktreeHint", { branch: name }),
        command: b.isHead || elsewhere ? `git worktree add -b <name> <folder> ${name}` : `git worktree add <folder> ${name}`,
        run: () => worktrees.create(name),
      },
      {
        icon: ICONS.parent,
        label: t(parent ? "menus.branch.changeParent" : "menus.branch.putUnderParent"),
        command: `git config branch.${name}.gm-parent <parent>`,
        run: () => dialogs.open("parent", { branch: name }),
      },
    );
    const auto = !!info.branchOff?.includes(name);
    branching.push({
      icon: ICONS.autoBranch,
      label: t(auto ? "menus.branch.commitHere" : "menus.branch.autoBranch"),
      command: auto ? `git config branch.${name}.gm-branch-off false` : `git config --unset branch.${name}.gm-branch-off`,
      run: () => void useBranchesVM().setBranchOff(name, !auto),
    });

    if (!pr && gh && name !== def)
      onForge.push({
        icon: ICONS.pullRequest,
        label: t("menus.branch.createPr", { ...forge.words }),
        hint: t("menus.branch.createPrHint", { ...forge.words }),
        command:
          gh.kind === "gitlab"
            ? `POST /projects/${encodeURIComponent(`${gh.owner}/${gh.name}`)}/merge_requests`
            : `POST /repos/${gh.owner}/${gh.name}/pulls`,
        run: () => dialogs.open("createPr", { branch: name }),
      });

    const carries = Object.values(info.parents ?? {}).includes(name);
    if (gh && useStacksVM().inStack(name) && (carries || (parent && useStacksVM().inStack(parent))))
      onForge.push({
        icon: ICONS.pullRequest,
        label: t("menus.branch.stackRequests", { ...forge.words }),
        hint: t("menus.branch.stackRequestsHint", { ...forge.words }),
        run: () => dialogs.open("stackRequests", { branch: name }),
      });

    del.push(
      {
        icon: ICONS.rename,
        label: t("menus.branch.rename"),
        command: `git branch -m ${name} <new name>`,
        run: () => dialogs.open("branch", { mode: "rename", from: name }),
      },
      {
        id: "deleteBranch",
        icon: ICONS.delete,
        label: t("menus.branch.delete"),
        danger: true,
        variants: [
          {
            label: t("menus.common.local"),
            hint: t("menus.branch.deleteLocalHint"),
            command: `git branch -D ${name}`,
            disabled: checkedOut,
            run: () => void useBranchesVM().deleteBranch(b),
          },
          {
            label: t("menus.common.remote"),
            hint: t("menus.branch.deleteRemoteHint"),
            command: remoteBranch ? `git push ${remoteBranch.remote} --delete ${remoteBranch.branch}` : undefined,
            disabled: noRemote,
            run: () => void useBranchesVM().deleteRemoteBranch(b, false),
          },
          {
            label: t("menus.common.both"),
            hint: t("menus.branch.deleteBothHint"),
            disabled: checkedOut || noRemote,
            run: () => void useBranchesVM().deleteRemoteBranch(b, true),
          },
        ],
      },
    );
    copy.push({
      id: "copyName",
      icon: ICONS.copyName,
      label: t("menus.branch.copyName"),
      variants: [
        {
          label: t("menus.common.local"),
          hint: t("menus.branch.copyLocalHint", { branch: name }),
          run: () => useAppVM().copyText(name, t("menus.branch.name")),
        },
        {
          label: t("menus.common.remote"),
          hint: remoteBranch ? t("menus.branch.copyRemoteHint", { remote: remoteBranch.name }) : undefined,
          disabled: noRemote,
          run: () => remoteBranch && useAppVM().copyText(remoteBranch.name, t("menus.branch.name")),
        },
      ],
    });
  }

  return tidy([
    ...sync,
    "separator",
    ...mergeRebase,
    "separator",
    ...branching,
    "separator",
    ...onForge,
    "separator",
    ...del,
    "separator",
    ...copy,
    "separator",
    ...links,
    "separator",
    favouriteItem(b),
    "separator",
    {
      icon: ICONS.showInGraph,
      label: t("menus.common.showInGraph"),
      run: () => useHistoryVM().showBranch(b),
    },
    hideItem(b),
  ]);
}

function favouriteItem(b: Branch): MenuEntry {
  const on = useBranchesVM().isFavourite(b);
  return {
    icon: ICONS.favourite,
    label: t(on ? "menus.branch.unfavourite" : "menus.branch.favourite"),
    hint: t("menus.branch.favouriteHint"),
    run: () => useBranchesVM().toggleFavourite(b),
  };
}

export function openBranchMenu(b: Branch, x: number, y: number) {
  useMenuStore().open(x, y, b.name, branchItems(b));
}

/** A branch label on a graph row opens the same menu as the sidebar. */
export function openRefMenu(label: RefLabel, x: number, y: number) {
  const list = useBranchesVM().branchInfo?.branches ?? [];
  const b =
    label.kind === "remote"
      ? list.find((x) => x.kind === "remote" && x.name === label.name)
      : list.find((x) => x.kind === "local" && x.branch === label.name);
  if (b) openBranchMenu(b, x, y);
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
