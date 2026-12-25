// The commit menu (graph rows) and the menu for a commit dropped onto a branch.
import type { CommitContext, CommitTargetCheck, Row } from "@/api";
import { WORK_TREE } from "@/viewmodels/history";
import type { DropDetail } from "@/drag";
import { shortSha } from "@/format";
import { t } from "@/i18n";
import { useDialogsStore } from "@/stores/dialogs";
import { useForgeVM } from "@/viewmodels/forge";
import { useMenuStore } from "@/stores/menu";
import { useNoticesStore } from "@/stores/notices";
import { useTagsVM } from "@/viewmodels/tags";
import { useUiStore } from "@/stores/ui";
import { useWorktreesVM } from "@/viewmodels/worktrees";
import { copyLink, copyMenu, copyOne, copySha, openOnForge } from "./copy";
import { graphItems } from "./graph";
import { ICONS } from "./icons";
import type { MenuEntry, MenuItem } from "./types";
import { sub, tidy } from "./types";
import { useHistoryVM } from "@/viewmodels/history";
import { useBranchesVM } from "@/viewmodels/branches";
import { useSyncVM } from "@/viewmodels/sync";
import { useRewriteVM } from "@/viewmodels/rewrite";
import { useRepositoriesVM } from "@/viewmodels/repositories";

/** Why a commit cannot be moved or copied to another branch, or false when it can. */
export function moveCopyBlockers(ctx: CommitContext, busy: boolean): { move: string | false; copy: string | false } {
  const blocked: string | false = busy ? t("menus.blocked") : false;
  const branch = ctx.branch;
  const rewrite: string | false =
    blocked || (!branch ? t("menus.detached") : !ctx.onHead ? t("menus.commit.notOnBranch", { branch }) : false);
  const notShared: string | false = ctx.onDefault ? t("menus.commit.onDefault") : false;
  return {
    move: rewrite || notShared || (ctx.merge || ctx.root ? t("menus.commit.cantMove") : false),
    copy: blocked || (ctx.merge ? t("menus.commit.cantCopy") : false),
  };
}

/** Check out ›: the branches at this commit, then the commit itself. */
function checkoutItems(row: Row, ctx: CommitContext, blocked: string | false): MenuItem[] {
  const short = shortSha(row.hash);
  const locals = row.refs.filter((r) => r.kind === "local").map((r) => r.name);
  const remotes = row.refs
    .filter((r) => r.kind === "remote" && !r.name.endsWith("/HEAD"))
    .map((r) => r.name)
    .filter((r) => !locals.includes(r.slice(r.indexOf("/") + 1)));
  const items: MenuItem[] = [
    ...locals.map((name) => ({
      icon: ICONS.checkout,
      label: t("menus.branch.switchTo", { branch: name }),
      command: `git switch ${name}`,
      disabled: blocked,
      run: () => useBranchesVM().switchTo(name),
    })),
    ...remotes.map((name) => {
      const local = name.slice(name.indexOf("/") + 1);
      return {
        icon: ICONS.checkout,
        label: t("menus.branch.switchTo", { branch: local }),
        command: `git switch ${local}`,
        disabled: blocked,
        run: () => useBranchesVM().switchTo(local),
      };
    }),
  ];
  items.push({
    icon: ICONS.checkout,
    label: t("menus.commit.checkoutDetached"),
    hint: t("menus.commit.checkoutDetachedHint"),
    command: `git switch --detach ${short}`,
    disabled: blocked || (ctx.isHead && !ctx.branch ? t("menus.commit.alreadyCheckedOut") : false),
    run: () => void useRewriteVM().checkout(row),
  });
  return items;
}

