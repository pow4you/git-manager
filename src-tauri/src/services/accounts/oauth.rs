//! Signing in to a platform in the browser, without a secret in the app.
//!
//! GitHub: the app shows a code, the user enters it on GitHub's page, and the app asks GitHub
//! until that is done (the device flow; GitHub's other flow needs a secret). The others: the
//! browser comes back to a port of this computer that the app listens on (authorization code with
//! PKCE, RFC 8252). Tokens never reach a log or an error.

use std::io::{Read, Write};
use std::net::{TcpListener, TcpStream};
use std::sync::atomic::{AtomicBool, AtomicU64, Ordering};
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};

use base64::Engine;
use base64::engine::general_purpose::URL_SAFE_NO_PAD;
use serde::Serialize;
use serde_json::Value;
use sha2::{Digest, Sha256};

use super::keep;
use super::platforms::{self, Platform, Software};
use super::problem::Problem;
use super::sign_in::account_of;
use crate::core::repo_ctx::RepoCtx;
use crate::services::forge::NewAccount;

/// How long the browser may take to come back.
const PATIENCE: Duration = Duration::from_secs(600);
/// How often a waiting sign-in looks whether it was cancelled.
const TICK: Duration = Duration::from_millis(100);

/// What a platform gave: the token, and what renews it when it runs out.
#[derive(Clone)]
pub struct Grant {
    pub token: String,
    pub refresh: Option<String>,
    /// Seconds until the token runs out.
    pub expires_in: Option<u64>,
}

/// A sign-in that began: the page to open, and the code to enter there if there is one.
#[derive(Serialize, Debug, Clone)]
#[serde(rename_all = "camelCase")]
pub struct Started {
    /// For [`finish`] and [`cancel`].
    pub id: u64,
    pub url: String,
    pub code: Option<String>,
}

/// What a sign-in waits for.
enum Waiting {
    /// The code to be entered.
    Code { device: String, every: Duration, until: Instant },
    /// The browser to come back.
    Browser { listener: TcpListener, redirect: String, state: String, verifier: String },
}

struct Pending {
    id: u64,
    platform: Platform,
    client_id: String,
    waiting: Waiting,
}

/// The sign-in that began last; a new one ends it.
#[derive(Default)]
struct SignIns {
    last: AtomicU64,
    pending: Mutex<Option<Pending>>,
    stop: Mutex<Option<(u64, Arc<AtomicBool>)>>,
}

/// 32 random bytes, as text for a URL.
fn random() -> Result<String, Problem> {
    let mut bytes = [0u8; 32];
    getrandom::fill(&mut bytes).map_err(|e| Problem::Other(e.to_string()))?;
    Ok(URL_SAFE_NO_PAD.encode(bytes))
}

/// Ask a platform's sign-in, whose refusals are JSON with an `error` too.
fn ask(url: &str, form: &[(&str, &str)]) -> Result<Value, Problem> {
    let agent = ureq::AgentBuilder::new().timeout(Duration::from_secs(20)).build();
    let answer = agent
        .post(url)
        .set("User-Agent", "git-manager")
        .set("Accept", "application/json")
        .send_form(form);
    match answer {
        Ok(r) => r.into_json().map_err(|e| Problem::Other(e.to_string())),
        Err(ureq::Error::Status(code, r)) => match r.into_json::<Value>() {
            Ok(v) if v["error"].is_string() => Ok(v),
            _ => Err(Problem::Other(format!("{url} answered {code}."))),
        },
        Err(ureq::Error::Transport(e)) => Err(Problem::Offline(e.to_string())),
    }
}

/// The grant in an answer, or why there is none.
fn grant(v: &Value) -> Result<Grant, Problem> {
    if let Some(token) = v["access_token"].as_str().filter(|t| !t.is_empty()) {
        return Ok(Grant {
            token: token.to_string(),
            refresh: v["refresh_token"].as_str().filter(|t| !t.is_empty()).map(str::to_string),
            expires_in: v["expires_in"].as_u64(),
        });
    }
    Err(match v["error"].as_str().unwrap_or("no token") {
        "access_denied" => Problem::Declined,
        "expired_token" | "invalid_grant" => Problem::Expired,
        code => Problem::Other(match v["error_description"].as_str() {
            Some(why) => format!("{code}: {why}"),
            None => code.to_string(),
        }),
    })
}

fn token_url(p: &Platform) -> String {
    match p.software {
        Software::Gitlab => format!("{}/oauth/token", p.web()),
        _ => format!("{}/login/oauth/access_token", p.web()),
    }
}

/// Begin signing in on `host`.
pub fn start(ctx: &RepoCtx, host: &str) -> Result<Started, Problem> {
    let platform = platforms::of(host).ok_or_else(|| Problem::NoWay(host.to_string()))?;
    let client_id = platform.client_id().ok_or_else(|| Problem::NoWay(host.to_string()))?;
    let all = ctx.shared::<SignIns>();
    let id = all.last.fetch_add(1, Ordering::SeqCst) + 1;
    let (url, code, waiting) = match platform.software {
        Software::Github => with_code(&platform, &client_id)?,
        _ => in_browser(&platform, &client_id)?,
    };
    if let Some((_, stop)) = &*all.stop.lock().unwrap_or_else(|e| e.into_inner()) {
        stop.store(true, Ordering::SeqCst);
    }
    *all.pending.lock().unwrap_or_else(|e| e.into_inner()) = Some(Pending { id, platform, client_id, waiting });
    *all.stop.lock().unwrap_or_else(|e| e.into_inner()) = Some((id, Arc::default()));
    Ok(Started { id, url, code })
}

