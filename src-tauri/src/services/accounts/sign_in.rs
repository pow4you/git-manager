//! Signing in to an account with an access token or through Git Credential Manager (in the browser:
//! see [`super::oauth`]), and the checks on logins and hosts that go with it.
//!
//! The app never stores a token: git's credential helper keeps it, and the app asks for it with
//! `git credential fill` when it needs one.

use super::keep;
use super::oauth::Grant;
use super::platforms::{self, Software};
use super::problem::Problem;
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
pub fn host_named(ctx: &RepoCtx, name: &str) -> Result<Host, String> {
    let name = name.trim();
    if name.is_empty() {
        return Ok(Host::github_com());
    }
    Host::named(ctx, name).ok_or(format!(
        "{name} is not a known host. Add it under Settings, General, Hosts."
    ))
}

/// Signs in to an account on `host` through GCM. With a login, GCM signs in to that account (or
/// returns its stored token); without one, GCM shows its own account picker or sign-in.
pub fn add_account(ctx: &RepoCtx, host: &str, login_hint: &str) -> Result<NewAccount, String> {
    let host = host_named(ctx, host)?;
    let hint = login_hint.trim();
    if !hint.is_empty() && !valid_login(hint) {
        return Err(format!("\"{hint}\" is not a login."));
    }
    let (named, token) =
        auth::fill(ctx, &host, hint, true).map_err(|e| match auth::credential_manager(ctx) {
            true => Problem::Other(e),
            false => Problem::NoWay(e),
        })?;
    // Ask the forge who the token belongs to; the sign-in window may have used another account.
    let client = Client::with_token(&host, ctx, &named, Some(token.clone()));
    let account = forge::account(&client)?;
    if account.login.is_empty() {
        return Err(format!("{} did not say which account this is.", host.kind.label()));
    }
    auth::remember(ctx, &host, &account.login, &token);
    if account.login != named {
        // Confirm the token under the login it really belongs to.
        let _ = Client::with_token(&host, ctx, &account.login, Some(token)).get("/user");
    }
    Ok(account)
}

/// Whose token this is on `host`.
pub(super) fn account_of(
    ctx: &RepoCtx,
    host: &str,
    software: Software,
    token: &str,
) -> Result<NewAccount, Problem> {
    let asked = ureq::AgentBuilder::new()
        .timeout(std::time::Duration::from_secs(20))
        .build()
        .get(&format!("{}/user", platforms::api(host, software)))
        .set("User-Agent", "git-manager")
        .set("Accept", "application/json")
        .set("Authorization", &format!("Bearer {token}"))
        .call();
    let user: serde_json::Value = match asked {
        Ok(r) => r.into_json().map_err(|e| Problem::Other(e.to_string()))?,
        Err(ureq::Error::Status(401, _)) => return Err(Problem::BadToken),
        Err(ureq::Error::Status(code, _)) => {
            return Err(Problem::Other(format!("{host} answered {code} when asked whose sign-in this is.")));
        }
        Err(ureq::Error::Transport(e)) => return Err(Problem::Offline(e.to_string())),
    };
    let account = match software.kind() {
        // Its noreply address and verified emails take more than that one answer.
        Some(kind) => {
            let host = Host { name: host.into(), kind };
            forge::account(&Client::with_token(&host, ctx, "", Some(token.into()))).map_err(Problem::Other)?
        }
        None => {
            let text = |name: &str| user[name].as_str().unwrap_or_default().to_string();
            let (login, name, email) = (text("login"), text("full_name"), text("email"));
            NewAccount {
                host: host.into(),
                name: if name.is_empty() { login.clone() } else { name },
                login,
                noreply: email,
                emails: Vec::new(),
            }
        }
    };
    if !valid_login(&account.login) {
        return Err(Problem::Other(format!("{host} did not say which account this is.")));
    }
    Ok(account)
}

/// Sign in with an access token the user made on `host`, which runs `software`.
pub fn with_token(ctx: &RepoCtx, host: &str, software: &str, token: &str) -> Result<NewAccount, Problem> {
    let host = host.trim().trim_start_matches("https://").trim_end_matches('/').to_lowercase();
    let plain = |c: char| c.is_ascii_alphanumeric() || "-.:".contains(c);
    if host.is_empty() || !host.chars().all(plain) {
        return Err(Problem::Other(format!("\"{host}\" is not the address of a server.")));
    }
    let software = platforms::software(ctx, &host)
        .or_else(|| Software::parse(software))
        .ok_or_else(|| Problem::NoWay(host.clone()))?;
    let token = token.trim();
    if token.is_empty() || token.chars().any(|c| c.is_whitespace() || c.is_control()) {
        return Err(Problem::BadToken);
    }
    let account = account_of(ctx, &host, software, token)?;
    let grant = Grant { token: token.into(), refresh: None, expires_in: None };
    keep::keep(ctx, &host, &account.login, &grant)?;
    Ok(account)
}
