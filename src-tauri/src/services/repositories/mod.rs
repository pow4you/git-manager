//! Repositories: the list in the switcher, and making, cloning and adding repositories to it.
//! What talks to the host (the Clone dialog's list, publishing, profile pictures) is in [`hub`],
//! clones that hold less than the whole repository in [`cloning`]. See `README.md`.

pub mod cloning;
pub mod hub;

use std::fs;
use std::path::{Path, PathBuf};
use std::sync::{Arc, Mutex};

use serde::{Deserialize, Serialize};

use crate::core::repo_ctx::Contexts;
use crate::core::git;
use crate::services::accounts::{self, Accounts, Profile};
use crate::services::forge;

/// One repository in the switcher.
#[derive(Serialize, Deserialize, Clone, Debug)]
pub struct RepoEntry {
    /// The work tree's top-level folder, as git prints it.
    pub path: String,
    /// The folder's name, shown in the switcher.
    pub name: String,
}

/// A repository that was just created or cloned, and the repo list with it.
#[derive(Serialize, Debug)]
pub struct AddedRepo {
    /// The repository list after the change.
    pub repos: Vec<RepoEntry>,
    /// The repository that was added.
    pub entry: RepoEntry,
}

/// What the New repository dialog asks for.
pub struct CreateRequest {
    /// The folder the repository goes in.
    pub parent: PathBuf,
    /// The repository's folder name.
    pub name: String,
    /// The name of GitHub's .gitignore template to add, if any.
    pub gitignore: Option<String>,
    /// Add a README with the name as title.
    pub readme: bool,
    /// Id of the profile whose identity it commits with; None for the one in git's config.
    pub profile: Option<String>,
}

/// What the Clone dialog asks for.
pub struct CloneRequest {
    /// The address to clone.
    pub url: String,
    /// The folder the clone goes in.
    pub parent: PathBuf,
    /// The clone's folder name; empty for the one in the address.
    pub folder: String,
    /// The login to clone with; the profile that has it is applied to the clone.
    pub login: Option<String>,
    /// How much of the repository to clone.
    pub options: cloning::Options,
}

/// The repository list in one config dir (`repos.json`).
#[derive(Clone)]
pub struct Repositories {
    dir: PathBuf,
    contexts: Contexts,
    accounts: Accounts,
    /// Held while the file is read, changed and written, so two changes cannot overlap.
    changing: Arc<Mutex<()>>,
}

impl Repositories {
    /// The list in `dir`, the app's config dir, with the profiles new repositories can use.
    pub fn new(dir: impl Into<PathBuf>, contexts: Contexts, accounts: Accounts) -> Self {
        Self {
            dir: dir.into(),
            contexts,
            accounts,
            changing: Arc::default(),
        }
    }

    fn store(&self) -> PathBuf {
        self.dir.join("repos.json")
    }

    /// The saved list; empty when nothing was saved yet.
    pub fn list(&self) -> Result<Vec<RepoEntry>, String> {
        let path = self.store();
        if !path.exists() {
            return Ok(Vec::new());
        }
        let text = fs::read_to_string(&path).map_err(|e| e.to_string())?;
        serde_json::from_str(&text).map_err(|e| format!("{} is not valid: {e}", path.display()))
    }

    fn save(&self, repos: &[RepoEntry]) -> Result<(), String> {
        fs::create_dir_all(&self.dir).map_err(|e| e.to_string())?;
        let text = serde_json::to_string_pretty(repos).map_err(|e| e.to_string())?;
        fs::write(self.store(), text).map_err(|e| e.to_string())
    }

    /// Add a folder. Any folder inside a work tree resolves to the work tree's top level.
    pub fn add(&self, folder: impl AsRef<Path>) -> Result<AddedRepo, String> {
        let folder = folder.as_ref();
        let top = self
            .contexts
            .get(folder)
            .run(&["rev-parse", "--show-toplevel"])
            .map_err(|e| not_added(&folder.to_string_lossy(), &e))?;
        let top = top.trim().to_string();
        let name = Path::new(&top)
            .file_name()
            .map(|n| n.to_string_lossy().into_owned())
            .unwrap_or_else(|| top.clone());
        let entry = RepoEntry { path: top, name };
        let _changing = self.changing.lock().unwrap_or_else(|e| e.into_inner());
        let mut repos = self.list()?;
        if !repos.iter().any(|r| same_path(&r.path, &entry.path)) {
            repos.push(entry.clone());
            repos.sort_by_key(|r| r.name.to_lowercase());
            self.save(&repos)?;
            log::info!("added repository {}", entry.path);
        }
        Ok(AddedRepo { repos, entry })
    }

