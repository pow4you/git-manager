// The commit menu (graph rows) and the menu for a commit dropped onto a branch.
import type { CommitContext, Row } from "@/api";
import { api, WORK_TREE } from "@/api";
import type { DropDetail } from "@/drag";
import { t } from "@/i18n";
import { useDialogsStore } from "@/stores/dialogs";
import { useGithubStore } from "@/stores/github";
import { useHistoryStore } from "@/stores/history";
import { useMenuStore } from "@/stores/menu";
import { useNoticesStore } from "@/stores/notices";
import { useOperationsStore } from "@/stores/operations";
import { useRepoStore } from "@/stores/repo";
import { useReposStore } from "@/stores/repos";
import { useUiStore } from "@/stores/ui";
import type { MenuEntry } from "./types";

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

export function commitItems(row: Row, ctx: CommitContext, message: string): MenuEntry[] {
  const repo = useRepoStore();
  const github = useGithubStore();
  const dialogs = useDialogsStore();
  const ops = useOperationsStore();
  const busy = repo.opBlocked;
  const short = row.hash.slice(0, 7);
  const branch = ctx.branch;
  const blocked = busy ? t("menus.blocked") : false;
  // Rewriting history is limited to the checked-out branch's own commits.
  const rewrite = blocked || (!branch ? t("menus.detached") : !ctx.onHead ? t("menus.commit.notOnBranch", { branch }) : false);
  const reshape = rewrite || (ctx.root ? t("menus.commit.firstCommit") : false);
  const why = moveCopyBlockers(ctx, busy);
  const target = { hash: row.hash, subject: row.subject };
  const items: MenuEntry[] = [
    {
      label: t("menus.commit.createBranch"),
      command: `git branch <name> ${short}`,
      run: () => dialogs.open("branch", { mode: "create", start: row.hash, commitLabel: `${short} ${row.subject}`, subject: row.subject }),
    },
    {
      label: t("menus.commit.moveToBranch"),
      command: t("menus.commit.moveToBranchCmd"),
      disabled: why.move,
      run: () => dialogs.open("commitTarget", { mode: "move", ...target }),
    },
    {
      label: t("menus.commit.copyToBranch"),
      command: t("menus.commit.copyToBranchCmd", { short }),
      disabled: why.copy,
      run: () => dialogs.open("commitTarget", { mode: "copy", ...target }),
    },
    "separator",
    {
      label: t("menus.commit.reshapeFrom"),
      command: `git rebase -i ${short}^`,
      disabled: reshape,
      run: () => ops.reshape(`${row.hash}^`),
    },
    {
      label: t("menus.commit.reword"),
      command: `git rebase -i ${short}^ (reword)`,
      disabled: reshape,
      run: () => ops.reshape(`${row.hash}^`, { hash: row.hash, action: "reword" }),
    },
    {
      label: t("menus.commit.squash"),
      command: `git rebase -i ${short}~2 (fixup)`,
      disabled: rewrite || (ctx.root || ctx.merge ? t("menus.commit.needsPrevious") : false),
      run: () => ops.reshape(`${row.hash}~2`, { hash: row.hash, action: "squash" }),
    },
    {
      label: t("menus.commit.drop"),
      command: `git rebase -i ${short}^ (drop)`,
      danger: true,
      disabled: reshape,
      run: () => ops.reshape(`${row.hash}^`, { hash: row.hash, action: "drop" }),
    },
    "separator",
    {
      label: t("menus.commit.revert"),
      command: `git revert ${ctx.merge ? "-m 1 " : ""}${short}`,
      disabled: blocked || (!branch ? t("menus.detached") : false),
      run: () => void ops.revert(row),
    },
    {
      label: branch ? t("menus.commit.resetBranch", { branch }) : t("menus.commit.reset"),
      command: `git reset --mixed ${short}`,
      disabled: rewrite || (ctx.isHead ? t("menus.commit.alreadyHere", { branch: branch ?? "" }) : false),
      run: () => void ops.resetTo(row),
    },
    {
      label: t("menus.commit.checkout"),
      command: `git switch --detach ${short}`,
      disabled: blocked || (ctx.isHead && !branch ? t("menus.commit.alreadyCheckedOut") : false),
      run: () => void ops.checkout(row),
    },
    "separator",
    { label: t("menus.commit.copyHash"), command: row.hash, run: () => ops.copyText(row.hash, t("menus.commit.hash")) },
    {
      label: t("menus.commit.copyMessage"),
      command: message.split("\n")[0],
      run: () => ops.copyText(message, t("menus.commit.message")),
    },
  ];
  const gh = github.status?.repo;
  if (gh) {
    const url = `${gh.webUrl}/commit/${row.hash}`;
    items.push({ label: t("menus.commit.openOnGithub"), command: url, run: () => github.open(url) });
  }
  return items;
}

/** The menu of a graph row: the work tree row has its own, a commit loads what it needs first. */
export function openRowMenu(row: Row, x: number, y: number) {
  const menu = useMenuStore();
  const path = useReposStore().current?.path;
  if (!path) return;
  if (row.hash === WORK_TREE) {
    const ui = useUiStore();
    menu.open(x, y, t("menus.workTree.title"), [{ label: t("menus.workTree.openChanges"), run: () => ui.show("changes") }]);
    return;
  }
  const history = useHistoryStore();
  void menu.openAsync(x, y, async () => {
    try {
      const [ctx, d] = await Promise.all([
        api.commitContext(path, row.hash),
        history.detail?.hash === row.hash ? Promise.resolve(history.detail) : api.commitDetail(path, row.hash),
      ]);
      return { title: `${row.hash.slice(0, 7)} ${row.subject}`, items: commitItems(row, ctx, d.message) };
    } catch (e) {
      useNoticesStore().fail(e);
      return null;
    }
  });
}

export function dropCommitItems(hash: string, ctx: CommitContext, target: string): MenuEntry[] {
  const ops = useOperationsStore();
  const short = hash.slice(0, 7);
  const why = moveCopyBlockers(ctx, useRepoStore().opBlocked);
  const same = target === ctx.branch ? t("menus.drop.alreadyOn", { target }) : false;
  return [
    {
      label: t("menus.drop.moveTo", { target }),
      command: t("menus.drop.moveToCmd", { short, target, from: ctx.branch ?? t("menus.drop.here") }),
      disabled: same || why.move,
      run: () => ops.moveCommit(hash, target),
    },
    {
      label: t("menus.drop.copyTo", { target }),
      command: t("menus.drop.copyToCmd", { short, target }),
      disabled: why.copy,
      run: () => ops.copyCommit(hash, target),
    },
  ];
}

/** Something dropped onto a branch: a branch merges into it, a commit opens Move here / Copy here. */
export function dropOnBranch(d: DropDetail, target: string) {
  const path = useReposStore().current?.path;
  if (!path) return;
  if (d.payload.tags.includes("branch")) return useOperationsStore().merge(d.payload.id, target);
  const hash = d.payload.id;
  void useMenuStore().openAsync(d.x, d.y, async () => {
    try {
      const ctx = await api.commitContext(path, hash);
      return { title: d.payload.label, items: dropCommitItems(hash, ctx, target) };
    } catch (e) {
      useNoticesStore().fail(e);
      return null;
    }
  });
}
