//! Account profiles (name, email, GitHub login) and which one a repository uses.
//!
//! Profiles are kept in `profiles.json` in the app config dir. Using a profile for a repo writes
//! the repo's own git config: `user.name`, `user.email` and
//! `credential.https://github.com.username`. The last one makes Git Credential Manager pick
//! that GitHub account for pushes and for the token the app uses for the GitHub API, so no
//! secret is stored by the app. The profile a repo uses is not stored separately; it is the
//! profile whose fields match the repo's effective config.

use std::fs;
use std::path::{Path, PathBuf};

use serde::{Deserialize, Serialize};

use crate::git;

pub const CREDENTIAL_KEY: &str = "credential.https://github.com.username";

#[derive(Serialize, Deserialize, Clone, Debug, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct Profile {
    pub id: String,
    /// Short label shown in the toolbar, e.g. "Work" or "Personal".
    pub label: String,
    pub name: String,
    pub email: String,
    /// GitHub login; empty for a profile that only sets name and email.
    #[serde(default)]
    pub login: String,
}

#[derive(Serialize, Debug, Clone, Default)]
#[serde(rename_all = "camelCase")]
pub struct Setting {
    pub value: Option<String>,
    /// `local`, `global`, `system` or `worktree`, as reported by `git config --show-scope`.
    pub scope: Option<String>,
}

#[derive(Serialize, Debug, Default)]
#[serde(rename_all = "camelCase")]
pub struct Identity {
    pub name: Setting,
    pub email: Setting,
    pub login: Setting,
    /// Id of the profile matching name, email and login, if any.
    pub profile: Option<String>,
}

fn store(dir: &Path) -> PathBuf {
    dir.join("profiles.json")
}

pub fn load(dir: &Path) -> Result<Vec<Profile>, String> {
    let path = store(dir);
    if !path.exists() {
        return Ok(Vec::new());
    }
    let text = fs::read_to_string(&path).map_err(|e| e.to_string())?;
    serde_json::from_str(&text).map_err(|e| format!("{} is not valid: {e}", path.display()))
}

fn save(dir: &Path, list: &[Profile]) -> Result<(), String> {
    fs::create_dir_all(dir).map_err(|e| e.to_string())?;
    let text = serde_json::to_string_pretty(list).map_err(|e| e.to_string())?;
    fs::write(store(dir), text).map_err(|e| e.to_string())
}

fn validate(p: &Profile) -> Result<(), String> {
    if p.label.trim().is_empty() {
        return Err("Give the profile a label.".into());
    }
    if p.name.trim().is_empty() {
        return Err("Enter the name used for commits.".into());
    }
    let email = p.email.trim();
    if !email.contains('@') || email.contains(char::is_whitespace) {
        return Err("Enter the email address used for commits.".into());
    }
    let login = p.login.trim();
    if !login.chars().all(|c| c.is_ascii_alphanumeric() || c == '-') || login.starts_with('-') {
        return Err(format!("\"{login}\" is not a GitHub login."));
    }
    Ok(())
}

/// Add a profile (empty id) or replace the one with the same id.
pub fn upsert(dir: &Path, mut p: Profile) -> Result<Vec<Profile>, String> {
    validate(&p)?;
    p.label = p.label.trim().to_string();
    p.name = p.name.trim().to_string();
    p.email = p.email.trim().to_string();
    p.login = p.login.trim().to_string();
    let mut list = load(dir)?;
    if p.id.is_empty() {
        let next = list
            .iter()
            .filter_map(|x| x.id.strip_prefix('p')?.parse::<u32>().ok())
            .max()
            .unwrap_or(0)
            + 1;
        p.id = format!("p{next}");
        list.push(p);
    } else {
        let slot = list
            .iter_mut()
            .find(|x| x.id == p.id)
            .ok_or("That profile no longer exists.")?;
        *slot = p;
    }
    save(dir, &list)?;
    Ok(list)
}

pub fn delete(dir: &Path, id: &str) -> Result<Vec<Profile>, String> {
    let mut list = load(dir)?;
    list.retain(|p| p.id != id);
    save(dir, &list)?;
    Ok(list)
}

fn setting(repo: &Path, key: &str) -> Setting {
    let Some(out) = git::try_run(repo, &["config", "--show-scope", "--get", key]) else {
        return Setting::default();
    };
    let line = out.trim_end_matches(['\r', '\n']);
    match line.split_once('\t') {
        Some((scope, value)) => Setting {
            value: Some(value.to_string()),
            scope: Some(scope.to_string()),
        },
        None => Setting {
            value: Some(line.to_string()),
            scope: None,
        },
    }
}

pub fn identity(repo: &Path, profiles: &[Profile]) -> Identity {
    let mut id = Identity {
        name: setting(repo, "user.name"),
        email: setting(repo, "user.email"),
        login: setting(repo, CREDENTIAL_KEY),
        profile: None,
    };
    let eq = |s: &Setting, v: &str| s.value.as_deref().unwrap_or("") == v;
    id.profile = profiles
        .iter()
        .find(|p| eq(&id.name, &p.name) && eq(&id.email, &p.email) && eq(&id.login, &p.login))
        .map(|p| p.id.clone());
    id
}

/// Make the repo use the profile: written to the repo's own config, so other repos keep theirs.
pub fn apply(repo: &Path, p: &Profile) -> Result<(), String> {
    git::run(repo, &["config", "--local", "user.name", &p.name])?;
    git::run(repo, &["config", "--local", "user.email", &p.email])?;
    if p.login.is_empty() {
        // Exit code 5 means the key was not set; nothing to remove.
        let _ = git::run(repo, &["config", "--local", "--unset", CREDENTIAL_KEY]);
    } else {
        git::run(repo, &["config", "--local", CREDENTIAL_KEY, &p.login])?;
    }
    Ok(())
}