export function commitItems(row: Row, ctx: CommitContext, message: string): MenuEntry[] {
  const forge = useForgeVM();
  const dialogs = useDialogsStore();
  const busy = useRewriteVM().opBlocked;
  const short = shortSha(row.hash);
  const branch = ctx.branch;
  const blocked = busy ? t("menus.blocked") : false;
  // Rewriting history is limited to the checked-out branch's own commits.
  const rewrite = blocked || (!branch ? t("menus.detached") : !ctx.onHead ? t("menus.commit.notOnBranch", { branch }) : false);
  const reshape = rewrite || (ctx.root ? t("menus.commit.firstCommit") : false);
  const why = moveCopyBlockers(ctx, busy);
  const target = { hash: row.hash, subject: row.subject };
  const resetBlocked = rewrite || (ctx.isHead ? t("menus.commit.alreadyHere", { branch: branch ?? "" }) : false);
  const dirty = useSyncVM().files.some((f) => !f.untracked);
  const on = { branch: branch ?? "" };
  const url = forge.status?.repo ? forge.webLink("commit", row.hash) : null;
  const checkouts = checkoutItems(row, ctx, blocked);
  return tidy([
    ...(checkouts.length > 1 ? sub(ICONS.checkout, t("menus.commit.checkoutMenu"), checkouts) : [{ ...checkouts[0], label: t("menus.commit.checkout") }]),
    ...sub(ICONS.newFromHere, t("menus.new.title"), [
      {
        icon: ICONS.createBranch,
        label: t("menus.new.branch"),
        hint: t("menus.commit.createBranchHint"),
        command: `git branch <name> ${short}`,
        run: () => dialogs.open("branch", { mode: "create", start: row.hash, commitLabel: `${short} ${row.subject}`, subject: row.subject }),
      },
      {
        icon: ICONS.tag,
        label: t("menus.new.tag"),
        hint: t("menus.commit.createTagHint"),
        command: `git tag -a <name> ${short}`,
        run: () => useTagsVM().create(row.hash, `${short} ${row.subject}`),
      },
      {
        icon: ICONS.openWorktree,
        label: t("menus.new.worktree"),
        hint: t("menus.commit.newWorktreeHint"),
        command: `git worktree add <folder> ${short}`,
        run: () => useWorktreesVM().create(row.hash, `${short} ${row.subject}`),
      },
    ]),
    "separator",
    ...sub(ICONS.edit, t("menus.commit.edit"), [
      {
        icon: ICONS.reword,
        label: t("menus.commit.reword"),
        hint: t("menus.commit.rewordHint"),
        command: `git rebase -i ${short}^ (reword)`,
        disabled: reshape,
        run: () => useRewriteVM().reshape(`${row.hash}^`, { hash: row.hash, action: "reword" }),
      },
      {
        icon: ICONS.squash,
        label: t("menus.commit.squash"),
        hint: t("menus.commit.squashHint"),
        command: `git rebase -i ${short}~2 (fixup)`,
        disabled: rewrite || (ctx.root || ctx.merge ? t("menus.commit.needsPrevious") : false),
        run: () => useRewriteVM().reshape(`${row.hash}~2`, { hash: row.hash, action: "squash" }),
      },
      {
        icon: ICONS.reshape,
        label: t("menus.commit.reshapeFrom"),
        hint: t("menus.commit.reshapeHint"),
        command: `git rebase -i ${short}^`,
        disabled: reshape,
        run: () => useRewriteVM().reshape(`${row.hash}^`),
      },
      "separator",
      {
        icon: ICONS.delete,
        label: t("menus.commit.drop"),
        hint: t("menus.commit.dropHint"),
        command: `git rebase -i ${short}^ (drop)`,
        danger: true,
        disabled: reshape,
        run: () => useRewriteVM().reshape(`${row.hash}^`, { hash: row.hash, action: "drop" }),
      },
    ]),
    {
      id: "otherBranch",
      icon: ICONS.copyTo,
      label: t("menus.commit.otherBranch"),
      variants: [
        {
          label: t("menus.commit.copy"),
          hint: t("menus.commit.copyHint"),
          command: t("menus.commit.copyToBranchCmd", { short }),
          disabled: why.copy,
          run: () => dialogs.open("commitTarget", { mode: "copy", ...target }),
        },
        {
          label: t("menus.commit.move"),
          hint: t("menus.commit.moveHint"),
          command: t("menus.commit.moveToBranchCmd"),
          disabled: why.move,
          run: () => dialogs.open("commitTarget", { mode: "move", ...target }),
        },
      ],
    },
    {
      icon: ICONS.revert,
      label: t("menus.commit.revert"),
      hint: t("menus.commit.revertHint"),
      command: `git revert ${ctx.merge ? "-m 1 " : ""}${short}`,
      disabled: blocked || (!branch ? t("menus.detached") : false),
      run: () => void useRewriteVM().revert(row),
    },
    {
      id: "reset",
      icon: ICONS.reset,
      label: branch ? t("menus.commit.resetTo", { branch }) : t("menus.commit.resetToHere"),
      danger: true,
      disabled: resetBlocked,
      variants: (["soft", "mixed", "hard"] as const).map((mode) => ({
        label: t(`menus.commit.${mode}`),
        hint: t(`menus.commit.${mode}Hint`, on),
        command: `git reset --${mode} ${short}`,
        disabled: mode === "hard" && dirty ? t("menus.commit.hardDirty") : false,
        preferred: mode === "mixed",
        run: () => void useRewriteVM().resetTo(row, mode),
      })),
    },
    "separator",
    ...sub(ICONS.inspect, t("menus.commit.inspect"), [
      {
        icon: ICONS.changeHistory,
        label: t("menus.commit.changeHistory"),
        hint: t("menus.commit.changeHistoryHint"),
        run: () => dialogs.open("changeHistory", { hash: row.hash }),
      },
      {
        icon: ICONS.runCommand,
        label: t("menus.commit.runCommand"),
        hint: t("menus.commit.runCommandHint"),
        run: () => dialogs.open("runCommand", { hash: row.hash, label: short }),
      },
      {
        icon: ICONS.bisect,
        label: t("menus.commit.bisect"),
        hint: t("menus.commit.bisectHint"),
        run: () => dialogs.open("bisect", { good: short }),
      },
    ]),
    ...openOnForge(url),
    ...copyMenu(copySha(row.hash), copyOne(t("menus.copy.message"), message, ICONS.copyMessage), copyLink(url)),
  ]);
}

