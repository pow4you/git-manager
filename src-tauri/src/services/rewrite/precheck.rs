//! Conflict check before acting (M23): run an operation's steps in memory with
//! `git merge-tree --write-tree` and report the first step that would stop on a conflict,
//! without touching refs, the index or the work tree.
//!
//! Each step is one three-way merge, the same one git runs: a copied (cherry-picked) commit
//! merges its own change onto the new parent, a revert merges the inverse change onto HEAD.
//! Kept commits are written as objects (`commit-tree`) so the next step can build on them;
//! nothing points to them, and `git gc` drops them later.
//!
//! A step after a conflict cannot be checked, since its starting point depends on how the
//! conflict is resolved, so every check stops at the first one.


use serde::Serialize;

use crate::core::repo_ctx::RepoCtx;
use crate::services::rewrite::receipt::{self, Fate};
use crate::services::rewrite::reshape::Step;
use crate::services::rewrite::in_memory::{Dates, merge_trees, pick};

/// The step that would stop on a conflict.
#[derive(Serialize, Debug, Clone, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct StepConflict {
    /// The commit being applied (copied, replayed or reverted).
    pub hash: String,
    /// Its subject line.
    pub subject: String,
    /// The files that would conflict.
    pub files: Vec<String>,
}

/// Where copying or moving one commit onto a branch would stop.
#[derive(Serialize, Debug, Clone, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct TargetCheck {
    /// The branch.
    pub target: String,
    /// Files that conflict when the commit is applied on the branch; empty when it is clean.
    pub files: Vec<String>,
}

/// What moving or copying one commit would run into.
#[derive(Serialize, Debug, Clone, PartialEq, Default)]
#[serde(rename_all = "camelCase")]
pub struct CommitTargetCheck {
    /// One entry per branch asked about.
    pub targets: Vec<TargetCheck>,
    /// Move only: a later commit of the checked-out branch that no longer applies once the
    /// moved commit is taken out (the move refuses then).
    pub replay: Option<StepConflict>,
    /// Move only: why the move refuses whatever the target, as `commits::move_commit` would.
    pub refusal: Option<String>,
}


/// The full hash of a commit, or an error naming what did not resolve.
fn commit(ctx: &RepoCtx, what: &str) -> Result<String, String> {
    ctx.rev(&format!("{what}^{{commit}}")).ok_or_else(|| format!("{what} is not a commit."))
}

/// The parents of a commit.
fn parents(ctx: &RepoCtx, hash: &str) -> Result<Vec<String>, String> {
    let out = ctx.run(&["rev-list", "--parents", "-n", "1", hash])?;
    Ok(out.split_whitespace().skip(1).map(str::to_string).collect())
}

/// Apply `hashes` one after another onto `onto`; the first that conflicts, if any.
fn replay(ctx: &RepoCtx, hashes: &[String], onto: &str) -> Result<Option<StepConflict>, String> {
    let mut tip = onto.to_string();
    for h in hashes {
        match pick(ctx, h, &tip, Dates::Copied)? {
            Ok(next) => tip = next,
            Err(files) => {
                return Ok(Some(StepConflict {
                    hash: h.clone(),
                    subject: ctx.subject(h),
                    files,
                }));
            }
        }
    }
    Ok(None)
}

/// Files that would conflict when `hash` is copied onto each of `targets` (local branches).
/// With `moving`, also the first later commit of the checked-out branch that would no longer
/// apply once `hash` is taken out of it.
pub fn commit_targets(
    ctx: &RepoCtx,
    hash: &str,
    targets: &[String],
    moving: bool,
) -> Result<CommitTargetCheck, String> {
    let hash = commit(ctx, hash)?;
    let ps = parents(ctx, &hash)?;
    if ps.len() != 1 {
        // Merge and root commits cannot be moved or copied; the menu already says so.
        return Ok(CommitTargetCheck::default());
    }
    let mut out = CommitTargetCheck::default();
    for target in targets {
        let Some(tip) = ctx.rev(&format!("refs/heads/{target}")) else {
            continue;
        };
        let files = if ctx.is_ancestor(&hash, &tip).unwrap_or(false) {
            Vec::new()
        } else {
            pick(ctx, &hash, &tip, Dates::Copied)?.err().unwrap_or_default()
        };
        out.targets.push(TargetCheck {
            target: target.clone(),
            files,
        });
    }
    if moving {
        // The same walk as `commits::move_commit`, so both agree on what follows the commit.
        let walk = ctx.run(
            &[
                "rev-list",
                "--reverse",
                "--topo-order",
                "--parents",
                &format!("{hash}..HEAD"),
            ],
        )?;
        let mut later = Vec::new();
        for line in walk.lines() {
            let ids: Vec<&str> = line.split_whitespace().collect();
            if ids.len() > 2 {
                out.refusal =
                    Some("A merge commit follows it on this branch; use Reshape instead.".into());
                return Ok(out);
            }
            if let Some(id) = ids.first() {
                later.push(id.to_string());
            }
        }
        out.replay = replay(ctx, &later, &ps[0])?;
    }
    Ok(out)
}

/// Files that would conflict when `hash` is reverted on the checked-out branch (a merge commit
/// against its first parent, as `git revert -m 1`).
pub fn revert(ctx: &RepoCtx, hash: &str) -> Result<Vec<String>, String> {
    let hash = commit(ctx, hash)?;
    let Some(parent) = parents(ctx, &hash)?.into_iter().next() else {
        // Reverting the first commit removes every file it added; that never conflicts with a
        // three-way merge against the empty tree, but git refuses it anyway.
        return Ok(Vec::new());
    };
    let head = ctx.rev("HEAD").ok_or("No commits yet.")?;
    Ok(merge_trees(ctx, &head, &parent, Some(&hash))?
        .err()
        .unwrap_or_default())
}

/// The first commit `git rebase <other>` would stop on: the checked-out branch's own commits are
/// applied in order onto `other`, without merges and what `other` already has, as git does.
pub fn rebase(ctx: &RepoCtx, other: &str) -> Result<Option<StepConflict>, String> {
    let onto = commit(ctx, other)?;
    let own: Vec<String> = receipt::rebase(ctx, &onto)?
        .commits
        .into_iter()
        .filter(|c| c.fate == Fate::Rewritten)
        .map(|c| c.hash)
        .collect();
    replay(ctx, &own, &onto)
}

/// The first Reshape step that would stop on a conflict: the kept commits are applied in the
/// board's order onto `base`. Squashed commits apply like kept ones (the tree is the same);
/// dropped ones are skipped; a split commit applies whole, as it comes back in parts.
pub fn reshape(ctx: &RepoCtx, base: &str, steps: &[Step]) -> Result<Option<StepConflict>, String> {
    let base = commit(ctx, base)?;
    let kept: Vec<String> = steps
        .iter()
        .filter(|s| s.action != "drop")
        .map(|s| s.hash.clone())
        .collect();
    replay(ctx, &kept, &base)
}
