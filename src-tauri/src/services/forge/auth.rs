//! Sign-ins through Git Credential Manager: which login a repository uses on a host, and that
//! login's token, cached in memory for the session only. GCM shows its own sign-in window when
//! it has no token yet (OAuth on github.com and gitlab.com, a personal access token for
//! self-hosted GitLab), but only for what the user clicked ([`RepoCtx::interactive`]): everything else
//! (pull requests and checks on start, the clone list, pictures) asks GCM for a stored token
//! only, and without one says "not signed in" with a Sign in button.

use std::collections::{HashMap, HashSet};
use std::sync::Mutex;

use crate::core::repo_ctx::RepoCtx;
use crate::services::accounts::keep;
use super::{Host, account_host};

/// The git config key that names the account for https remotes on `host` (GCM reads it).
pub fn credential_key(host: &str) -> String {
    format!("credential.https://{host}.username")
}

/// The cache key of an account: host and login.
fn key(host: &str, login: &str) -> String {
    format!("{}\n{login}", host.to_lowercase())
}

/// The sign-ins of this session, by account.
#[derive(Default)]
struct SignIns {
    /// Tokens, in memory only.
    tokens: Mutex<HashMap<String, String>>,
    /// Accounts whose token was handed back to the credential manager.
    approved: Mutex<HashSet<String>>,
    /// Held while GCM's sign-in runs, so requests that start together open one window, not one
    /// each.
    signing_in: Mutex<()>,
}

/// The start of the error of a request whose account has no stored sign-in; the frontend
/// shows Sign in next to it.
pub const NOT_SIGNED_IN: &str = "not-signed-in";

/// The login the repository is set up with on `host` (`credential.https://<host>.username`).
pub fn login_of(ctx: &RepoCtx, host: &Host) -> Option<String> {
    ctx.try_run(&["config", "--get", &credential_key(&host.name)])
        .map(|s| s.trim().to_string())
        .filter(|s| !s.is_empty())
}

/// A value for git's credential protocol, which has one on each line: up to the first control
/// character, so that a line break in it cannot add a line, such as another host.
pub(crate) fn one_line(value: &str) -> &str {
    value.split(char::is_control).next().unwrap_or_default()
}

