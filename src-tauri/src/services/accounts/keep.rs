//! Keeping sign-ins in git's credential helper, where git in a terminal finds them too, and
//! renewing the ones that run out after an hour or two (GitLab, Gitea, Forgejo).
//!
//! What renews a sign-in is kept as an entry of its own, for a host that does not exist
//! (`oauth-refresh.<host>`), because not every helper keeps more than a name and a password.

use std::collections::HashMap;
use std::sync::Mutex;
use std::time::{SystemTime, UNIX_EPOCH};

use super::oauth::{self, Grant};
use super::platforms::{self, Platform};
use super::problem::Problem;
use crate::core::git;
use crate::core::repo_ctx::RepoCtx;
use crate::services::forge::auth;

/// A sign-in is renewed when it has less than this left, in seconds.
const EARLY: u64 = 300;

/// A sign-in that runs out.
#[derive(Clone)]
struct Renewal {
    refresh: String,
    /// When it runs out, in Unix seconds; 0 when that is not known.
    until: u64,
}

/// The renewals known this session by host and login; None for an account without one. Locked
/// while one is renewed: a renewal can be used only once.
#[derive(Default)]
struct Renewals(Mutex<HashMap<(String, String), Option<Renewal>>>);

fn now() -> u64 {
    SystemTime::now().duration_since(UNIX_EPOCH).map_or(0, |d| d.as_secs())
}

fn refresh_host(host: &str) -> String {
    format!("oauth-refresh.{host}")
}

/// What the helper has for this account, without asking anyone.
fn stored(ctx: &RepoCtx, host: &str, login: &str) -> Option<String> {
    let input = auth::request(host, login);
    let out = ctx
        .run_with_input_env(&["credential", "fill"], input.as_bytes(), &[("GCM_INTERACTIVE", "never"), ("GIT_ASKPASS", "")])
        .ok()?;
    auth::field(&out, "password").map(str::to_string)
}

/// Hand a sign-in to the helper. Git does not say whether one took it, so it is read back.
fn store(ctx: &RepoCtx, host: &str, login: &str, secret: &str, until: Option<u64>) -> Result<(), Problem> {
    let expiry = until.map(|t| format!("password_expiry_utc={t}\n")).unwrap_or_default();
    let (at, who, what) = (auth::one_line(host), auth::one_line(login), auth::one_line(secret));
    let input = format!("protocol=https\nhost={at}\nusername={who}\npassword={what}\n{expiry}\n");
    ctx.run_with_input(&["credential", "approve"], input.as_bytes()).map_err(Problem::Other)?;
    match stored(ctx, host, login) {
        Some(s) if s == secret => Ok(()),
        _ => Err(Problem::NotKept),
    }
}

/// Have the helper drop what it has for this account.
fn drop_stored(ctx: &RepoCtx, host: &str, login: &str) {
    let _ = ctx.run_with_input(&["credential", "reject"], auth::request(host, login).as_bytes());
}

/// Keep a new sign-in.
pub fn keep(ctx: &RepoCtx, host: &str, login: &str, grant: &Grant) -> Result<(), Problem> {
    let renewals = ctx.shared::<Renewals>();
    let mut renewals = renewals.0.lock().unwrap_or_else(|e| e.into_inner());
    let renewal = write(ctx, host, login, grant)?;
    renewals.insert((host.to_string(), login.to_string()), renewal);
    Ok(())
}

/// Store both parts, the one that renews first: the old one is worth nothing any more.
fn write(ctx: &RepoCtx, host: &str, login: &str, grant: &Grant) -> Result<Option<Renewal>, Problem> {
    let until = grant.expires_in.map(|s| now() + s);
    let renewal = grant.refresh.clone().map(|refresh| Renewal { refresh, until: until.unwrap_or(0) });
    match &renewal {
        Some(r) => store(ctx, &refresh_host(host), login, &r.refresh, None)?,
        None if platforms::of(host).is_some_and(|p| p.software.renews()) => {
            drop_stored(ctx, &refresh_host(host), login)
        }
        None => {}
    }
    store(ctx, host, login, &grant.token, until)?;
    auth::signed_in(ctx, host, login, &grant.token);
    Ok(renewal)
}

