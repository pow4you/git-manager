//! The list of repositories shown in the repo switcher, persisted as JSON in the app config dir.

use std::fs;
use std::path::{Path, PathBuf};

use serde::{Deserialize, Serialize};
use tauri::{AppHandle, Manager};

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
    let top = git::run(Path::new(folder), &["rev-parse", "--show-toplevel"])
        .map_err(|_| format!("{folder} is not inside a git repository"))?;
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

/// Drop a repository from the list (its folder is left alone).
pub fn remove(app: &AppHandle, path: &str) -> Result<Vec<RepoEntry>, String> {
    let mut repos = load(app)?;
    repos.retain(|r| !same_path(&r.path, path));
    save(app, &repos)?;
    log::info!("removed repository {path}");
    Ok(repos)
}