/// The `git credential` request for a login on a host; no login lets GCM pick or ask.
pub(crate) fn request(host: &str, login: &str) -> String {
    let (host, login) = (one_line(host), one_line(login));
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
/// Without `window` GCM answers from its store only and never shows its sign-in.
pub(crate) fn fill(
    ctx: &RepoCtx,
    host: &Host,
    login: &str,
    window: bool,
) -> Result<(String, String), String> {
    let quiet: &[(&str, &str)] = if window { &[] } else { &[("GCM_INTERACTIVE", "never")] };
    let out = ctx.run_with_input_env(
        &["credential", "fill"],
        request(&host.name, login).as_bytes(),
        quiet,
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

/// Whether Git Credential Manager is here to show a sign-in window.
pub(crate) fn credential_manager(ctx: &RepoCtx) -> bool {
    ctx.run(&["credential-manager", "--version"]).is_ok()
}

/// Tell the credential manager the token works, as git does after a successful push; GCM
/// stores a token from a new sign-in only then.
pub(crate) fn approve(ctx: &RepoCtx, host: &Host, login: &str, token: &str) {
    let (k, known) = (key(&host.name, login), ctx.shared::<SignIns>());
    if login.is_empty() || known.approved.lock().unwrap().contains(&k) {
        return;
    }
    let input = format!(
        "protocol=https\nhost={}\nusername={}\npassword={}\n\n",
        one_line(&host.name),
        one_line(login),
        one_line(token)
    );
    if ctx.run_with_input(&["credential", "approve"], input.as_bytes()).is_ok() {
        known.approved.lock().unwrap().insert(k);
    }
}

/// Remember a token that was just obtained for an account (see `accounts::sign_in`).
pub(crate) fn remember(ctx: &RepoCtx, host: &Host, login: &str, token: &str) {
    ctx.shared::<SignIns>()
        .tokens
        .lock()
        .unwrap()
        .insert(key(&host.name, login), token.to_string());
}

/// An account has this token, and the credential manager has it already (see `accounts::keep`).
pub(crate) fn signed_in(ctx: &RepoCtx, host: &str, login: &str, token: &str) {
    let (k, known) = (key(host, login), ctx.shared::<SignIns>());
    known.approved.lock().unwrap().insert(k.clone());
    known.tokens.lock().unwrap().insert(k, token.to_string());
}

/// An account has no token any more.
pub(crate) fn signed_out(ctx: &RepoCtx, host: &str, login: &str) {
    let (k, known) = (key(host, login), ctx.shared::<SignIns>());
    known.approved.lock().unwrap().remove(&k);
    known.tokens.lock().unwrap().remove(&k);
}

/// The token of an account when it is already known this session.
pub(crate) fn cached(ctx: &RepoCtx, host: &Host, login: &str) -> Option<String> {
    ctx.shared::<SignIns>()
        .tokens
        .lock()
        .unwrap()
        .get(&key(&host.name, login))
        .cloned()
}

/// An account of the host whose token is known this session: its login and token.
pub(crate) fn any_cached(ctx: &RepoCtx, host: &Host) -> Option<(String, String)> {
    let known = ctx.shared::<SignIns>();
    let tokens = known.tokens.lock().unwrap();
    let mine = key(&host.name, "");
    tokens
        .iter()
        .find_map(|(k, token)| Some((k.strip_prefix(&mine)?.to_string(), token.clone())))
}

/// The token of an account: from the session cache, else from `git credential fill`. GCM shows
/// its sign-in only for an [interactive](RepoCtx::interactive) context; elsewhere a missing sign-in is a [`NOT_SIGNED_IN`]
/// error.
pub(crate) fn token(ctx: &RepoCtx, host: &Host, login: &str) -> Result<String, String> {
    keep::fresh(ctx, &host.name, login);
    if let Some(t) = cached(ctx, host, login) {
        return Ok(t);
    }
    let window = ctx.is_interactive();
    let known = ctx.shared::<SignIns>();
    let _one_window = known.signing_in.lock().unwrap_or_else(|e| e.into_inner());
    // Another request may have signed in while this one waited.
    if let Some(t) = cached(ctx, host, login) {
        return Ok(t);
    }
    match fill(ctx, host, login, window) {
        Ok((_, token)) => {
            remember(ctx, host, login, &token);
            Ok(token)
        }
        Err(e) if window && credential_manager(ctx) => Err(e),
        Err(e) => {
            log::info!("no stored sign-in for {login} on {}: {e}", host.name);
            Err(format!(
                "{NOT_SIGNED_IN}: Not signed in to {} as {login}. Sign in under Settings, Accounts.",
                host.kind.label()
            ))
        }
    }
}

/// Sign in to the repository's forge as its login, showing GCM's window when needed (the Sign
/// in button next to a "not signed in" error).
pub fn sign_in(ctx: &RepoCtx) -> Result<(), String> {
    let host = account_host(ctx);
    let login = login_of(ctx, &host).ok_or(format!(
        "This repo has no {} login. Choose a profile first.",
        host.kind.label()
    ))?;
    token(&ctx.interactive(), &host, &login).map(|_| ())
}

/// Forget an account's token, so the next call asks GCM again.
pub(crate) fn forget(ctx: &RepoCtx, host: &Host, login: &str) {
    let (k, known) = (key(&host.name, login), ctx.shared::<SignIns>());
    known.tokens.lock().unwrap().remove(&k);
    known.approved.lock().unwrap().remove(&k);
}

/// Drop the stored sign-in for the repo's login in GCM and sign in again.
pub fn sign_in_again(ctx: &RepoCtx) -> Result<(), String> {
    let host = account_host(ctx);
    let login = login_of(ctx, &host).ok_or(format!(
        "This repo has no {} login. Choose a profile first.",
        host.kind.label()
    ))?;
    forget(ctx, &host, &login);
    ctx.run_with_input(
        &["credential", "reject"],
        request(&host.name, &login).as_bytes(),
    )?;
    token(&ctx.interactive(), &host, &login).map(|_| ())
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
        let ctx = &RepoCtx::open(std::env::temp_dir());
        let gh = Host::github_com();
        let gl = Host {
            name: "gitlab.com".into(),
            kind: super::super::Kind::Gitlab,
        };
        remember(ctx, &gh, "same-name", "a");
        remember(ctx, &gl, "same-name", "b");
        assert_eq!(cached(ctx, &gh, "same-name").as_deref(), Some("a"));
        assert_eq!(cached(ctx, &gl, "same-name").as_deref(), Some("b"));
        forget(ctx, &gl, "same-name");
        assert_eq!(cached(ctx, &gl, "same-name"), None);
        assert_eq!(cached(ctx, &gh, "same-name").as_deref(), Some("a"));
        forget(ctx, &gh, "same-name");
    }
}
