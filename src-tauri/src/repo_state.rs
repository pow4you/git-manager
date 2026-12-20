//! A repository's own state, as every module that changes it needs to see it: the app's folder
//! in the git dir (`<git dir>/git-manager/`, where undo, the archive and a pending operation
//! live), reading and writing JSON there, the checked-out branch, and whether a rebase, merge,
//! cherry-pick or revert is in progress.
//!
//! These lived in `reshape.rs` and tied 15 modules to the rebase module (backend rework, step 2).

use std::fs;
use std::path::{Path, PathBuf};

use serde::{Deserialize, Serialize};

use crate::git;

/// Now, in unix seconds.
pub(crate) fn now() -> i64 {
    std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map(|d| d.as_secs() as i64)
        .unwrap_or(0)
}

/// An absolute path inside the git dir (`git rev-parse --git-path`), which also works in
/// linked worktrees.
pub(crate) fn git_path(repo: &Path, name: &str) -> Result<PathBuf, String> {
    let p = PathBuf::from(git::run(repo, &["rev-parse", "--git-path", name])?.trim());
    Ok(if p.is_absolute() { p } else { repo.join(p) })
}

/// `<git dir>/git-manager`, where the undo log and pending operation live; created if
/// needed.
pub(crate) fn state_dir(repo: &Path) -> Result<PathBuf, String> {
    let dir = git_path(repo, "git-manager")?;
    fs::create_dir_all(&dir).map_err(|e| e.to_string())?;
    Ok(dir)
}

/// Read a JSON file; None when it is missing or does not parse.
pub(crate) fn read_json<T: for<'de> Deserialize<'de>>(path: &Path) -> Option<T> {
    serde_json::from_str(&fs::read_to_string(path).ok()?).ok()
}

/// Write a value as pretty JSON.
pub(crate) fn write_json<T: Serialize>(path: &Path, value: &T) -> Result<(), String> {
    let text = serde_json::to_string_pretty(value).map_err(|e| e.to_string())?;
    fs::write(path, text).map_err(|e| e.to_string())
}

/// The checked-out branch; an error when HEAD is detached.
pub(crate) fn current_branch(repo: &Path) -> Result<String, String> {
    git::try_run(repo, &["symbolic-ref", "--quiet", "--short", "HEAD"])
        .map(|s| s.trim().to_string())
        .ok_or_else(|| "HEAD is detached. Check out a branch first.".to_string())
}

/// Which operation is in progress: `rebase`, `merge`, `cherry-pick`, `revert` or `none`.
pub(crate) fn kind_in_progress(repo: &Path) -> Result<&'static str, String> {
    let exists = |name: &str| git_path(repo, name).map(|p| p.exists());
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
pub(crate) fn ensure_idle(repo: &Path) -> Result<(), String> {
    match kind_in_progress(repo)? {
        "none" => Ok(()),
        k => Err(format!("A {k} is in progress. Continue or abort it first.")),
    }
}

/// Refuse while tracked files have uncommitted changes.
pub(crate) fn ensure_clean(repo: &Path) -> Result<(), String> {
    let out = git::run(repo, &["status", "--porcelain", "--untracked-files=no"])?;
    if out.trim().is_empty() {
        Ok(())
    } else {
        Err("You have uncommitted changes. Commit them first (or stash them in WebStorm).".into())
    }
}
