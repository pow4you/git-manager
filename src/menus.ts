// Menu items for branches (sidebar and graph labels) and commits (graph rows).
import type { Branch, BranchInfo, Checks, CommitContext, GithubStatus, PullRequest, Row } from "./api";

export interface MenuItem {
  label: string;
  /** The git command it runs, shown on hover. */
  command?: string;
  run: () => void;
  danger?: boolean;
  /** Disabled, with the reason as tooltip. */
  disabled?: string | false;
}
export type MenuEntry = MenuItem | "separator";

// ----- GitHub lookups: PRs and checks are keyed by the branch name on the GitHub remote -----

export function remoteNameOf(b: Branch, info: BranchInfo | null, github: GithubStatus | null): string | null {
  const gh = github?.repo?.remote ?? null;
  if (b.kind === "remote") return b.remote === gh ? b.branch : null;
  if (!gh) return null;
  if (b.upstream) return b.upstream.startsWith(`${gh}/`) ? b.upstream.slice(gh.length + 1) : null;
  // No upstream set: a remote branch with the same name is taken to be its counterpart.
  const same = `${gh}/${b.branch}`;
  return info?.branches.some((x) => x.kind === "remote" && x.name === same) ? b.branch : null;
}

export function prOf(b: Branch, info: BranchInfo | null, github: GithubStatus | null): PullRequest | undefined {
  const name = remoteNameOf(b, info, github);
  return name ? github?.prs.find((p) => p.head === name) : undefined;
}

export function checksOf(b: Branch, info: BranchInfo | null, github: GithubStatus | null): Checks | undefined {
  const name = remoteNameOf(b, info, github);
  const c = name ? github?.checks.find((x) => x.branch === name)?.checks : undefined;
  return c && c.state !== "none" ? c : undefined;
}

// ----- branch menu -----

export interface BranchActions {
  switchTo: (branch: string) => void;
  merge: (source: string, target: string) => void;
  push: (branch: string) => void;
  createPr: (branch: string) => void;
  openUrl: (url: string) => void;
  resplit: (branch: string) => void;
  newBranch: (start: string) => void;
  newChild: (parent: string) => void;
  setParent: (branch: string) => void;
  setBranchOff: (branch: string, on: boolean) => void;
  intoChildren: (branch: string) => void;
  rename: (branch: string) => void;
  remove: (branch: Branch) => void;
  updateFrom: (base: string) => void;
  pushLater: (branch: string) => void;
  drip: (branch: string) => void;
  redate: (branch: string) => void;
}