type Begun = (String, Option<String>, Waiting);

fn with_code(p: &Platform, client_id: &str) -> Result<Begun, Problem> {
    let v = ask(
        &format!("{}/login/device/code", p.web()),
        &[("client_id", client_id), ("scope", "repo workflow read:org user:email")],
    )?;
    let text = |name: &str| v[name].as_str().map(str::to_string);
    let (Some(device), Some(code), Some(url)) =
        (text("device_code"), text("user_code"), text("verification_uri"))
    else {
        grant(&v)?;
        return Err(Problem::Other(format!("{} gave no code.", p.label)));
    };
    let waiting = Waiting::Code {
        device,
        every: Duration::from_secs(v["interval"].as_u64().unwrap_or(5)),
        until: Instant::now() + Duration::from_secs(v["expires_in"].as_u64().unwrap_or(900)),
    };
    Ok((url, Some(code), waiting))
}

fn in_browser(p: &Platform, client_id: &str) -> Result<Begun, Problem> {
    let other = |e: std::io::Error| Problem::Other(e.to_string());
    let listener = TcpListener::bind(("127.0.0.1", 0)).map_err(other)?;
    listener.set_nonblocking(true).map_err(other)?;
    let redirect = format!("http://127.0.0.1:{}/", listener.local_addr().map_err(other)?.port());
    let (state, verifier) = (random()?, random()?);
    let challenge = URL_SAFE_NO_PAD.encode(Sha256::digest(verifier.as_bytes()));
    let (page, scope) = match p.software {
        Software::Gitlab => ("oauth/authorize", "api write_repository"),
        _ => ("login/oauth/authorize", "read:user write:repository"),
    };
    let query = [
        ("client_id", client_id),
        ("redirect_uri", &redirect),
        ("response_type", "code"),
        ("scope", scope),
        ("state", &state),
        ("code_challenge", &challenge),
        ("code_challenge_method", "S256"),
    ]
    .map(|(k, v)| format!("{k}={}", encoded(v)))
    .join("&");
    let url = format!("{}/{page}?{query}", p.web());
    Ok((url, None, Waiting::Browser { listener, redirect, state, verifier }))
}

/// Percent-encoded for a query.
fn encoded(s: &str) -> String {
    s.bytes()
        .map(|b| match b {
            b'A'..=b'Z' | b'a'..=b'z' | b'0'..=b'9' | b'-' | b'.' | b'_' | b'~' => (b as char).to_string(),
            _ => format!("%{b:02X}"),
        })
        .collect()
}

/// The other way round.
fn decoded(s: &str) -> String {
    let (b, mut out, mut i) = (s.as_bytes(), Vec::new(), 0);
    while i < b.len() {
        let hex = |d: u8| (d as char).to_digit(16);
        match (b[i], b.get(i + 1).copied().and_then(hex), b.get(i + 2).copied().and_then(hex)) {
            (b'%', Some(h), Some(l)) => {
                out.push((h * 16 + l) as u8);
                i += 2;
            }
            (b'+', ..) => out.push(b' '),
            (c, ..) => out.push(c),
        }
        i += 1;
    }
    String::from_utf8_lossy(&out).into_owned()
}

/// Wait until the user is done in the browser, keep the sign-in, and say whose it is.
pub fn finish(ctx: &RepoCtx, id: u64) -> Result<NewAccount, Problem> {
    let all = ctx.shared::<SignIns>();
    let pending = {
        let mut slot = all.pending.lock().unwrap_or_else(|e| e.into_inner());
        slot.take_if(|p| p.id == id).ok_or(Problem::Cancelled)?
    };
    let stop = match &*all.stop.lock().unwrap_or_else(|e| e.into_inner()) {
        Some((of, stop)) if *of == id => stop.clone(),
        _ => return Err(Problem::Cancelled),
    };
    let p = &pending.platform;
    let grant = match pending.waiting {
        Waiting::Code { device, every, until } => entered(p, &pending.client_id, &device, every, until, &stop)?,
        Waiting::Browser { listener, redirect, state, verifier } => {
            let code = came_back(&listener, &state, &stop)?;
            grant(&ask(
                &token_url(p),
                &[
                    ("client_id", &pending.client_id),
                    ("grant_type", "authorization_code"),
                    ("code", &code),
                    ("redirect_uri", &redirect),
                    ("code_verifier", &verifier),
                ],
            )?)?
        }
    };
    let account = account_of(ctx, p.host, p.software, &grant.token)?;
    if stop.load(Ordering::SeqCst) {
        return Err(Problem::Cancelled);
    }
    keep::keep(ctx, p.host, &account.login, &grant)?;
    Ok(account)
}

