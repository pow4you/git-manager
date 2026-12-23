//! Bringing an older version of a change back (M50), all of it or only some of its files, as the
//! next version of the change: the later commits of the branch are put on top of it again.
//!
//! All of it happens in memory first, so a conflict changes nothing. A version made on another
//! base brings only what it changed, as a cherry-pick does. Undo takes it back in one step.

use serde::Serialize;

use crate::core::repo_ctx::RepoCtx;
use crate::core::repo_state::{current_branch, ensure_idle};
use crate::services::branches;
use crate::services::history::versions;
use crate::services::rewrite::in_memory::{Dates, copy_onto, merge_trees, on_tree, pick};
use crate::services::undo::{self, NewTip, RefChange, Rewrite, timeline::{recorder, snapshot::PrivateIndex}};
use crate::services::worktrees::checked_out_elsewhere;

/// What bringing a version back would do.
#[derive(Serialize, Debug, Clone, PartialEq, Default)]
#[serde(rename_all = "camelCase")]
pub struct Outlook {
    /// The branch that moves.
    pub branch: String,
    /// How many commits after it are written again.
    pub later: usize,
    /// How many of the rewritten commits a remote has: they need a force push.
    pub pushed: usize,
    /// Why it cannot be done, if so.
    pub refusal: Option<String>,
}

/// A version to bring back.
pub struct Wanted<'a> {
    /// The commit on a branch that is the change now.
    pub now: &'a str,
    /// The version.
    pub version: &'a str,
    /// Only these files of it; empty for all of it with its message.
    pub files: &'a [String],
}

/// Everything written, before a ref moves.
struct Ready {
    outlook: Outlook,
    /// What the replaced commit is on top of.
    onto: String,
    /// The branch's tip before.
    before: String,
    /// The commit that takes the place of `now`.
    new: String,
    /// The branch's tip after.
    tip: String,
}

/// The local branch to change: the checked-out one when it has the commit, else the first one.
fn branch_of(ctx: &RepoCtx, now: &str) -> Result<String, String> {
    let on = versions::branches_with(ctx, now)?;
    let local: Vec<&str> = on.iter().filter_map(|r| r.strip_prefix("refs/heads/")).collect();
    let here = current_branch(ctx).ok();
    let found = local.iter().find(|b| here.as_deref() == Some(**b)).or(local.first());
    found.map(|b| b.to_string()).ok_or_else(|| "No local branch has this change any more.".into())
}

/// The one parent of a commit.
fn parent(ctx: &RepoCtx, hash: &str) -> Result<String, String> {
    let line = ctx.run(&["rev-list", "--parents", "-n", "1", hash, "--"])?;
    match line.split_whitespace().collect::<Vec<_>>()[..] {
        [_, parent] => Ok(parent.to_string()),
        _ => Err("The first commit and merge commits have no version to bring back.".into()),
    }
}

/// `files` in `from` and not in `tree` are taken over, also when `from` does not have them.
fn with_files(ctx: &RepoCtx, tree: &str, from: &str, files: &[String]) -> Result<String, String> {
    let index = PrivateIndex::new(ctx)?;
    index.run(ctx, &["read-tree", tree])?;
    for file in files {
        let entry = ctx.run(&["ls-tree", "-z", from, "--", &format!(":(literal){file}")])?;
        let line = match entry.trim_end_matches('\0').split_once('\t') {
            Some((about, path)) => format!("{about}\t{path}\0"),
            None => format!("0 {}\t{file}\0", "0".repeat(tree.trim().len())),
        };
        index.with_input(ctx, &["update-index", "-z", "--index-info"], &line)?;
    }
    Ok(index.run(ctx, &["write-tree"])?.trim().to_string())
}

