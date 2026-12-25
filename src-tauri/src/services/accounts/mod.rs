//! Account profiles (name, email, a GitHub or GitLab login) and which one a repository uses.
//!
//! Profiles are kept in `app.db`. Using a profile for a repo writes
//! the repo's own git config: `user.name`, `user.email` and `credential.https://<host>.username`.
//! The last one makes Git Credential Manager pick that account for pushes and for the token the
//! app uses for the forge's API, so no secret is stored by the app. The profile a repo uses is
//! not stored separately; it is the profile whose fields match the repo's effective config.
//!
//! [`Accounts`] is the saved profiles. What reads or writes a repository's
//! config takes its `&RepoCtx`. Signing in to a new account is in [`sign_in`].

pub mod keep;
pub mod oauth;
pub mod platforms;
pub mod problem;
pub mod sign_in;

use rusqlite::{Connection, Transaction};
use serde::{Deserialize, Serialize};

use crate::core::repo_ctx::{Contexts, RepoCtx};
use crate::core::store::{Db, Problem};
use crate::services::forge::{self, auth::credential_key};
use sign_in::valid_login;

/// The host of profiles saved before GitLab support.
fn github_com() -> String {
    "github.com".into()
}

/// A named identity: the name and email commits use, and optionally a login on a forge.
#[derive(Serialize, Deserialize, Clone, Debug, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct Profile {
    /// Stable id; empty for a profile that is not saved yet.
    pub id: String,
    /// Short label shown in the toolbar, e.g. "Work" or "Personal".
    pub label: String,
    /// `user.name` for commits.
    pub name: String,
    /// `user.email` for commits.
    pub email: String,
    /// GitHub or GitLab login; empty for a profile that only sets name and email.
    #[serde(default)]
    pub login: String,
    /// The host the login is on, e.g. `github.com` or `gitlab.com`.
    #[serde(default = "github_com")]
    pub host: String,
}

/// A git config value and the scope it comes from.
#[derive(Serialize, Debug, Clone, Default)]
#[serde(rename_all = "camelCase")]
pub struct Setting {
    /// The value; None when the key is not set anywhere.
    pub value: Option<String>,
    /// `local`, `global`, `system` or `worktree`, as reported by `git config --show-scope`.
    pub scope: Option<String>,
}

/// The identity a repository commits with, read from git config.
#[derive(Serialize, Debug, Default)]
#[serde(rename_all = "camelCase")]
pub struct Identity {
    /// `user.name`.
    pub name: Setting,
    /// `user.email`.
    pub email: Setting,
    /// The login (the credential username for `host`).
    pub login: Setting,
    /// The host whose login is read: the repository's forge, else github.com.
    pub host: String,
    /// Id of the profile matching name, email and login, if any.
    pub profile: Option<String>,
}

/// The saved profiles, in the order they were added; empty when none were saved yet.
fn load(c: &Connection) -> Result<Vec<Profile>, Problem> {
    let mut q = c.prepare(
        "SELECT id, label, name, email, login, host FROM profile ORDER BY position",
    )?;
    let rows = q.query_map([], |r| {
        Ok(Profile {
            id: r.get(0)?,
            label: r.get(1)?,
            name: r.get(2)?,
            email: r.get(3)?,
            login: r.get(4)?,
            host: r.get(5)?,
        })
    })?;
    Ok(rows.collect::<rusqlite::Result<_>>()?)
}

/// Make `list` the saved profiles.
fn write(tx: &Transaction, list: &[Profile]) -> Result<(), Problem> {
    tx.execute("DELETE FROM profile", [])?;
    let mut q = tx.prepare(
        "INSERT INTO profile (id, label, name, email, login, host)
         VALUES (?1, ?2, ?3, ?4, ?5, ?6)",
    )?;
    for p in list {
        q.execute((&p.id, &p.label, &p.name, &p.email, &p.login, &p.host))?;
    }
    Ok(())
}

/// Check that a profile has a label, a name and a plausible email.
fn validate(ctx: &RepoCtx, p: &Profile) -> Result<(), String> {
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
    if !login.is_empty() && !valid_login(login) {
        return Err(format!("\"{login}\" is not a login."));
    }
    let host = p.host.trim();
    if !login.is_empty() && platforms::software(ctx, host).is_none() {
        return Err(format!(
            "{host} is not a known host. Add it under Settings, General, Your own servers."
        ));
    }
    Ok(())
}

/// The saved profiles, in `app.db`.
#[derive(Clone)]
pub struct Accounts {
    db: Db,
    /// For the hosts Settings names (see [`forge::kind_of`]).
    contexts: Contexts,
}

impl Accounts {
    /// The profiles in `db`.
    pub fn new(db: Db, contexts: Contexts) -> Self {
        Self { db, contexts }
    }