/// Whether the helper has a sign-in for this account, or what renews one.
pub fn signed_in(ctx: &RepoCtx, host: &str, login: &str) -> bool {
    let renews = platforms::of(host).is_some_and(|p| p.software.renews());
    stored(ctx, host, login).is_some() || (renews && stored(ctx, &refresh_host(host), login).is_some())
}

/// Sign out: the helper drops the account, and so does the app.
pub fn sign_out(ctx: &RepoCtx, host: &str, login: &str) {
    let renewals = ctx.shared::<Renewals>();
    let mut renewals = renewals.0.lock().unwrap_or_else(|e| e.into_inner());
    renewals.insert((host.to_string(), login.to_string()), None);
    drop_stored(ctx, host, login);
    if platforms::of(host).is_some_and(|p| p.software.renews()) {
        drop_stored(ctx, &refresh_host(host), login);
    }
    auth::signed_out(ctx, host, login);
}

/// Renew this account's sign-in if it is about to run out. When that is not possible now, the old
/// one stays; when the platform has ended it, it is dropped, so the app asks to sign in again.
pub fn fresh(ctx: &RepoCtx, host: &str, login: &str) {
    let Some(platform) = platforms::of(host).filter(|p| p.software.renews() && !login.is_empty()) else {
        return;
    };
    let renewals = ctx.shared::<Renewals>();
    let mut renewals = renewals.0.lock().unwrap_or_else(|e| e.into_inner());
    let known = renewals
        .entry((platform.host.to_string(), login.to_string()))
        .or_insert_with(|| {
            stored(ctx, &refresh_host(platform.host), login).map(|refresh| Renewal { refresh, until: 0 })
        });
    let Some(old) = known.as_ref().filter(|r| r.until < now() + EARLY) else {
        return;
    };
    *known = renewed(ctx, &platform, login, old);
}

fn renewed(ctx: &RepoCtx, platform: &Platform, login: &str, old: &Renewal) -> Option<Renewal> {
    let host = platform.host;
    match oauth::renew(platform, &old.refresh) {
        Ok(mut grant) => {
            // One that is not replaced can be used again.
            grant.refresh.get_or_insert_with(|| old.refresh.clone());
            let refresh = grant.refresh.clone().unwrap_or_default();
            let until = grant.expires_in.map_or(0, |s| now() + s);
            write(ctx, host, login, &grant).unwrap_or_else(|e| {
                log::warn!("the renewed sign-in on {host} could not be kept: {e:?}");
                auth::signed_in(ctx, host, login, &grant.token);
                Some(Renewal { refresh, until })
            })
        }
        Err(Problem::Expired) => {
            log::info!("{host} ended the sign-in of {login}");
            drop_stored(ctx, host, login);
            drop_stored(ctx, &refresh_host(host), login);
            auth::signed_out(ctx, host, login);
            None
        }
        Err(e) => {
            log::warn!("the sign-in on {host} could not be renewed now: {e:?}");
            Some(old.clone())
        }
    }
}

/// Before git talks to a remote: renew the sign-in it is going to use there.
pub fn before_network(ctx: &RepoCtx, args: &[&str]) {
    let urls = ctx.try_run(&["config", "--get-regexp", r"^remote\..*url$"]).unwrap_or_default();
    for platform in platforms::renewing() {
        let on_it = |s: &str| s.contains(platform.host);
        if !args.iter().any(|a| on_it(a)) && !on_it(&urls) {
            continue;
        }
        let key = auth::credential_key(platform.host);
        let given = args.iter().find_map(|a| a.strip_prefix(&key)?.strip_prefix('='));
        let login = given
            .map(str::to_string)
            .or_else(|| ctx.try_run(&["config", "--get", &key]).map(|s| s.trim().to_string()));
        if let Some(login) = login {
            fresh(ctx, platform.host, &login);
        }
    }
}

/// Renew sign-ins before every fetch, push and clone from here on.
pub fn install(ctx: &RepoCtx) {
    git::before_network(ctx, before_network);
}
