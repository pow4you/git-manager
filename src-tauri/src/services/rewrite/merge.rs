//! Merge a branch into another with a merge commit (`--no-ff`), and switch branches.
//!
//! When the target is checked out, `git merge --no-ff` runs in the work tree, so conflicts stop
//! it and the operation bar takes over (Continue / Abort). When it is not, the merge is done
//! in memory with `git merge-tree` and the target ref is moved; that path refuses on conflicts
//! and asks to switch to the target first. Both paths are recorded for Undo.


use serde::Serialize;

use crate::core::repo_ctx::RepoCtx;
use crate::services::rewrite::reshape::{OperationState, finish_start, state, track};
use crate::core::repo_state::{current_branch, ensure_clean, ensure_idle};
use crate::services::rewrite::in_memory::{commit_tree, merge_trees};
use crate::services::undo::{self, RefChange, timeline};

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
fn source_ref(ctx: &RepoCtx, source: &str) -> Result<String, String> {
    for r in [
        format!("refs/heads/{source}"),
        format!("refs/remotes/{source}"),
    ] {
        if ctx.rev(&r).is_some() {
            return Ok(r);
        }
    }
    Err(format!("{source} is not a branch."))
}

/// Git's own wording: "Merge branch 'x'", with " into y" unless y is the default branch.
pub(crate) fn default_message(ctx: &RepoCtx, source_ref: &str, source: &str, target: &str) -> String {
    let what = if source_ref.starts_with("refs/remotes/") {
        format!("Merge remote-tracking branch '{source}'")
    } else {
        format!("Merge branch '{source}'")
    };
    let default = crate::services::branches::list(ctx)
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
pub fn preview(ctx: &RepoCtx, source: &str, target: &str) -> Result<MergePreview, String> {
    let sref = source_ref(ctx, source)?;
    let tref = format!("refs/heads/{target}");
    ctx.rev(&tref).ok_or(format!("{target} is not a local branch."))?;
    let commits = ctx.run(&["rev-list", "--count", &format!("{tref}..{sref}")])?
        .trim()
        .parse()
        .unwrap_or(0);
    let conflicts = if commits == 0 {
        Vec::new()
    } else {
        merge_trees(ctx, &tref, &sref, None)?
            .err()
            .unwrap_or_default()
    };
    Ok(MergePreview {
        source: source.to_string(),
        target: target.to_string(),
        commits,
        already_merged: commits == 0,
        conflicts,
        target_checked_out: current_branch(ctx).ok().as_deref() == Some(target),
        message: default_message(ctx, &sref, source, target),
    })
}

/// Merge `source` into `target` with a merge commit (`--no-ff`), recorded in the undo log.
/// A checked-out target merges in the work tree and may stop for conflicts; any other target
/// merges in memory and refuses when there are conflicts.
pub fn merge(
    ctx: &RepoCtx,
    source: &str,
    target: &str,
    message: &str,
) -> Result<OperationState, String> {
    let _lane = ctx.write_lane();
    ensure_idle(ctx)?;
    let p = preview(ctx, source, target)?;
    if p.already_merged {
        return Err(format!("{target} already contains everything on {source}."));
    }
    let message = if message.trim().is_empty() {
        p.message.clone()
    } else {
        message.trim().to_string()
    };
    let sref = source_ref(ctx, source)?;
    let tref = format!("refs/heads/{target}");
    let before = ctx.rev(&tref).unwrap_or_default();
    let label = format!("Merge {source} into {target}");

    if p.target_checked_out {
        ensure_clean(ctx)?;
        track(ctx, &label, target, &before)?;
        let result = ctx.run_env(
            &["merge", "--no-ff", "--no-edit", "-m", &message, &sref],
            &[("GIT_EDITOR", "true")],
        );
        return finish_start(ctx, result);
    }

    if !p.conflicts.is_empty() {
        return Err(format!(
            "Merging {source} into {target} has conflicts in {}. Switch to {target} and merge there to resolve them.",
            p.conflicts.join(", ")
        ));
    }
    let tree = merge_trees(ctx, &tref, &sref, None)?
        .map_err(|_| "The merge has conflicts.".to_string())?;
    let source_tip = ctx.rev(&sref).unwrap_or_default();
    let new = commit_tree(
        ctx,
        &tree,
        &[&before, &source_tip],
        &format!("{message}\n"),
    )?;
    undo::move_refs(ctx, &label, vec![RefChange::branch(target, Some(before), Some(new))])?;
    state(ctx)
}

/// Check out a local branch, or create a local branch tracking `origin/<name>` when only the
/// remote one exists (git's own `switch` guess).
pub fn switch(ctx: &RepoCtx, branch: &str) -> Result<(), String> {
    let _lane = ctx.write_lane();
    ensure_idle(ctx)?;
    if let Some(w) = crate::services::worktrees::checked_out_elsewhere(ctx, branch) {
        return Err(format!(
            "{branch} is checked out in the worktree {}. Open that worktree instead, or check out another branch there first.",
            w.path
        ));
    }
    timeline::operation(ctx, &format!("Switch to {branch}"), || ctx.run(&["switch", branch]).map(|_| ()))
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::core::repo_state::kind_in_progress;
    use crate::services::rewrite::reshape::PUT_BACK;
    use crate::checks::test_git::{set_author, sh};

    /// `main` and `side`, each with a commit of its own in the same file or in another one.
    fn repo(name: &str, same_file: bool) -> std::path::PathBuf {
        let dir = std::env::temp_dir().join(format!("git-manager-merge-{}-{name}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).unwrap();
        let commit = |file: &str, text: &str| {
            std::fs::write(dir.join(file), text).unwrap();
            sh(&dir, &["add", "."]);
            sh(&dir, &["commit", "-q", "-m", text]);
        };
        sh(&dir, &["init", "-q", "-b", "main"]);
        set_author(&dir);
        commit("a.txt", "first");
        sh(&dir, &["switch", "-q", "-c", "side"]);
        commit(if same_file { "a.txt" } else { "b.txt" }, "theirs");
        sh(&dir, &["switch", "-q", "main"]);
        commit("a.txt", "ours");
        dir
    }

    #[test]
    fn a_merge_that_fails_is_put_back_and_one_with_conflicts_waits() {
        let dir = repo("hook", false);
        let ctx = RepoCtx::open(&dir);
        let before = sh(&dir, &["rev-parse", "HEAD"]);
        // The commit cannot be signed, on any system.
        sh(&dir, &["config", "commit.gpgSign", "true"]);
        sh(&dir, &["config", "gpg.program", "git-manager-no-such-program"]);
        let err = merge(&ctx, "side", "main", "").unwrap_err();
        assert_eq!(err.lines().last(), Some(PUT_BACK), "{err}");
        assert_eq!(kind_in_progress(&ctx).unwrap(), "none");
        assert_eq!(sh(&dir, &["rev-parse", "HEAD"]), before);
        assert_eq!(sh(&dir, &["status", "--porcelain"]), "");
        assert!(!dir.join("b.txt").exists());

        let dir = repo("conflict", true);
        let ctx = RepoCtx::open(&dir);
        let paused = merge(&ctx, "side", "main", "").unwrap();
        assert_eq!(paused.conflicted.len(), 1);
        assert_eq!(kind_in_progress(&ctx).unwrap(), "merge");
    }
}
