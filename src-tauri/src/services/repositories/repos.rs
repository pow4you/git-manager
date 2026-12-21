//! The list of repositories shown in the repo switcher, persisted as JSON in the app config dir.

use std::fs;
use std::path::{Path, PathBuf};

use serde::{Deserialize, Serialize};
use tauri::{AppHandle, Manager};

use crate::core::repo_ctx::RepoCtx;
use crate::git;

/// One repository in the switcher.
#[derive(Serialize, Deserialize, Clone, Debug)]
pub struct RepoEntry {
    /// The work tree's top-level folder, as git prints it.
    pub path: String,
    /// The folder's name, shown in the switcher.
    pub name: String,
}

/// `repos.json` in the app config dir, creating the dir if needed.
fn store_path(app: &AppHandle) -> Result<PathBuf, String> {
    let dir = app.path().app_config_dir().map_err(|e| e.to_string())?;
    fs::create_dir_all(&dir).map_err(|e| e.to_string())?;
    Ok(dir.join("repos.json"))
}

/// The saved list; empty when nothing was saved yet.
pub fn load(app: &AppHandle) -> Result<Vec<RepoEntry>, String> {
    let path = store_path(app)?;
    if !path.exists() {
        return Ok(Vec::new());
    }
    let text = fs::read_to_string(&path).map_err(|e| e.to_string())?;
    serde_json::from_str(&text).map_err(|e| format!("{} is not valid: {e}", path.display()))
}

/// Write the list.
fn save(app: &AppHandle, repos: &[RepoEntry]) -> Result<(), String> {
    let text = serde_json::to_string_pretty(repos).map_err(|e| e.to_string())?;
    fs::write(store_path(app)?, text).map_err(|e| e.to_string())
}

/// Whether two top-level paths are the same repo (case ignored on Windows).
fn same_path(a: &str, b: &str) -> bool {
    if cfg!(windows) {
        a.eq_ignore_ascii_case(b)
    } else {
        a == b
    }
}

/// Add a folder. Any folder inside a work tree resolves to the work tree's top level.
pub fn add(app: &AppHandle, folder: &str) -> Result<Vec<RepoEntry>, String> {
    add_entry(app, folder).map(|(list, _)| list)
}

/// `add`, also returning the entry for the folder.
pub fn add_entry(app: &AppHandle, folder: &str) -> Result<(Vec<RepoEntry>, RepoEntry), String> {
    let top = RepoCtx::open(folder).run(&["rev-parse", "--show-toplevel"])
        .map_err(|e| not_added(folder, &e))?;
    let top = top.trim().to_string();
    let name = Path::new(&top)
        .file_name()
        .map(|n| n.to_string_lossy().into_owned())
        .unwrap_or_else(|| top.clone());
    let entry = RepoEntry { path: top, name };
    let mut repos = load(app)?;
    if !repos.iter().any(|r| same_path(&r.path, &entry.path)) {
        repos.push(entry.clone());
        repos.sort_by_key(|r| r.name.to_lowercase());
        save(app, &repos)?;
        log::info!("added repository {}", entry.path);
    }
    Ok((repos, entry))
}

/// Why `folder` could not be added, from git's error: only "not a git repository" says the
/// folder holds none; a missing git or a folder git refuses to open says so instead.
fn not_added(folder: &str, err: &str) -> String {
    if git::not_started(err) {
        err.to_string()
    } else if err.contains("dubious ownership") {
        // Git names the command itself, with the repository's top folder.
        let fix = err
            .lines()
            .map(str::trim)
            .find(|l| l.starts_with("git config --global --add safe.directory"))
            .map(str::to_string)
            .unwrap_or_else(|| {
                let path = folder.replace('\\', "/");
                format!("git config --global --add safe.directory \"{path}\"")
            });
        format!(
            "Git refuses to open {folder} because the folder belongs to another user account \
             (common on a second drive or after reinstalling the system). If you trust it, run \
             this once in a terminal, then add it again:\n{fix}"
        )
    } else if !Path::new(folder).is_dir() {
        format!("{folder} does not exist.")
    } else if err.contains("not a git repository") {
        format!("{folder} is not a git repository (no .git folder in it or above it).")
    } else {
        err.to_string()
    }
}

/// Drop a repository from the list (its folder is left alone).
pub fn remove(app: &AppHandle, path: &str) -> Result<Vec<RepoEntry>, String> {
    let mut repos = load(app)?;
    repos.retain(|r| !same_path(&r.path, path));
    save(app, &repos)?;
    log::info!("removed repository {path}");
    Ok(repos)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn says_why_a_folder_was_not_added() {
        let here = std::env::temp_dir().to_string_lossy().into_owned();
        // A missing git is not "not a repository".
        assert_eq!(not_added(&here, git::NOT_INSTALLED), git::NOT_INSTALLED);
        let dubious = "fatal: detected dubious ownership in repository at 'D:/P'\nTo add an exception for this directory, call:\n\n\tgit config --global --add safe.directory D:/P";
        assert!(
            not_added(&here, dubious).ends_with("\ngit config --global --add safe.directory D:/P")
        );
        assert!(
            not_added(&here, "fatal: not a git repository (or any of the parent directories): .git")
                .contains("is not a git repository")
        );
        assert!(not_added("Z:/no/such/folder", "fatal: cannot change to").ends_with("does not exist."));
    }
}