export function branchItems(
  b: Branch,
  info: BranchInfo | null,
  github: GithubStatus | null,
  act: BranchActions,
): MenuEntry[] {
  if (!info) return [];
  const head = info.head;
  const def = info.defaultBranch;
  const items: MenuEntry[] = [];
  const mergeInto = (source: string, target: string | null) => {
    if (!target || target === source) return;
    if (items.some((i) => i !== "separator" && i.label === `Merge into ${target}...`)) return;
    items.push({
      label: `Merge into ${target}...`,
      command: `git merge --no-ff ${source} (on ${target})`,
      run: () => act.merge(source, target),
    });
  };
  const pr = prOf(b, info, github);
  if (b.kind === "local") {
    if (!b.isHead) items.push({ label: `Switch to ${b.branch}`, command: `git switch ${b.branch}`, run: () => act.switchTo(b.branch) });
    items.push({ label: "New branch from here...", command: `git branch <name> ${b.branch}`, run: () => act.newBranch(b.branch) });
    items.push({
      label: "New child branch...",
      command: `git branch <name> ${b.branch}; git config branch.<name>.gm-parent ${b.branch}`,
      run: () => act.newChild(b.branch),
    });
    const parent = info.parents?.[b.branch] ?? null;
    // The checked-out feature branch can take in what happened on the default branch.
    const base = info.defaultRemoteBranch ?? def;
    if (b.isHead && def && b.branch !== def && base)
      items.push({
        label: `Update from ${base}...`,
        command: `git merge --no-ff ${base}, or git rebase ${base}`,
        run: () => act.updateFrom(base),
      });
    mergeInto(b.branch, parent);
    mergeInto(b.branch, def);
    mergeInto(b.branch, head);
    items.push("separator");
    if (github?.repo && (!b.upstream || b.ahead > 0))
      items.push({
        label: `Push to ${github.repo.remote}`,
        command: `git push --set-upstream ${github.repo.remote} ${b.branch}`,
        run: () => act.push(b.branch),
      });
    if (!b.upstream || b.ahead > 0) {
      items.push({
        label: "Push later...",
        command: `queued: git push --set-upstream <remote> ${b.branch}`,
        run: () => act.pushLater(b.branch),
      });
      items.push({
        label: "Drip-feed push...",
        command: `queued: git push <remote> <commit>:${b.branch}, one commit at a time`,
        run: () => act.drip(b.branch),
      });
      items.push({
        label: "Spread commit dates...",
        command: "git commit-tree with new dates for the unpushed commits, then git update-ref",
        run: () => act.redate(b.branch),
      });
    }
    if (pr) items.push({ label: `Open pull request #${pr.number}`, command: pr.url, run: () => act.openUrl(pr.url) });
    else if (github?.repo && b.branch !== def)
      items.push({
        label: "Create pull request...",
        command: `POST /repos/${github.repo.owner}/${github.repo.name}/pulls`,
        run: () => act.createPr(b.branch),
      });
    if (b.branch !== def)
      items.push({
        label: "Resplit into new branches...",
        command: "git merge-tree + git commit-tree per commit, then git update-ref",
        run: () => act.resplit(b.branch),
      });
    items.push("separator");
    items.push({
      label: parent ? "Change parent branch..." : "Put under a parent branch...",
      command: `git config branch.${b.branch}.gm-parent <parent>`,
      run: () => act.setParent(b.branch),
    });
    const auto = !!info.branchOff?.includes(b.branch);
    items.push({
      label: auto ? "Commit here directly" : "Let the auto brancher pick branches",
      command: auto ? `git config branch.${b.branch}.gm-branch-off false` : `git config --unset branch.${b.branch}.gm-branch-off`,
      run: () => act.setBranchOff(b.branch, !auto),
    });
    if (b.branch !== def)
      items.push({
        label: "Turn its commits into child branches...",
        command: "git merge-tree + git commit-tree per commit, then a merge commit per child onto where it started",
        run: () => act.intoChildren(b.branch),
      });
    items.push("separator");
    items.push({ label: "Rename...", command: `git branch -m ${b.branch} <new name>`, run: () => act.rename(b.branch) });
    items.push({
      label: "Delete...",
      command: `git branch -D ${b.branch}`,
      danger: true,
      disabled: b.isHead ? `${b.branch} is checked out. Switch to another branch first.` : false,
      run: () => act.remove(b),
    });
  } else {
    if (!info.branches.some((l) => l.kind === "local" && l.branch === b.branch))
      items.push({ label: `Check out as local ${b.branch}`, command: `git switch ${b.branch}`, run: () => act.switchTo(b.branch) });
    items.push({ label: "New branch from here...", command: `git branch <name> ${b.name}`, run: () => act.newBranch(b.name) });
    mergeInto(b.name, head);
    mergeInto(b.name, def);
    if (pr) items.push({ label: `Open pull request #${pr.number}`, command: pr.url, run: () => act.openUrl(pr.url) });
  }
  while (items[items.length - 1] === "separator") items.pop();
  return items;
}

// ----- commit menu -----

export interface CommitActions {
  newBranch: (hash: string) => void;
  move: (row: Row) => void;
  copy: (row: Row) => void;
  reshapeFrom: (hash: string) => void;
  preset: (row: Row, action: "reword" | "squash" | "drop") => void;
  revert: (row: Row) => void;
  reset: (row: Row) => void;
  checkout: (row: Row) => void;
  copyText: (text: string, what: string) => void;
  openUrl: (url: string) => void;
}

/** Why a commit cannot be moved or copied to another branch, or false when it can. */
export function moveCopyBlockers(ctx: CommitContext, busy: boolean): { move: string | false; copy: string | false } {
  const blocked: string | false = busy ? "An operation is in progress. Continue or abort it first." : false;
  const branch = ctx.branch;
  const rewrite: string | false =
    blocked || (!branch ? "HEAD is detached; switch to a branch first." : !ctx.onHead ? `Not a commit of ${branch}.` : false);
  const notShared: string | false = ctx.onDefault ? "Already on the default branch; copy it instead." : false;
  return {
    move: rewrite || notShared || (ctx.merge || ctx.root ? "Merge commits and the first commit cannot be moved." : false),
    copy: blocked || (ctx.merge ? "Merge commits cannot be copied; merge the branch instead." : false),
  };
}

