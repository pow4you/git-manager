//! Signing in to a GitHub or GitLab account through Git Credential Manager, and the checks on
//! logins and hosts that go with it.
//!
//! The app never stores a token: GCM keeps it, and the app asks for it with
//! `git credential fill` when it needs one.

use crate::core::repo_ctx::RepoCtx;
use crate::services::forge::http::Client;
use crate::services::forge::{self, Host, NewAccount, auth};

/// Whether a GitHub or GitLab login is well formed (it ends up in URLs and git config).
pub fn valid_login(login: &str) -> bool {
    !login.is_empty()
        && login.len() <= 255
        && !login.starts_with(['-', '.'])
        && login.chars().all(|c| c.is_ascii_alphanumeric() || "-_.".contains(c))
}

/// The host of an account by name; empty means github.com. Hosts without a rule are refused,
/// since the app does not guess what runs there.
pub fn host_named(name: &str) -> Result<Host, String> {
    let name = name.trim();
    if name.is_empty() {
        return Ok(Host::github_com());
    }
    Host::named(name).ok_or(format!(
        "{name} is not a known host. Add it under Settings, General, Hosts as GitHub or GitLab."
    ))
}

/// Signs in to an account on `host` through GCM. With a login, GCM signs in to that account (or
/// returns its stored token); without one, GCM shows its own account picker or sign-in.
pub fn add_account(host: &str, login_hint: &str) -> Result<NewAccount, String> {
    let host = host_named(host)?;
    let hint = login_hint.trim();
    if !hint.is_empty() && !valid_login(hint) {
        return Err(format!("\"{hint}\" is not a login."));
    }
    let anywhere = RepoCtx::open(std::env::temp_dir());
    let (named, token) =
        auth::fill(&anywhere, &host, hint, true).map_err(|e| format!("The sign-in did not finish: {e}"))?;
    // Ask the forge who the token belongs to; the sign-in window may have used another account.
    let client = Client::with_token(&host, &anywhere, &named, Some(token.clone()));
    let account = forge::account(&client)?;
    if account.login.is_empty() {
        return Err(format!("{} did not say which account this is.", host.kind.label()));
    }
    auth::remember(&host, &account.login, &token);
    if account.login != named {
        // Confirm the token under the login it really belongs to.
        let _ = Client::with_token(&host, &anywhere, &account.login, Some(token)).get("/user");
    }
    Ok(account)
}
