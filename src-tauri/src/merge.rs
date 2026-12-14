//! Merge a branch into another with a merge commit (`--no-ff`), and switch branches.
//!
//! When the target is checked out, `git merge --no-ff` runs in the work tree, so conflicts stop
//! it and the operation bar takes over (Continue / Abort). When it is not, the merge is done
//! in memory with `git merge-tree` and the target ref is moved; that path refuses on conflicts
//! and asks to switch to the target first. Both paths are recorded for Undo.

use std::path::Path;

use serde::Serialize;

use crate::git;
use crate::reshape::{
    OperationState, current_branch, ensure_clean, ensure_idle, finish_step, rev, state, track,
};
use crate::resplit::{commit_tree, merge_trees};
use crate::undo::{self, RefChange};

/// What merging one branch into another would do, for the Merge dialog.
#[derive(Serialize, Debug)]
#[serde(rename_all = "camelCase")]
pub struct MergePreview {
    /// The branch to merge, local (`feature`) or remote-tracking (`origin/feature`).
    pub source: String,
    /// The local branch that receives the merge.
    pub target: String,
    /// Commits of `source` that `target` does not have yet.
    pub commits: usize,
    /// `target` already contains every commit of `source`.
    pub already_merged: bool,
    /// Files that would conflict; empty when the merge is clean.
    pub conflicts: Vec<String>,
    /// `target` is checked out, so the merge runs in the work tree (and may stop for conflicts).
    pub target_checked_out: bool,
    /// Default merge commit message.
    pub message: String,
}

/// Full ref of a local (`feature`) or remote-tracking (`origin/feature`) branch.
fn source_ref(repo: &Path, source: &str) -> Result<String, String> {
    for r in [
        format!("refs/heads/{source}"),
        format!("refs/remotes/{source}"),
    ] {
        if rev(repo, &r).is_some() {
            return Ok(r);
        }
    }
    Err(format!("{source} is not a branch."))
}

/// Git's own wording: "Merge branch 'x'", with " into y" unless y is the default branch.
pub(crate) fn default_message(repo: &Path, source_ref: &str, source: &str, target: &str) -> String {
    let what = if source_ref.starts_with("refs/remotes/") {
        format!("Merge remote-tracking branch '{source}'")
    } else {
        format!("Merge branch '{source}'")
    };
    let default = crate::branches::list(repo)
        .ok()
        .and_then(|i| i.default_branch);
    if default.as_deref() == Some(target)
        || (default.is_none() && (target == "main" || target == "master"))
    {
        what
    } else {
        format!("{what} into {target}")
    }
}

/// Count the commits to merge and find conflicts with `git merge-tree`, without touching
/// any ref or the work tree.
pub fn preview(repo: &Path, source: &str, target: &str) -> Result<MergePreview, String> {
    let sref = source_ref(repo, source)?;
    let tref = format!("refs/heads/{target}");
    rev(repo, &tref).ok_or(format!("{target} is not a local branch."))?;
    let commits = git::run(repo, &["rev-list", "--count", &format!("{tref}..{sref}")])?
        .trim()
        .parse()
        .unwrap_or(0);
    let conflicts = if commits == 0 {
        Vec::new()
    } else {
        merge_trees(repo, &tref, &sref, None)?
            .err()
            .unwrap_or_default()
    };
    Ok(MergePreview {
        source: source.to_string(),
        target: target.to_string(),
        commits,
        already_merged: commits == 0,
        conflicts,
        target_checked_out: current_branch(repo).ok().as_deref() == Some(target),
        message: default_message(repo, &sref, source, target),
    })
}

/// Merge `source` into `target` with a merge commit (`--no-ff`), recorded in the undo log.
/// A checked-out target merges in the work tree and may stop for conflicts; any other target
/// merges in memory and refuses when there are conflicts.
pub fn merge(
    repo: &Path,
    source: &str,
    target: &str,
    message: &str,
) -> Result<OperationState, String> {
    ensure_idle(repo)?;
    let p = preview(repo, source, target)?;
    if p.already_merged {
        return Err(format!("{target} already contains everything on {source}."));
    }
    let message = if message.trim().is_empty() {
        p.message.clone()
    } else {
        message.trim().to_string()
    };
    let sref = source_ref(repo, source)?;
    let tref = format!("refs/heads/{target}");
    let before = rev(repo, &tref).unwrap_or_default();
    let label = format!("Merge {source} into {target}");

    if p.target_checked_out {
        ensure_clean(repo)?;
        track(repo, &label, target, &before)?;
        let result = git::run_env(
            repo,
            &["merge", "--no-ff", "--no-edit", "-m", &message, &sref],
            &[("GIT_EDITOR", "true")],
        );
        return finish_step(repo, result);
    }

    if !p.conflicts.is_empty() {
        return Err(format!(
            "Merging {source} into {target} has conflicts in {}. Switch to {target} and merge there to resolve them in WebStorm.",
            p.conflicts.join(", ")
        ));
    }
    let tree = merge_trees(repo, &tref, &sref, None)?
        .map_err(|_| "The merge has conflicts.".to_string())?;
    let source_tip = rev(repo, &sref).unwrap_or_default();
    let new = commit_tree(
        repo,
        &tree,
        &[&before, &source_tip],
        &format!("{message}\n"),
        None,
    )?;
    git::run(
        repo,
        &[
            "update-ref",
            "-m",
            &format!("git-manager: {label}"),
            &tref,
            &new,
            &before,
        ],
    )?;
    undo::record(
        repo,
        &label,
        vec![RefChange::branch(target, Some(before), Some(new))],
    )?;
    state(repo)
}

/// Check out a local branch, or create a local branch tracking `origin/<name>` when only the
/// remote one exists (git's own `switch` guess).
pub fn switch(repo: &Path, branch: &str) -> Result<(), String> {
    ensure_idle(repo)?;
    if let Some(w) = crate::worktrees::checked_out_elsewhere(repo, branch) {
        return Err(format!(
            "{branch} is checked out in the worktree {}. Open that worktree instead, or check out another branch there first.",
            w.path
        ));
    }
    git::run(repo, &["switch", branch]).map(|_| ())
}