    /// The database, with the profiles from before the store in it.
    fn db(&self) -> Result<&Db, String> {
        self.db
            .import("profiles.json", |tx, list: Vec<Profile>| write(tx, &list))?;
        Ok(&self.db)
    }

    /// The saved profiles; empty when none were saved yet.
    pub fn list(&self) -> Result<Vec<Profile>, String> {
        self.db()?.read(load)
    }

    /// The ids of the profiles whose account is signed in.
    pub fn signed_in(&self, ctx: &RepoCtx) -> Result<Vec<String>, String> {
        let mut list = self.list()?;
        list.retain(|p| !p.login.is_empty() && keep::signed_in(ctx, &p.host, &p.login));
        Ok(list.into_iter().map(|p| p.id).collect())
    }

    /// Change the list and write it; returns the new list.
    fn change(
        &self,
        f: impl FnOnce(&mut Vec<Profile>) -> Result<(), String>,
    ) -> Result<Vec<Profile>, String> {
        self.db()?.change(|tx| {
            let mut list = load(tx)?;
            f(&mut list)?;
            write(tx, &list)?;
            Ok(list)
        })
    }

    /// Add a profile (empty id) or replace the one with the same id; returns the list.
    pub fn save(&self, mut p: Profile) -> Result<Vec<Profile>, String> {
        validate(&self.contexts.anywhere(), &p)?;
        p.label = p.label.trim().to_string();
        p.name = p.name.trim().to_string();
        p.email = p.email.trim().to_string();
        p.login = p.login.trim().to_string();
        p.host = match p.host.trim().to_lowercase() {
            h if h.is_empty() => github_com(),
            h => h,
        };
        self.change(|list| {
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
            Ok(())
        })
    }

    /// Delete the profile with this id; returns the list.
    pub fn delete(&self, id: &str) -> Result<Vec<Profile>, String> {
        self.change(|list| {
            list.retain(|p| p.id != id);
            Ok(())
        })
    }

    /// The repository's identity and the saved profile it matches, if any.
    pub fn identity(&self, ctx: &RepoCtx) -> Result<Identity, String> {
        Ok(identity(ctx, &self.list()?))
    }

    /// Make the repository use the saved profile with this id; returns its identity after.
    pub fn use_profile(&self, ctx: &RepoCtx, id: &str) -> Result<Identity, String> {
        let list = self.list()?;
        let profile = list
            .iter()
            .find(|p| p.id == id)
            .ok_or("That profile no longer exists.")?;
        apply(ctx, profile)?;
        Ok(identity(ctx, &list))
    }
}

/// A config key's value and scope (`git config --show-scope --get`).
fn setting(ctx: &RepoCtx, key: &str) -> Setting {
    let Some(out) = ctx.try_run(&["config", "--show-scope", "--get", key]) else {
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

/// The host whose account a repository uses: its forge's, or the platform its main remote is on,
/// else github.com.
fn host_of(ctx: &RepoCtx) -> String {
    let main = crate::services::remotes::main(ctx)
        .and_then(|r| ctx.try_run(&["remote", "get-url", &r]))
        .and_then(|url| forge::parse_url(&url))
        .map(|(host, _)| host)
        .filter(|h| platforms::software(ctx, h).is_some());
    main.unwrap_or_else(|| forge::account_host(ctx).name)
}

/// The repository's identity and the profile it matches, if any.
pub fn identity(ctx: &RepoCtx, profiles: &[Profile]) -> Identity {
    let host = host_of(ctx);
    let mut id = Identity {
        name: setting(ctx, "user.name"),
        email: setting(ctx, "user.email"),
        login: setting(ctx, &credential_key(&host)),
        host,
        profile: None,
    };
    let eq = |s: &Setting, v: &str| s.value.as_deref().unwrap_or("") == v;
    id.profile = profiles
        .iter()
        .find(|p| {
            eq(&id.name, &p.name)
                && eq(&id.email, &p.email)
                && eq(&id.login, &p.login)
                && (p.login.is_empty() || p.host.eq_ignore_ascii_case(&id.host))
        })
        .map(|p| p.id.clone());
    id
}

/// Make the repo use the profile: written to the repo's own config, so other repos keep theirs.
/// The login goes under the profile's host; a profile without one removes the login of the
/// repository's own host.
pub fn apply(ctx: &RepoCtx, p: &Profile) -> Result<(), String> {
    let _lane = ctx.write_lane();
    ctx.run(&["config", "--local", "user.name", &p.name])?;
    ctx.run(&["config", "--local", "user.email", &p.email])?;
    if p.login.is_empty() {
        let key = credential_key(&host_of(ctx));
        // Exit code 5 means the key was not set; nothing to remove.
        let _ = ctx.run(&["config", "--local", "--unset", &key]);
    } else {
        ctx.run(&["config", "--local", &credential_key(&p.host), &p.login])?;
    }
    Ok(())
}
