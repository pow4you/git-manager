//! Signing in to an account with an access token or through Git Credential Manager (in the browser:
//! see [`super::oauth`]), and the checks on logins and hosts that go with it.
//!
//! The app never stores a token: git's credential helper keeps it, and the app asks for it with
//! `git credential fill` when it needs one.

use base64::Engine;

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
        "{name} is not a known host. Add it under Settings, General, Your own servers."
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

/// What `url` answers with this sign-in.
fn ask(host: &str, url: &str, authorization: &str) -> Result<serde_json::Value, Problem> {
    let asked = ureq::AgentBuilder::new()
        .timeout(std::time::Duration::from_secs(20))
        .build()
        .get(url)
        .set("User-Agent", "git-manager")
        .set("Accept", "application/json")
        .set("Authorization", authorization)
        .call();
    match asked {
        // Azure DevOps shows its sign-in page to a token it does not take.
        Ok(r) => r.into_json().map_err(|_| Problem::BadToken),
        Err(ureq::Error::Status(401, _)) => Err(Problem::BadToken),
        Err(ureq::Error::Status(404, _)) => Err(Problem::NoWay(format!("{host} answered 404 at {url}"))),
        Err(ureq::Error::Status(code, _)) => {
            Err(Problem::Other(format!("{host} answered {code} when asked whose sign-in this is.")))
        }
        Err(ureq::Error::Transport(e)) => Err(Problem::Offline(e.to_string())),
    }
}

/// Whose token this is on `host`.
pub(super) fn account_of(
    ctx: &RepoCtx,
    host: &str,
    software: Software,
    token: &str,
) -> Result<NewAccount, Problem> {
    let api = platforms::api(host, software);
    let bearer = format!("Bearer {token}");
    let user = ask(host, &format!("{api}/user"), &bearer).map_err(|e| match e {
        Problem::NoWay(why) => Problem::Other(why),
        e => e,
    })?;
    let text = |name: &str| user[name].as_str().unwrap_or_default().to_string();
    let named = |login: String, name: String, email: String, emails: Vec<String>| NewAccount {
        host: host.into(),
        name: if name.is_empty() { login.clone() } else { name },
        login,
        noreply: email,
        emails,
    };
    let account = match (software.kind(), software) {
        // Its noreply address and verified emails take more than that one answer.
        (Some(kind), _) => {
            let host = Host { name: host.into(), kind };
            forge::account(&Client::with_token(&host, ctx, "", Some(token.into()))).map_err(Problem::Other)?
        }
        (None, Software::Bitbucket) => {
            // The token may not be allowed to read the addresses; the page then asks for one.
            let list = ask(host, &format!("{api}/user/emails"), &bearer).unwrap_or_default();
            named(text("username"), text("display_name"), String::new(), confirmed_emails(&list))
        }
        (None, _) => named(text("login"), text("full_name"), text("email"), Vec::new()),
    };
    if !valid_login(&account.login) {
        return Err(Problem::Other(format!("{host} did not say which account this is.")));
    }
    Ok(account)
}

/// The confirmed addresses in Bitbucket's list, the primary one first.
fn confirmed_emails(list: &serde_json::Value) -> Vec<String> {
    let mut found: Vec<_> = list["values"].as_array().into_iter().flatten().filter(|e| e["is_confirmed"] == true).collect();
    found.sort_by_key(|e| e["is_primary"] != true);
    found.iter().filter_map(|e| e["email"].as_str()).map(str::to_string).collect()
}

/// Whose token this is in an Azure DevOps organization. The organization is the login: tokens are
/// made for one, and it is the user name in the addresses Azure DevOps gives for cloning.
fn azure_account(host: &str, organization: &str, token: &str) -> Result<NewAccount, Problem> {
    if !valid_login(organization) {
        return Err(Problem::Other(format!("\"{organization}\" is not the name of an organization.")));
    }
    let url = format!("{}/{organization}/_apis/connectionData", platforms::api(host, Software::Azure));
    let basic = base64::engine::general_purpose::STANDARD.encode(format!(":{token}"));
    let user = ask(host, &url, &format!("Basic {basic}")).map_err(|e| match e {
        Problem::NoWay(_) => Problem::Other(format!("There is no organization \"{organization}\" on {host}.")),
        e => e,
    })?;
    let user = &user["authenticatedUser"];
    // An organization with public projects takes any token and answers as nobody.
    let public = user["descriptor"].as_str().is_none_or(|d| d.starts_with("System:PublicAccess"));
    if public {
        return Err(Problem::BadToken);
    }
    let name = ["customDisplayName", "providerDisplayName"].iter().find_map(|n| user[n].as_str());
    let email = user["properties"]["Account"]["$value"].as_str().filter(|e| e.contains('@'));
    Ok(NewAccount {
        host: host.into(),
        login: organization.into(),
        name: name.unwrap_or(organization).into(),
        noreply: String::new(),
        emails: email.map(str::to_string).into_iter().collect(),
    })
}

/// Sign in with an access token the user made on `host`, which runs `software`. On Azure DevOps it
/// is for one `organization`.
pub fn with_token(
    ctx: &RepoCtx,
    host: &str,
    software: &str,
    token: &str,
    organization: &str,
) -> Result<NewAccount, Problem> {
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
    let account = match software {
        Software::Azure => azure_account(&host, organization.trim(), token)?,
        _ => account_of(ctx, &host, software, token)?,
    };
    let grant = Grant { token: token.into(), refresh: None, expires_in: None };
    keep::keep(ctx, &host, &account.login, &grant)?;
    Ok(account)
}