/** Menu for a commit dropped onto a branch. */
export function dropCommitItems(
  hash: string,
  ctx: CommitContext,
  target: string,
  busy: boolean,
  act: { move: () => void; copy: () => void },
): MenuEntry[] {
  const short = hash.slice(0, 7);
  const why = moveCopyBlockers(ctx, busy);
  const same = target === ctx.branch ? `It is already on ${target}.` : false;
  return [
    {
      label: `Move to ${target}`,
      command: `copy ${short} onto ${target} (git merge-tree + git commit-tree), then drop it from ${ctx.branch ?? "here"} (git reset --keep)`,
      disabled: same || why.move,
      run: act.move,
    },
    {
      label: `Copy to ${target}`,
      command: `git cherry-pick ${short} onto ${target} (in memory when it is not checked out)`,
      disabled: why.copy,
      run: act.copy,
    },
  ];
}

export function commitItems(
  row: Row,
  ctx: CommitContext,
  message: string,
  busy: boolean,
  github: GithubStatus | null,
  act: CommitActions,
): MenuEntry[] {
  const short = row.hash.slice(0, 7);
  const branch = ctx.branch;
  const noBranch = "HEAD is detached; switch to a branch first.";
  const blocked = busy ? "An operation is in progress. Continue or abort it first." : false;
  // Rewriting history is limited to the checked-out branch's own commits.
  const rewrite = blocked || (!branch ? noBranch : !ctx.onHead ? `Not a commit of ${branch}.` : false);
  const why = moveCopyBlockers(ctx, busy);
  const items: MenuEntry[] = [
    { label: "Create branch here...", command: `git branch <name> ${short}`, run: () => act.newBranch(row.hash) },
    {
      label: "Move to branch...",
      command: "copy onto the branch (git merge-tree + git commit-tree), then drop it here (git reset --keep)",
      disabled: why.move,
      run: () => act.move(row),
    },
    {
      label: "Copy to branch...",
      command: `git cherry-pick ${short} (in memory when the branch is not checked out)`,
      disabled: why.copy,
      run: () => act.copy(row),
    },
    "separator",
    {
      label: "Reshape from here...",
      command: `git rebase -i ${short}^`,
      disabled: rewrite || (ctx.root ? "The first commit cannot be reshaped." : false),
      run: () => act.reshapeFrom(row.hash),
    },
    {
      label: "Reword...",
      command: `git rebase -i ${short}^ (reword)`,
      disabled: rewrite || (ctx.root ? "The first commit cannot be reshaped." : false),
      run: () => act.preset(row, "reword"),
    },
    {
      label: "Squash into previous",
      command: `git rebase -i ${short}~2 (fixup)`,
      disabled: rewrite || (ctx.root || ctx.merge ? "Needs a previous commit on the same line." : false),
      run: () => act.preset(row, "squash"),
    },
    {
      label: "Drop...",
      command: `git rebase -i ${short}^ (drop)`,
      danger: true,
      disabled: rewrite || (ctx.root ? "The first commit cannot be reshaped." : false),
      run: () => act.preset(row, "drop"),
    },
    "separator",
    {
      label: "Revert...",
      command: `git revert ${ctx.merge ? "-m 1 " : ""}${short}`,
      disabled: blocked || (!branch ? noBranch : false),
      run: () => act.revert(row),
    },
    {
      label: branch ? `Reset ${branch} to here...` : "Reset to here...",
      command: `git reset --mixed ${short}`,
      disabled: rewrite || (ctx.isHead ? `${branch} is already here.` : false),
      run: () => act.reset(row),
    },
    {
      label: "Check out this commit...",
      command: `git switch --detach ${short}`,
      disabled: blocked || (ctx.isHead && !branch ? "Already checked out." : false),
      run: () => act.checkout(row),
    },
    "separator",
    { label: "Copy hash", command: row.hash, run: () => act.copyText(row.hash, "hash") },
    { label: "Copy message", command: message.split("\n")[0], run: () => act.copyText(message, "message") },
  ];
  if (github?.repo)
    items.push({
      label: "Open on GitHub",
      command: `${github.repo.webUrl}/commit/${row.hash}`,
      run: () => act.openUrl(`${github.repo!.webUrl}/commit/${row.hash}`),
    });
  return items;
}
