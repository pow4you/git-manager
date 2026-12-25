//! Repositories: the list in the switcher, and making, cloning and adding repositories to it.
//! What talks to the host (the Clone dialog's list, publishing, profile pictures) is in [`hub`],
//! clones that hold less than the whole repository in [`cloning`], what the switcher shows of each
//! repository in [`details`], its size and upkeep in [`health`]. See `README.md`.

pub mod cloning;
pub mod details;
pub mod health;
pub mod hub;

use std::path::{Path, PathBuf};

use rusqlite::{Connection, Transaction};
use serde::{Deserialize, Serialize};

use crate::core::git;
use crate::core::repo_ctx::Contexts;
use crate::core::store::{Db, Problem};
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

/// The saved list, by name; empty when nothing was saved yet.
fn load(c: &Connection) -> Result<Vec<RepoEntry>, Problem> {
    let mut q = c.prepare("SELECT path, name FROM repository ORDER BY position")?;
    let rows = q.query_map([], |r| {
        Ok(RepoEntry {
            path: r.get(0)?,
            name: r.get(1)?,
        })
    })?;
    Ok(rows.collect::<rusqlite::Result<_>>()?)
}

/// Make `list` the saved list.
fn write(tx: &Transaction, list: &[RepoEntry]) -> Result<(), Problem> {
    tx.execute("DELETE FROM repository", [])?;
    // The list from before the store may name a folder twice.
    let mut q = tx.prepare("INSERT OR IGNORE INTO repository (path, name) VALUES (?1, ?2)")?;
    for r in list {
        q.execute((&r.path, &r.name))?;
    }
    Ok(())
}

/// The repository list, in `app.db`.
#[derive(Clone)]
pub struct Repositories {
    db: Db,
    contexts: Contexts,
    accounts: Accounts,
}

impl Repositories {
    /// The list in `db`, with the profiles new repositories can use.
    pub fn new(db: Db, contexts: Contexts, accounts: Accounts) -> Self {
        Self {
            db,
            contexts,
            accounts,
        }
    }

    /// The database, with the list from before the store in it.
    fn db(&self) -> Result<&Db, String> {
        self.db
            .import("repos.json", |tx, list: Vec<RepoEntry>| write(tx, &list))?;
        Ok(&self.db)
    }

    /// The saved list, by name; empty when nothing was saved yet.
    pub fn list(&self) -> Result<Vec<RepoEntry>, String> {
        self.db()?.read(load)
    }

    /// Add a folder. Any folder inside a work tree resolves to the work tree's top level.
    pub fn add(&self, folder: impl AsRef<Path>) -> Result<AddedRepo, String> {
        let folder = folder.as_ref();
        if !folder.is_absolute() {
            return Err(format!("\"{}\" is not a full path.", folder.display()));
        }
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
        let repos = self.db()?.change(|tx| {
            let mut repos = load(tx)?;
            if !repos.iter().any(|r| same_path(&r.path, &entry.path)) {
                repos.push(entry.clone());
                repos.sort_by_key(|r| r.name.to_lowercase());
                write(tx, &repos)?;
                log::info!("added repository {}", entry.path);
            }
            Ok(repos)
        })?;
        Ok(AddedRepo { repos, entry })
    }

    /// Drop a repository from the list (its folder is left alone).
    pub fn remove(&self, path: &str) -> Result<Vec<RepoEntry>, String> {
        let repos = self.db()?.change(|tx| {
            let mut repos = load(tx)?;
            repos.retain(|r| !same_path(&r.path, path));
            write(tx, &repos)?;
            Ok(repos)
        })?;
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

/// The folder a path typed or pasted by hand means: without the spaces and quotes around it, and
/// with `~` as the home folder. A path that is there as it stands is left alone.
pub fn typed_folder(typed: &Path) -> PathBuf {
    let home = std::env::var_os("HOME").or_else(|| std::env::var_os("USERPROFILE"));
    typed_in(typed, home.as_deref().map(Path::new))
}

fn typed_in(typed: &Path, home: Option<&Path>) -> PathBuf {
    let Some(text) = typed.to_str().filter(|_| !(typed.is_absolute() && typed.exists())) else {
        return typed.to_path_buf();
    };
    let text = text.trim();
    let quoted = |q: char| text.strip_prefix(q)?.strip_suffix(q);
    let text = quoted('"').or_else(|| quoted('\'')).unwrap_or(text);
    match (text.strip_prefix('~'), home) {
        (Some(""), Some(home)) => home.to_path_buf(),
        (Some(rest), Some(home)) if rest.starts_with(['/', '\\']) => home.join(&rest[1..]),
        _ => PathBuf::from(text),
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
    fn a_typed_path_means_a_folder() {
        let folder = |typed: &str| typed_in(Path::new(typed), Some(Path::new("/home/lea")));
        for typed in ["~/code/app", " /home/lea/code/app\n", "\"/home/lea/code/app\"", "'~/code/app'"] {
            assert_eq!(folder(typed), Path::new("/home/lea/code/app"), "{typed}");
        }
        assert_eq!(folder("~"), Path::new("/home/lea"));
        // Another user's home, and a quote that is part of the name, stay as typed.
        assert_eq!(folder("~kim/app"), Path::new("~kim/app"));
        assert_eq!(folder("/srv/kim's"), Path::new("/srv/kim's"));
    }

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
