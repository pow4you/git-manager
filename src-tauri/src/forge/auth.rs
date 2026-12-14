//! Sign-ins through Git Credential Manager: which login a repository uses on a host, and that
//! login's token, cached in memory for the session only. GCM shows its own sign-in window when
//! it has no token yet (OAuth on github.com and gitlab.com, a personal access token for
//! self-hosted GitLab).

use std::collections::{HashMap, HashSet};
use std::path::Path;
use std::sync::{Mutex, OnceLock};

use super::{Host, account_host};
use crate::git;

/// The git config key that names the account for https remotes on `host` (GCM reads it).
pub fn credential_key(host: &str) -> String {
    format!("credential.https://{host}.username")
}

/// The cache key of an account: host and login.
fn key(host: &str, login: &str) -> String {
    format!("{}\n{login}", host.to_lowercase())
}

/// Tokens by account, cached in memory for the session.
fn tokens() -> &'static Mutex<HashMap<String, String>> {
    static CACHE: OnceLock<Mutex<HashMap<String, String>>> = OnceLock::new();
    CACHE.get_or_init(|| Mutex::new(HashMap::new()))
}

/// Accounts whose token was handed back to the credential manager this session.
fn approved() -> &'static Mutex<HashSet<String>> {
    static SET: OnceLock<Mutex<HashSet<String>>> = OnceLock::new();
    SET.get_or_init(|| Mutex::new(HashSet::new()))
}

/// The login the repository is set up with on `host` (`credential.https://<host>.username`).
pub fn login_of(repo: &Path, host: &Host) -> Option<String> {
    git::try_run(repo, &["config", "--get", &credential_key(&host.name)])
        .map(|s| s.trim().to_string())
        .filter(|s| !s.is_empty())
}

/// The `git credential` request for a login on a host; no login lets GCM pick or ask.
pub(crate) fn request(host: &str, login: &str) -> String {
    let mut r = format!("protocol=https\nhost={host}\n");
    if !login.is_empty() {
        r.push_str(&format!("username={login}\n"));
    }
    r.push('\n');
    r
}

/// A field of a `git credential fill` answer.
pub(crate) fn field<'a>(out: &'a str, name: &str) -> Option<&'a str> {
    out.lines()
        .find_map(|l| l.strip_prefix(name)?.strip_prefix('='))
        .filter(|v| !v.is_empty())
}

/// `git credential fill` for a host: the username GCM answered with (or `login`) and the token.
pub(crate) fn fill(dir: &Path, host: &Host, login: &str) -> Result<(String, String), String> {
    let out = git::run_with_input(
        dir,
        &["credential", "fill"],
        request(&host.name, login).as_bytes(),
    )
    .map_err(|e| format!("Could not get a {} sign-in: {e}", host.kind.label()))?;
    let token = field(&out, "password")
        .ok_or(format!(
            "Git Credential Manager returned no token for {}. Is it installed?",
            host.name
        ))?
        .to_string();
    let named = field(&out, "username").unwrap_or(login).to_string();
    Ok((named, token))
}

/// Tell the credential manager the token works, as git does after a successful push; GCM
/// stores a token from a new sign-in only then.
pub(crate) fn approve(dir: &Path, host: &Host, login: &str, token: &str) {
    let k = key(&host.name, login);
    if login.is_empty() || approved().lock().unwrap().contains(&k) {
        return;
    }
    let input = format!(
        "protocol=https\nhost={}\nusername={login}\npassword={token}\n\n",
        host.name
    );
    if git::run_with_input(dir, &["credential", "approve"], input.as_bytes()).is_ok() {
        approved().lock().unwrap().insert(k);
    }
}

/// Remember a token that was just obtained for an account (see `hub::add_account`).
pub(crate) fn remember(host: &Host, login: &str, token: &str) {
    tokens()
        .lock()
        .unwrap()
        .insert(key(&host.name, login), token.to_string());
}

/// The token of an account when it is already known this session.
pub(crate) fn cached(host: &Host, login: &str) -> Option<String> {
    tokens()
        .lock()
        .unwrap()
        .get(&key(&host.name, login))
        .cloned()
}

/// The token of an account: from the session cache, else from `git credential fill` (GCM may
/// show its sign-in).
pub(crate) fn token(dir: &Path, host: &Host, login: &str) -> Result<String, String> {
    if let Some(t) = cached(host, login) {
        return Ok(t);
    }
    let (_, token) = fill(dir, host, login)?;
    remember(host, login, &token);
    Ok(token)
}

/// Forget an account's token, so the next call asks GCM again.
pub(crate) fn forget(host: &Host, login: &str) {
    let k = key(&host.name, login);
    tokens().lock().unwrap().remove(&k);
    approved().lock().unwrap().remove(&k);
}

/// Drop the stored sign-in for the repo's login in GCM and sign in again.
pub fn sign_in_again(repo: &Path) -> Result<(), String> {
    let host = account_host(repo);
    let login = login_of(repo, &host).ok_or(format!(
        "This repo has no {} login. Choose a profile first.",
        host.kind.label()
    ))?;
    forget(&host, &login);
    git::run_with_input(
        repo,
        &["credential", "reject"],
        request(&host.name, &login).as_bytes(),
    )?;
    token(repo, &host, &login).map(|_| ())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn credential_requests() {
        assert_eq!(
            request("gitlab.com", "lea"),
            "protocol=https\nhost=gitlab.com\nusername=lea\n\n"
        );
        assert_eq!(
            request("github.com", ""),
            "protocol=https\nhost=github.com\n\n"
        );
        assert_eq!(
            credential_key("gitlab.com"),
            "credential.https://gitlab.com.username"
        );
        assert_eq!(
            field("protocol=https\nusername=octo\npassword=t0k\n", "password"),
            Some("t0k")
        );
        assert_eq!(field("username=\n", "username"), None);
    }

    #[test]
    fn tokens_are_kept_per_host() {
        let gh = Host::github_com();
        let gl = Host {
            name: "gitlab.com".into(),
            kind: super::super::Kind::Gitlab,
        };
        remember(&gh, "same-name", "a");
        remember(&gl, "same-name", "b");
        assert_eq!(cached(&gh, "same-name").as_deref(), Some("a"));
        assert_eq!(cached(&gl, "same-name").as_deref(), Some("b"));
        forget(&gl, "same-name");
        assert_eq!(cached(&gl, "same-name"), None);
        assert_eq!(cached(&gh, "same-name").as_deref(), Some("a"));
        forget(&gh, "same-name");
    }
}