    /// Drop a repository from the list (its folder is left alone).
    pub fn remove(&self, path: &str) -> Result<Vec<RepoEntry>, String> {
        let _changing = self.changing.lock().unwrap_or_else(|e| e.into_inner());
        let mut repos = self.list()?;
        repos.retain(|r| !same_path(&r.path, path));
        self.save(&repos)?;
        log::info!("removed repository {path}");
        Ok(repos)
    }

    /// Make a new repository with a first commit and add it to the list.
    pub fn create(&self, r: &CreateRequest) -> Result<AddedRepo, String> {
        let anywhere = self.contexts.anywhere();
        let profile = match &r.profile {
            Some(id) => Some(
                self.accounts
                    .list()?
                    .into_iter()
                    .find(|p| &p.id == id)
                    .ok_or("That profile no longer exists.")?,
            ),
            None => None,
        };
        let gitignore = match r.gitignore.as_deref().filter(|t| !t.is_empty()) {
            Some(t) => Some(hub::gitignore_template(&anywhere, t)?),
            None => None,
        };
        let new = hub::NewRepo {
            parent: &r.parent,
            name: &r.name,
            gitignore: gitignore.as_deref(),
            readme: r.readme,
            identity: profile.as_ref().map(identity),
        };
        self.add(hub::create_repo(&anywhere, &new)?)
    }

    /// Clone a repository, apply the profile of the account it was cloned with, and add it to
    /// the list. [`cloning::cancel`] stops it and removes the half-made folder.
    pub fn clone_repo(
        &self,
        r: &CloneRequest,
        on_progress: &mut dyn FnMut(hub::CloneProgress),
    ) -> Result<AddedRepo, String> {
        let profiles = self.accounts.list()?;
        let anywhere = self.contexts.anywhere();
        let login = r.login.as_deref();
        let path = hub::clone(
            &anywhere,
            &r.parent,
            &r.url,
            &r.folder,
            login,
            &r.options,
            on_progress,
        )?;
        // The clone uses the profile of the account it was cloned with, on the URL's host.
        let host = forge::parse_url(&r.url).map_or_else(|| "github.com".to_string(), |(h, _)| h);
        let used = |p: &&Profile| {
            login.is_some_and(|l| p.login.eq_ignore_ascii_case(l))
                && p.host.eq_ignore_ascii_case(&host)
        };
        if let Some(p) = profiles.iter().find(used) {
            accounts::apply(&self.contexts.get(&path), p)?;
        }
        self.add(path)
    }

    /// The repositories of every profile's account, for the Clone dialog.
    pub fn on_hosts(&self) -> Result<hub::RemoteRepoList, String> {
        let mut logins: Vec<(String, String)> = self
            .accounts
            .list()?
            .into_iter()
            .filter(|p| !p.login.is_empty())
            .map(|p| (p.host.to_lowercase(), p.login))
            .collect();
        logins.sort_by_key(|(h, l)| (h.clone(), l.to_lowercase()));
        logins.dedup_by_key(|(h, l)| (h.clone(), l.to_lowercase()));
        Ok(hub::remote_repos(&self.contexts.anywhere(), &logins))
    }
}

/// What a new repository commits with: name, email, login and the login's host.
fn identity(p: &Profile) -> (&str, &str, &str, &str) {
    (&p.name, &p.email, &p.login, &p.host)
}

/// Whether two top-level paths are the same repo (case ignored on Windows).
fn same_path(a: &str, b: &str) -> bool {
    if cfg!(windows) {
        a.eq_ignore_ascii_case(b)
    } else {
        a == b
    }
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
            not_added(
                &here,
                "fatal: not a git repository (or any of the parent directories): .git"
            )
            .contains("is not a git repository")
        );
        assert!(
            not_added("Z:/no/such/folder", "fatal: cannot change to").ends_with("does not exist.")
        );
    }
}
