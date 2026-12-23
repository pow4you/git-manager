//! A repository's own state, as every module that changes it needs to see it: the app's folder
//! in the git dir ([`RepoCtx::state_dir`]), reading and writing JSON there, the checked-out
//! branch, whether a rebase, merge, cherry-pick or revert is in progress, and lock files left
//! behind.
//!
//! These lived in `reshape.rs` and tied 15 modules to the rebase module (backend rework, step 2).

use std::fs;
use std::path::{Path, PathBuf};
use std::time::Duration;

use serde::{Deserialize, Serialize};

use crate::core::repo_ctx::RepoCtx;

/// Now, in unix seconds.
pub(crate) fn now() -> i64 {
    std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map(|d| d.as_secs() as i64)
        .unwrap_or(0)
}

/// An absolute path inside the git dir, a linked worktree's own one there. For the files git
/// keeps per work tree (the index, `*_HEAD`, `rebase-merge/`) and the app's own; `refs/`,
/// `info/` and the like are shared and live in the common dir.
pub(crate) fn git_path(ctx: &RepoCtx, name: &str) -> Result<PathBuf, String> {
    Ok(ctx.git_dir()?.join(name))
}

/// Read a JSON file; None when it is missing or does not parse.
pub(crate) fn read_json<T: for<'de> Deserialize<'de>>(path: &Path) -> Option<T> {
    serde_json::from_str(&fs::read_to_string(path).ok()?).ok()
}

/// Write a value as pretty JSON. The file is replaced in one step, so that a read meanwhile, or the
/// app stopping halfway, never finds half of it.
pub(crate) fn write_json<T: Serialize>(path: &Path, value: &T) -> Result<(), String> {
    let text = serde_json::to_string_pretty(value).map_err(|e| e.to_string())?;
    let new = path.with_extension("json.new");
    fs::write(&new, text).map_err(|e| e.to_string())?;
    fs::rename(&new, path).map_err(|e| e.to_string())
}

/// The checked-out branch; an error when HEAD is detached.
pub(crate) fn current_branch(ctx: &RepoCtx) -> Result<String, String> {
    ctx.try_run(&["symbolic-ref", "--quiet", "--short", "HEAD"])
        .map(|s| s.trim().to_string())
        .ok_or_else(|| "HEAD is detached. Check out a branch first.".to_string())
}

/// Which operation is in progress: `rebase`, `merge`, `cherry-pick`, `revert` or `none`.
pub(crate) fn kind_in_progress(ctx: &RepoCtx) -> Result<&'static str, String> {
    let exists = |name: &str| git_path(ctx, name).map(|p| p.exists());
    Ok(if exists("rebase-merge")? || exists("rebase-apply")? {
        "rebase"
    } else if exists("MERGE_HEAD")? {
        "merge"
    } else if exists("CHERRY_PICK_HEAD")? {
        "cherry-pick"
    } else if exists("REVERT_HEAD")? {
        "revert"
    } else {
        "none"
    })
}

/// Refuse while a rebase, merge, cherry-pick or revert is in progress.
pub(crate) fn ensure_idle(ctx: &RepoCtx) -> Result<(), String> {
    match kind_in_progress(ctx)? {
        "none" => Ok(()),
        k => Err(format!("A {k} is in progress. Continue or abort it first.")),
    }
}

/// Refuse while tracked files have uncommitted changes.
pub(crate) fn ensure_clean(ctx: &RepoCtx) -> Result<(), String> {
    let out = ctx.run(&["status", "--porcelain", "--untracked-files=no"])?;
    if out.trim().is_empty() {
        Ok(())
    } else {
        Err("You have uncommitted changes. Commit them first (or stash them in WebStorm).".into())
    }
}

/// Remove a lock file a git program that stopped left behind (Remove lock file, on an error
/// with [`LOCKED`](crate::core::git::LOCKED)). Only a `.lock` file in this repository's git
/// directories, and not one written in the last few seconds: that one belongs to a program
/// still running.
pub(crate) fn remove_lock(ctx: &RepoCtx, lock: &Path) -> Result<(), String> {
    let dirs = ctx.run(&["rev-parse", "--path-format=absolute", "--git-dir", "--git-common-dir"])?;
    let inside = |dir: &str| {
        let dir = std::fs::canonicalize(dir.trim()).ok();
        let lock = std::fs::canonicalize(lock).ok();
        matches!((dir, lock), (Some(d), Some(l)) if l.starts_with(&d))
    };
    if lock.extension().is_none_or(|e| e != "lock") || !dirs.lines().any(inside) {
        return Err(format!("{} is not a lock file of this repository.", lock.display()));
    }
    let age = std::fs::metadata(lock)
        .and_then(|m| m.modified())
        .ok()
        .and_then(|t| t.elapsed().ok())
        .unwrap_or_default();
    if age < Duration::from_secs(3) {
        return Err("A git program is using the repository right now. Try again in a moment.".into());
    }
    std::fs::remove_file(lock).map_err(|e| format!("Could not remove {}: {e}", lock.display()))?;
    log::warn!("removed the lock file {} that a git program left behind", lock.display());
    Ok(())
}