/// Write the change as it would be, and the commits after it.
fn prepare(ctx: &RepoCtx, want: &Wanted) -> Result<Ready, String> {
    let commit = |h: &str| ctx.commit_of(h).ok_or("Git no longer has this version.".to_string());
    let (now, version) = (commit(want.now)?, commit(want.version)?);
    if !versions::same_change(ctx, &now, &version)? {
        return Err("These two commits are not versions of the same change.".into());
    }
    let branch = branch_of(ctx, &now)?;
    if let Some(w) = checked_out_elsewhere(ctx, &branch) {
        return Err(format!("{branch} is checked out in the worktree {}; do it there.", w.path));
    }
    let info = branches::list(ctx)?;
    let default = info.default_remote_branch.map(|b| format!("refs/remotes/{b}"));
    if let Some(on) = default
        && ctx.is_ancestor(&now, &on)?
    {
        return Err("The change is on the default branch of the remote already.".into());
    }
    let before = ctx.branch_tip(&branch)?;
    let range = format!("{now}..{before}");
    if !ctx.run(&["rev-list", "--merges", &range])?.trim().is_empty() {
        return Err(format!("A merge commit follows it on {branch}."));
    }
    let later = ctx.run(&["rev-list", "--reverse", "--topo-order", &range])?;
    let later: Vec<&str> = later.lines().collect();

    let (onto, base) = (parent(ctx, &now)?, parent(ctx, &version)?);
    let conflicts = |files: Vec<String>| {
        format!("The version conflicts with what {branch} has before it, in {}.", files.join(", "))
    };
    let new = if want.files.is_empty() {
        pick(ctx, &version, &onto, Dates::Copied)?.map_err(conflicts)?
    } else {
        // Only these files of the version, so that no other one can conflict.
        let only = with_files(ctx, &format!("{base}^{{tree}}"), &version, want.files)?;
        let only = on_tree(ctx, &version, &only, &base)?;
        let merged = merge_trees(ctx, &onto, &only, Some(&base))?.map_err(conflicts)?;
        let tree = with_files(ctx, &format!("{now}^{{tree}}"), &merged, want.files)?;
        on_tree(ctx, &now, &tree, &onto)?
    };
    let same = |what: &str| ctx.rev(&format!("{new}^{{{what}}}")) == ctx.rev(&format!("{now}^{{{what}}}"));
    let message = |h: &str| ctx.run(&["log", "-1", "--format=%B", h]);
    if new == now || (same("tree") && message(&new)? == message(&now)?) {
        return Err("The change is like that already.".into());
    }
    let tip = copy_onto(ctx, later.iter().copied(), &new, Dates::Copied)?.map_err(|stopped| {
        format!("\"{}\" after it would conflict in {}.", ctx.subject(&stopped.at), stopped.files.join(", "))
    })?;
    let rewritten = format!("{now}^..{before}");
    let count = |args: &[&str]| -> Result<usize, String> { Ok(ctx.run(args)?.trim().parse().unwrap_or(0)) };
    let all = count(&["rev-list", "--count", &rewritten])?;
    let unpushed = count(&["rev-list", "--count", &rewritten, "--not", "--remotes"])?;
    let outlook = Outlook { branch, later: later.len(), pushed: all - unpushed, refusal: None };
    Ok(Ready { outlook, onto, before, new, tip })
}

/// What [`restore`] would do; nothing moves.
pub fn check(ctx: &RepoCtx, want: &Wanted) -> Result<Outlook, String> {
    ensure_idle(ctx)?;
    // A version made a moment ago counts too.
    recorder::catch_up(ctx);
    Ok(match prepare(ctx, want) {
        Ok(ready) => ready.outlook,
        Err(why) => Outlook { refusal: Some(why), ..Outlook::default() },
    })
}

/// Bring a version back. Commits that a remote has are only rewritten with `pushed_too`.
pub fn restore(ctx: &RepoCtx, want: &Wanted, pushed_too: bool) -> Result<String, String> {
    let _lane = ctx.write_lane();
    ensure_idle(ctx)?;
    let Ready { outlook, onto, before, new, tip } = prepare(ctx, want)?;
    let branch = outlook.branch;
    if outlook.pushed > 0 && !pushed_too {
        return Err(format!("{} of the commits are on a remote and would need a force push.", outlook.pushed));
    }
    let number = versions::number_of(ctx, want.version)?.unwrap_or(1);
    let what = match want.files {
        [] => format!("version {number}"),
        [one] => format!("{} from version {number}", one.rsplit('/').next().unwrap_or(one)),
        some => format!("{} files from version {number}", some.len()),
    };
    let label = format!("Restore {what} of \"{}\"", ctx.subject(want.now));
    versions::follow::replaced(ctx, &ctx.commit_of(want.now).unwrap_or_default(), &new);
    let moves = [RefChange::branch(&branch, Some(before.clone()), Some(tip.clone()))];
    let intent = undo::intend(ctx, &label, &moves)?;
    // `reset --keep` refuses rather than overwrite uncommitted changes.
    let moved = match current_branch(ctx).ok() {
        Some(b) if b == branch => ctx.run(&["reset", "--keep", "-q", &tip]).map(|_| ()),
        _ => undo::apply(ctx, &label, &moves),
    };
    let settled = intent.done();
    moved?;
    settled?;
    undo::note_rewrite(ctx, Rewrite { onto, old: before, new: vec![NewTip { branch: branch.clone(), tip }] })?;
    Ok(format!("Restored {what} on {branch}."))
}