/// Stop waiting for the sign-in `id`.
pub fn cancel(ctx: &RepoCtx, id: u64) {
    let all = ctx.shared::<SignIns>();
    all.pending.lock().unwrap_or_else(|e| e.into_inner()).take_if(|p| p.id == id);
    if let Some((of, stop)) = &*all.stop.lock().unwrap_or_else(|e| e.into_inner())
        && *of == id
    {
        stop.store(true, Ordering::SeqCst);
    }
}

/// Wait `time`, unless the sign-in is cancelled.
fn pause(time: Duration, stop: &AtomicBool) -> Result<(), Problem> {
    let end = Instant::now() + time;
    loop {
        if stop.load(Ordering::SeqCst) {
            return Err(Problem::Cancelled);
        }
        let left = end.saturating_duration_since(Instant::now());
        if left.is_zero() {
            return Ok(());
        }
        std::thread::sleep(left.min(TICK));
    }
}

/// Ask until the code was entered.
fn entered(
    p: &Platform,
    client_id: &str,
    device: &str,
    mut every: Duration,
    until: Instant,
    stop: &AtomicBool,
) -> Result<Grant, Problem> {
    loop {
        pause(every, stop)?;
        if Instant::now() >= until {
            return Err(Problem::Expired);
        }
        let form = [
            ("client_id", client_id),
            ("device_code", device),
            ("grant_type", "urn:ietf:params:oauth:grant-type:device_code"),
        ];
        let v = match ask(&token_url(p), &form) {
            Ok(v) => v,
            // The network may be back at the next try; the code runs out in the end.
            Err(Problem::Offline(_)) => continue,
            Err(e) => return Err(e),
        };
        match v["error"].as_str() {
            Some("authorization_pending") => {}
            Some("slow_down") => every = Duration::from_secs(v["interval"].as_u64().unwrap_or(every.as_secs() + 5)),
            _ => return grant(&v),
        }
    }
}

/// Wait for the browser to come back with the code for `state`.
fn came_back(listener: &TcpListener, state: &str, stop: &AtomicBool) -> Result<String, Problem> {
    let end = Instant::now() + PATIENCE;
    while Instant::now() < end {
        match listener.accept() {
            Ok((stream, _)) => {
                if let Some(answer) = answer(stream, state) {
                    return answer;
                }
            }
            Err(_) => pause(TICK, stop)?,
        }
    }
    Err(Problem::Expired)
}

/// Read one request and thank for it. None when it is not the answer waited for (an icon, or a
/// page that made one up).
fn answer(mut stream: TcpStream, state: &str) -> Option<Result<String, Problem>> {
    stream.set_nonblocking(false).ok()?;
    stream.set_read_timeout(Some(Duration::from_secs(5))).ok()?;
    let (mut text, mut part) = (Vec::new(), [0u8; 2048]);
    while !text.windows(4).any(|w| w == b"\r\n\r\n") && text.len() < 16 * 1024 {
        match stream.read(&mut part) {
            Ok(n) if n > 0 => text.extend_from_slice(&part[..n]),
            _ => break,
        }
    }
    let text = String::from_utf8_lossy(&text);
    let target = text.lines().next()?.strip_prefix("GET ")?.split(' ').next()?;
    let query = target.split_once('?').map_or("", |(_, q)| q);
    let value = |name: &str| {
        query.split('&').find_map(|kv| kv.strip_prefix(name)?.strip_prefix('=')).map(decoded)
    };
    let found = (value("state").as_deref() == Some(state)).then(|| match (value("code"), value("error")) {
        (Some(code), _) => Ok(code),
        (_, Some(e)) if e == "access_denied" => Err(Problem::Declined),
        (_, e) => Err(Problem::Other(e.unwrap_or_else(|| "The browser brought no code.".into()))),
    });
    let (status, words) = match &found {
        Some(Ok(_)) => ("200 OK", "You are signed in. You can close this tab and go back to Git Manager."),
        Some(Err(_)) => ("200 OK", "You are not signed in. Go back to Git Manager to try again."),
        None => ("404 Not Found", "Nothing here."),
    };
    let page = format!(
        "<!doctype html><meta charset=\"utf-8\"><title>Git Manager</title>\
         <body style=\"font:16px system-ui;margin:20vh auto;text-align:center;color-scheme:light dark\"><p>{words}</p>"
    );
    let _ = write!(
        stream,
        "HTTP/1.1 {status}\r\nContent-Type: text/html; charset=utf-8\r\nContent-Length: {}\r\nConnection: close\r\n\r\n{page}",
        page.len()
    );
    found
}

/// Trade what renews a sign-in for a new one. [`Problem::Expired`] when the platform ended it.
pub fn renew(p: &Platform, refresh: &str) -> Result<Grant, Problem> {
    let client_id = p.client_id().ok_or_else(|| Problem::NoWay(p.host.into()))?;
    grant(&ask(
        &token_url(p),
        &[("client_id", &client_id), ("grant_type", "refresh_token"), ("refresh_token", refresh)],
    )?)
}

#[cfg(test)]
mod tests;