/** The menu of a graph row: the work tree row has its own, a commit loads what it needs first. */
export function openRowMenu(row: Row, x: number, y: number) {
  const menu = useMenuStore();
  const path = useRepositoriesVM().current?.path;
  if (!path) return;
  if (row.hash === WORK_TREE) {
    const ui = useUiStore();
    menu.open(x, y, t("menus.workTree.title"), [
      { icon: ICONS.openChanges, label: t("menus.workTree.openChanges"), hint: t("menus.workTree.openChangesHint"), run: () => ui.show("changes") },
      "separator",
      ...graphItems(),
    ]);
    return;
  }
  const history = useHistoryVM();
  void menu.openAsync(x, y, async () => {
    try {
      const [ctx, d] = await Promise.all([
        useRewriteVM().commitContext(path, row.hash),
        history.commitDetail(row.hash),
      ]);
      return { title: `${shortSha(row.hash)} ${row.subject}`, items: commitItems(row, ctx, d.message) };
    } catch (e) {
      useNoticesStore().fail(e);
      return null;
    }
  });
}

/** Why the conflict check stops a move or copy onto `target`, or a hint when a copy only stops. */
function dropConflicts(
  check: CommitTargetCheck | null,
  target: string,
  current: string | null,
): { move: string | false; copy: string | false; copyHint?: string } {
  const files = check?.targets.find((c) => c.target === target)?.files ?? [];
  const list = files.join(", ");
  const onTarget = files.length ? t("menus.drop.conflictsOn", { target, files: list }) : false;
  const replay = check?.refusal || (check?.replay ? t("menus.drop.replayConflicts", { subject: check.replay.subject }) : false);
  return {
    move: onTarget || replay,
    // A copy onto the checked-out branch is a cherry-pick, which stops for the conflicts instead.
    copy: target === current ? false : onTarget,
    copyHint: target === current && files.length ? t("menus.drop.copyStops", { files: list }) : undefined,
  };
}

export function dropCommitItems(hash: string, ctx: CommitContext, target: string, check: CommitTargetCheck | null = null): MenuEntry[] {
  const short = shortSha(hash);
  const why = moveCopyBlockers(ctx, useRewriteVM().opBlocked);
  const same = target === ctx.branch ? t("menus.drop.alreadyOn", { target }) : false;
  const conflicts = dropConflicts(check, target, ctx.branch);
  return [
    {
      label: t("menus.drop.moveTo", { target }),
      command: t("menus.drop.moveToCmd", { short, target, from: ctx.branch ?? t("menus.drop.here") }),
      disabled: same || why.move || conflicts.move,
      run: () => useRewriteVM().moveCommit(hash, target),
    },
    {
      label: t("menus.drop.copyTo", { target }),
      hint: conflicts.copyHint,
      command: t("menus.drop.copyToCmd", { short, target }),
      disabled: why.copy || conflicts.copy,
      run: () => useRewriteVM().copyCommit(hash, target),
    },
  ];
}

/** Something dropped onto a branch: a branch merges into it, a commit opens Move here / Copy here. */
export function dropOnBranch(d: DropDetail, target: string) {
  const path = useRepositoriesVM().current?.path;
  if (!path) return;
  if (d.payload.tags.includes("branch")) return useRewriteVM().merge(d.payload.id, target);
  const hash = d.payload.id;
  void useMenuStore().openAsync(d.x, d.y, async () => {
    try {
      // Conflict check before acting; a failed check only loses the marks.
      const [ctx, check] = await Promise.all([
        useRewriteVM().commitContext(path, hash),
        useRewriteVM().checkCommitTargets(path, hash, [target], true).catch(() => null),
      ]);
      return { title: d.payload.label, items: dropCommitItems(hash, ctx, target, check) };
    } catch (e) {
      useNoticesStore().fail(e);
      return null;
    }
  });
}
