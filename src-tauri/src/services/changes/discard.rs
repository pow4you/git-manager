//! Discarding uncommitted changes (M42): files go back to the last commit, and untracked files are
//! deleted. [`preview`] lists exactly what goes, and [`discard`] keeps it: git puts the changes in
//! a stash, which moves to the Archive at once; Undo brings it back too.
//!
//! The list comes from `git status` with every untracked file on its own, which is what
//! `git stash push --include-untracked` takes. Ignored files, and other repositories inside this
//! one, are left alone (`git clean -n` leaves both out too).

use serde::Serialize;

use crate::core::repo_ctx::RepoCtx;
use crate::core::repo_state::ensure_idle;
use crate::services::changes::{FileStatus, status};
use crate::services::sync::{Stash, stash_drop, stash_list};
use crate::services::undo;

/// What discarding would do.
#[derive(Serialize, Debug, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct DiscardPreview {
    /// Tracked files that go back to the last commit; one that was only added is deleted.
    pub tracked: Vec<FileStatus>,
    /// Files git has no copy of, which are deleted.
    pub untracked: Vec<FileStatus>,
    /// Folders that are repositories of their own; they stay.
    pub kept: Vec<String>,
}

/// What discarding `paths` would do; every change when there are none.
pub fn preview(ctx: &RepoCtx, paths: &[String]) -> Result<DiscardPreview, String> {
    let picked = |f: &FileStatus| {
        paths.is_empty() || paths.iter().any(|p| *p == f.path || Some(p) == f.old_path.as_ref())
    };
    let mut out = DiscardPreview { tracked: Vec::new(), untracked: Vec::new(), kept: Vec::new() };
    for f in status(ctx)?.into_iter().filter(picked) {
        // Git lists a repository inside this one as a folder.
        if f.path.ends_with('/') {
            out.kept.push(f.path);
        } else if f.untracked {
            out.untracked.push(f);
        } else {
            out.tracked.push(f);
        }
    }
    Ok(out)
}

/// Discard the changes in `paths`, which are the ones the preview showed; none is an error, so an
/// empty list never means everything. Returns the stash that keeps them, already off the list.
pub fn discard(ctx: &RepoCtx, paths: &[String]) -> Result<Stash, String> {
    let _lane = ctx.write_lane();
    ensure_idle(ctx)?;
    if paths.is_empty() {
        return Err("There is nothing to discard.".into());
    }
    let going = preview(ctx, paths)?;
    let files: Vec<&FileStatus> = going.tracked.iter().chain(&going.untracked).collect();
    let first = files.first().ok_or("Those files have no changes any more.")?;
    let message = match files.len() {
        1 => format!("Discarded {}", first.path),
        n => format!("Discarded {} and {} more", first.path, n - 1),
    };
    let mut names = String::new();
    for f in &files {
        for p in std::iter::once(&f.path).chain(&f.old_path) {
            names.push_str(p);
            names.push('\0');
        }
    }
    undo::timeline::before(ctx);
    // Git refuses to stash a path that the index does not have: a staged deletion, or the old name
    // of a staged rename. Unstaged, it is a file missing from the work tree, which it does take.
    let mut unstage: Vec<String> = Vec::new();
    for f in &files {
        match f.index.as_str() {
            "D" => unstage.push(f.path.clone()),
            "R" => unstage.extend(f.old_path.clone()),
            _ => {}
        }
    }
    if !unstage.is_empty() {
        let list = unstage.join("\0");
        let args = ["reset", "-q", "--pathspec-from-file=-", "--pathspec-file-nul"];
        ctx.run_with_input_env(&args, list.as_bytes(), &[("GIT_LITERAL_PATHSPECS", "1")])?;
    }
    let top = |ctx: &RepoCtx| ctx.rev("refs/stash");
    let before = top(ctx);
    let mut args = vec!["stash", "push", "--quiet"];
    if !going.untracked.is_empty() {
        args.push("--include-untracked");
    }
    args.extend(["-m", &message, "--pathspec-from-file=-", "--pathspec-file-nul"]);
    ctx.run_with_input_env(&args, names.as_bytes(), &[("GIT_LITERAL_PATHSPECS", "1")])?;
    let made = top(ctx).filter(|now| Some(now) != before.as_ref()).ok_or("Git kept nothing, so nothing was discarded.")?;
    let stash = stash_list(ctx)?.into_iter().find(|s| s.hash == made).ok_or("The stash was not created.")?;
    let kept = stash_drop(ctx, &stash.hash)?;
    undo::record_discard(ctx, &message, &kept.hash)?;
    Ok(kept)
}
