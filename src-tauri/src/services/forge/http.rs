//! The HTTP side of the forge layer: one client per account, conditional requests, and a pause
//! while the forge says the rate limit is reached.
//!
//! Every GET sends `If-None-Match` with the ETag of the last answer to the same path; a 304
//! hands back that answer (GitHub does not count 304s against the rate limit). When the forge
//! answers that the limit is reached, no request goes to it for that account until the reset
//! time; the caller keeps showing what it had.

use std::collections::HashMap;
use std::sync::{Arc, Mutex};
use std::time::{Duration, SystemTime, UNIX_EPOCH};

use serde_json::Value;

use crate::core::repo_ctx::RepoCtx;
use super::{ForgeRepo, Host, Kind, auth};

/// The method a GraphQL query is logged as: a POST that only reads.
const GRAPHQL: &str = "QUERY";

/// The most remembered answers (ETag and body) before the memory is cleared.
const MAX_REMEMBERED: usize = 1000;

/// What the clients of every account keep for the session.
struct Connections {
    /// HTTP agents by account, so each account reuses its connections.
    agents: Mutex<HashMap<String, ureq::Agent>>,
    /// The agent for uploads: the API's 20 seconds cover a whole request, too short for a big
    /// file.
    uploads: ureq::Agent,
    /// Last answer per account and path: (ETag, body).
    answers: Mutex<HashMap<String, (String, Value)>>,
    /// Accounts that hit the rate limit, with the time it resets.
    paused: Mutex<HashMap<String, SystemTime>>,
}

impl Default for Connections {
    fn default() -> Self {
        Self {
            agents: Mutex::default(),
            uploads: ureq::AgentBuilder::new()
                .timeout_connect(Duration::from_secs(20))
                .timeout_write(Duration::from_secs(60))
                .timeout_read(Duration::from_secs(300))
                .build(),
            answers: Mutex::default(),
            paused: Mutex::default(),
        }
    }
}

impl Connections {
    /// When the account may ask again, if it is paused.
    fn paused_until(&self, account: &str) -> Option<SystemTime> {
        let mut paused = self.paused.lock().unwrap_or_else(|e| e.into_inner());
        match paused.get(account) {
            Some(t) if *t > SystemTime::now() => Some(*t),
            Some(_) => {
                paused.remove(account);
                None
            }
            None => None,
        }
    }
}

/// A forge API client for one account (or none, for public endpoints).
pub(crate) struct Client {
    /// The host it talks to.
    pub host: Host,
    /// The HTTP agent (20 second timeout), shared by every client of the account.
    agent: ureq::Agent,
    /// None for public endpoints.
    token: Option<String>,
    /// The login the token belongs to; empty for anonymous calls.
    login: String,
    /// Where git runs for credential calls.
    ctx: RepoCtx,
    /// What it shares with the other clients.
    connections: Arc<Connections>,
}

/// The version of GitHub's REST API to ask for: stacks are only in a newer one than the rest is
/// read with.
fn api_version(url: &str) -> &'static str {
    let path = url.split_once("/repos/").map_or("", |(_, p)| p);
    match path.split(['/', '?']).nth(2) {
        Some("stacks") => "2026-03-10",
        _ => "2022-11-28",
    }
}

impl Client {
    /// A client with a known token (or none).
    pub(crate) fn with_token(
        host: &Host,
        ctx: &RepoCtx,
        login: &str,
        token: Option<String>,
    ) -> Client {
        let account = format!("{}\n{login}", host.name);
        let connections = ctx.shared::<Connections>();
        let agent = connections
            .agents
            .lock()
            .unwrap_or_else(|e| e.into_inner())
            .entry(account)
            .or_insert_with(|| {
                ureq::AgentBuilder::new()
                    .timeout(Duration::from_secs(20))
                    .build()
            })
            .clone();
        Client {
            host: host.clone(),
            agent,
            token,
            login: login.to_string(),
            ctx: ctx.clone(),
            connections,
        }
    }

    /// A client without a token, for public endpoints.
    pub(crate) fn anonymous(host: &Host, ctx: &RepoCtx) -> Client {
        Client::with_token(host, ctx, "", None)
    }

    /// A client for any account of the host that is signed in this session, else one without a
    /// token.
    pub(crate) fn known(host: &Host, ctx: &RepoCtx) -> Client {
        match auth::any_cached(ctx, host) {
            Some((login, token)) => Client::with_token(host, ctx, &login, Some(token)),
            None => Client::anonymous(host, ctx),
        }
    }

    /// A client for one account; GCM shows its sign-in when it has no token yet.
    pub(crate) fn for_login(host: &Host, ctx: &RepoCtx, login: &str) -> Result<Client, String> {
        let token = auth::token(ctx, host, login)?;
        Ok(Client::with_token(host, ctx, login, Some(token)))
    }

    /// A client for the login the repository uses on its forge, signing in when needed.
    pub(crate) fn for_repo(ctx: &RepoCtx, fr: &ForgeRepo) -> Result<Client, String> {
        let host = fr.host();
        let login = auth::login_of(ctx, &host).ok_or(format!(
            "Choose a profile with a {} login for this repo to see {} and checks.",
            host.kind.label(),
            match host.kind {
                Kind::Github => "pull requests",
                Kind::Gitlab => "merge requests",
            }
        ))?;
        Client::for_login(&host, ctx, &login)
    }

    /// A client for the repository's login only when its token is already known this session,
    /// so a background lookup never brings up a sign-in.
    pub(crate) fn if_signed_in(ctx: &RepoCtx, fr: &ForgeRepo) -> Option<Client> {
        let host = fr.host();
        let login = auth::login_of(ctx, &host)?;
        let token = auth::cached(ctx, &host, &login)?;
        Some(Client::with_token(&host, ctx, &login, Some(token)))
    }

    /// The key of this account in the shared maps.
    fn account(&self) -> String {
        format!("{}\n{}", self.host.name, self.login)
    }

    /// A request to the API with the forge's headers and, when signed in, the token.
    fn request(&self, method: &str, path: &str) -> ureq::Request {
        self.request_on(&self.agent, method, &format!("{}{path}", self.host.api_base()))
    }

    /// A request to any address of the forge (an upload host, say) through `agent`.
    fn request_on(&self, agent: &ureq::Agent, method: &str, url: &str) -> ureq::Request {
        let req = agent.request(method, url).set("User-Agent", "git-manager");
        let req = match self.host.kind {
            Kind::Github => req
                .set("Accept", "application/vnd.github+json")
                .set("X-GitHub-Api-Version", api_version(url)),
            Kind::Gitlab => req.set("Accept", "application/json"),
        };
        match &self.token {
            Some(t) => req.set("Authorization", &format!("Bearer {t}")),
            None => req,
        }
    }

    /// `GET` an API path (`/repos/…`), parsed as JSON. Sends the ETag of the last answer; a 304
    /// returns that answer again.
    pub(crate) fn get(&self, path: &str) -> Result<Value, String> {
        let remembered = format!("{}\n{path}", self.account());
        let etag = self
            .connections
            .answers
            .lock()
            .unwrap_or_else(|e| e.into_inner())
            .get(&remembered)
            .map(|(e, _)| e.clone());
        let result = self.logged("GET", path, || {
            let req = self.request("GET", path);
            match &etag {
                Some(e) => req.set("If-None-Match", e).call(),
                None => req.call(),
            }
        })?;
        let mut answers = self.connections.answers.lock().unwrap_or_else(|e| e.into_inner());
        match result {
            Answer::NotModified => {
                answers
                    .get(&remembered)
                    .map(|(_, v)| v.clone())
                    .ok_or_else(|| {
                        format!(
                            "{} answered 304 without an earlier answer.",
                            self.host.kind.label()
                        )
                    })
            }
            Answer::Body(value, Some(tag)) => {
                if answers.len() >= MAX_REMEMBERED {
                    answers.clear();
                }
                answers.insert(remembered, (tag, value.clone()));
                Ok(value)
            }
            Answer::Body(value, None) => Ok(value),
        }
    }

    /// Send JSON to an API path with `method`; the answer parsed as JSON.
    fn send(&self, method: &str, path: &str, body: &Value) -> Result<Value, String> {
        match self.logged(method, path, || {
            self.request(method, path).send_json(body.clone())
        })? {
            Answer::Body(v, _) => Ok(v),
            Answer::NotModified => Ok(Value::Null),
        }
    }

    /// `POST` JSON to an API path, parsed as JSON.
    pub(crate) fn post(&self, path: &str, body: &Value) -> Result<Value, String> {
        self.send("POST", path, body)
    }

    /// `PATCH` JSON to an API path, parsed as JSON.
    pub(crate) fn patch(&self, path: &str, body: &Value) -> Result<Value, String> {
        self.send("PATCH", path, body)
    }

    /// `PUT` JSON to an API path, parsed as JSON.
    pub(crate) fn put(&self, path: &str, body: &Value) -> Result<Value, String> {
        self.send("PUT", path, body)
    }

    /// Ask the GraphQL API; the answer's `data`. An answer that carries `errors` counts as
    /// failed, also when part of its data came through.
    pub(crate) fn graphql(&self, query: &str, variables: Value) -> Result<Value, String> {
        let body = serde_json::json!({ "query": query, "variables": variables });
        let answer = self.logged(GRAPHQL, "/graphql", || {
            self.request_on(&self.agent, "POST", &self.host.graphql_url())
                .send_json(body)
        })?;
        let Answer::Body(mut v, _) = answer else {
            return Ok(Value::Null);
        };
        if let Some(e) = v["errors"].as_array().and_then(|a| a.first()) {
            let why = e["message"].as_str().unwrap_or("no reason given");
            return Err(format!("{} refused the query: {why}", self.host.kind.label()));
        }
        Ok(v["data"].take())
    }

    /// `DELETE` an API path.
    pub(crate) fn delete(&self, path: &str) -> Result<(), String> {
        self.logged("DELETE", path, || self.request("DELETE", path).call())
            .map(|_| ())
    }

    /// Send a file's bytes to `url` (a full address: uploads can go to another host) with
    /// `method`, `len` bytes long, parsed as JSON. The body streams from `body`, which reports
    /// progress and stops the upload by failing a read. Uploads use their own agent.
    pub(crate) fn upload(
        &self,
        method: &str,
        url: &str,
        len: u64,
        body: impl std::io::Read,
    ) -> Result<Value, String> {
        match self.logged(method, url, || {
            self.request_on(&self.connections.uploads, method, url)
                .set("Content-Type", "application/octet-stream")
                .set("Content-Length", &len.to_string())
                .send(body)
        })? {
            Answer::Body(v, _) => Ok(v),
            Answer::NotModified => Ok(Value::Null),
        }
    }

    /// Send a request, unless the account is paused by the rate limit, and log it: method, path
    /// and duration at `debug` (`info` for writes), failures at `warn`. Headers, and so the
    /// token, are never logged.
    fn logged(
        &self,
        method: &str,
        path: &str,
        send: impl FnOnce() -> Result<ureq::Response, ureq::Error>,
    ) -> Result<Answer, String> {
        let label = self.host.kind.label();
        if let Some(until) = self.connections.paused_until(&self.account()) {
            return Err(format!(
                "{label}'s rate limit is reached; asking again {}.",
                in_words(until)
            ));
        }
        let started = std::time::Instant::now();
        let result = send();
        let status = match &result {
            Ok(r) => r.status().to_string(),
            Err(ureq::Error::Status(code, _)) => code.to_string(),
            Err(_) => "no response".into(),
        };
        let shown = crate::core::redact::secrets(path);
        let ms = started.elapsed().as_millis();
        let level = if matches!(method, "GET" | GRAPHQL) {
            log::Level::Debug
        } else {
            log::Level::Info
        };
        log::log!(
            level,
            "{label} {method} {shown} as {:?}: {status} in {ms} ms",
            self.login
        );
        let value = self.handle(result);
        if let Err(e) = &value {
            log::warn!(
                "{label} {method} {shown} failed: {}",
                crate::core::redact::secrets(e)
            );
        }
        value
    }

    /// Turn a response into JSON or a readable error. A success confirms the token to the
    /// credential manager; a 401 forgets it so the next call signs in again; a rate limit
    /// pauses the account.
    fn handle(&self, result: Result<ureq::Response, ureq::Error>) -> Result<Answer, String> {
        let label = self.host.kind.label();
        match result {
            Ok(resp) => {
                if let Some(t) = &self.token {
                    auth::approve(&self.ctx, &self.host, &self.login, t);
                }
                if resp.status() == 304 {
                    return Ok(Answer::NotModified);
                }
                let etag = resp.header("etag").map(str::to_string);
                // Re-runs and deletes answer with an empty body (201, 204).
                let text = resp.into_string().map_err(|e| e.to_string())?;
                let value = if text.trim().is_empty() {
                    Value::Null
                } else {
                    serde_json::from_str(&text).map_err(|e| e.to_string())?
                };
                Ok(Answer::Body(value, etag))
            }
            Err(ureq::Error::Status(code, resp)) => {
                if let Some(until) = rate_limit_reset(code, &|h| resp.header(h).map(str::to_string))
                {
                    self.connections
                        .paused
                        .lock()
                        .unwrap_or_else(|e| e.into_inner())
                        .insert(self.account(), until);
                    return Err(format!(
                        "{label}'s rate limit is reached; asking again {}.",
                        in_words(until)
                    ));
                }
                let body: Value = resp.into_json().unwrap_or(Value::Null);
                if code == 401 {
                    auth::forget(&self.ctx, &self.host, &self.login);
                    return Err(format!(
                        "{label} did not accept the sign-in for {}. Use \"Sign in again\".",
                        self.login
                    ));
                }
                Err(api_message(self.host.kind, code, &body))
            }
            Err(e) => Err(format!("Could not reach {label}: {e}")),
        }
    }
}

/// A reader that tells `report` how many bytes it has handed on so far. When `report` answers
/// false, the next read fails, which stops the request that reads from it.
pub(crate) struct Counted<R, F> {
    inner: R,
    sent: u64,
    report: F,
}

impl<R, F: FnMut(u64) -> bool> Counted<R, F> {
    pub(crate) fn new(inner: R, report: F) -> Self {
        Counted { inner, sent: 0, report }
    }
}

impl<R: std::io::Read, F: FnMut(u64) -> bool> std::io::Read for Counted<R, F> {
    fn read(&mut self, buf: &mut [u8]) -> std::io::Result<usize> {
        if !(self.report)(self.sent) {
            return Err(std::io::Error::other("Stopped."));
        }
        let n = self.inner.read(buf)?;
        self.sent += n as u64;
        Ok(n)
    }
}

/// A successful answer.
enum Answer {
    /// The body, and its ETag when the forge sent one.
    Body(Value, Option<String>),
    /// 304: the last answer still holds.
    NotModified,
}

/// When a 403 or 429 is a rate limit, the time it resets: GitHub's `x-ratelimit-reset` (with
/// `x-ratelimit-remaining: 0`), GitLab's `ratelimit-reset`, or `retry-after` seconds; a minute
/// when a 429 says nothing.
pub(crate) fn rate_limit_reset(
    code: u16,
    header: &dyn Fn(&str) -> Option<String>,
) -> Option<SystemTime> {
    if code != 403 && code != 429 {
        return None;
    }
    let num = |h: &str| header(h).and_then(|v| v.trim().parse::<u64>().ok());
    let now = SystemTime::now();
    if let Some(secs) = num("retry-after") {
        return Some(now + Duration::from_secs(secs.max(1)));
    }
    let exhausted = header("x-ratelimit-remaining").is_some_and(|v| v.trim() == "0")
        || header("ratelimit-remaining").is_some_and(|v| v.trim() == "0");
    if code == 429 || exhausted {
        let reset = num("x-ratelimit-reset").or_else(|| num("ratelimit-reset"));
        return Some(match reset {
            Some(epoch) => {
                (UNIX_EPOCH + Duration::from_secs(epoch)).max(now + Duration::from_secs(1))
            }
            None => now + Duration::from_secs(60),
        });
    }
    None
}

/// "in 3 minutes", "in a minute", for the rate limit message.
fn in_words(until: SystemTime) -> String {
    let secs = until
        .duration_since(SystemTime::now())
        .map(|d| d.as_secs())
        .unwrap_or(0);
    match secs.div_ceil(60) {
        0 | 1 => "in a minute".into(),
        m => format!("in {m} minutes"),
    }
}

/// The forge's error text: GitHub's `message` with the per-field messages of a 422; GitLab's
/// `message` (a text, a list, or messages per field) or `error`.
pub(crate) fn api_message(kind: Kind, code: u16, body: &Value) -> String {
    let fallback = format!("{} answered with status {code}.", kind.label());
    let texts = |v: &Value| -> Vec<String> {
        match v {
            Value::String(s) => vec![s.clone()],
            Value::Array(a) => a
                .iter()
                .filter_map(|x| x.as_str().map(str::to_string))
                .collect(),
            Value::Object(o) => o
                .iter()
                .flat_map(|(k, v)| {
                    let list: Vec<String> = match v {
                        Value::Array(a) => a
                            .iter()
                            .filter_map(|x| x.as_str().map(str::to_string))
                            .collect(),
                        Value::String(s) => vec![s.clone()],
                        _ => vec![],
                    };
                    list.into_iter().map(move |m| format!("{k} {m}"))
                })
                .collect(),
            _ => vec![],
        }
    };
    match kind {
        Kind::Github => {
            let mut text = body["message"]
                .as_str()
                .map(str::to_string)
                .unwrap_or(fallback);
            let details: Vec<String> = body["errors"]
                .as_array()
                .into_iter()
                .flatten()
                .filter_map(|e| e["message"].as_str().map(str::to_string))
                .collect();
            if !details.is_empty() {
                text = format!("{text}: {}", details.join("; "));
            }
            text
        }
        Kind::Gitlab => {
            let mut list = texts(&body["message"]);
            if list.is_empty() {
                list = texts(&body["error_description"]);
            }
            if list.is_empty() {
                list = texts(&body["error"]);
            }
            if list.is_empty() {
                fallback
            } else {
                list.join("; ")
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    #[test]
    fn api_errors_are_readable() {
        let body = json!({ "message": "Validation Failed",
            "errors": [{ "message": "A pull request already exists for lea:search." }] });
        assert_eq!(
            api_message(Kind::Github, 422, &body),
            "Validation Failed: A pull request already exists for lea:search."
        );
        assert_eq!(
            api_message(Kind::Github, 500, &Value::Null),
            "GitHub answered with status 500."
        );
        assert_eq!(
            api_message(
                Kind::Gitlab,
                409,
                &json!({ "message": ["Another open merge request already exists"] })
            ),
            "Another open merge request already exists"
        );
        assert_eq!(
            api_message(
                Kind::Gitlab,
                400,
                &json!({ "message": { "title": ["is too long"] } })
            ),
            "title is too long"
        );
        assert_eq!(
            api_message(Kind::Gitlab, 404, &json!({ "error": "404 Not Found" })),
            "404 Not Found"
        );
        assert_eq!(
            api_message(Kind::Gitlab, 502, &Value::Null),
            "GitLab answered with status 502."
        );
    }

    #[test]
    fn rate_limits_are_read_from_headers() {
        let headers = |pairs: &'static [(&'static str, &'static str)]| {
            move |h: &str| {
                pairs
                    .iter()
                    .find(|(k, _)| *k == h)
                    .map(|(_, v)| v.to_string())
            }
        };
        let now = SystemTime::now();
        // A 403 that is not about the limit (no access) does not pause.
        assert_eq!(
            rate_limit_reset(403, &headers(&[("x-ratelimit-remaining", "4000")])),
            None
        );
        assert_eq!(
            rate_limit_reset(404, &headers(&[("retry-after", "5")])),
            None
        );
        let far = now.duration_since(UNIX_EPOCH).unwrap().as_secs() + 600;
        let reset = Box::leak(far.to_string().into_boxed_str());
        let pairs: &'static [(&'static str, &'static str)] = Box::leak(
            vec![
                ("x-ratelimit-remaining", "0"),
                ("x-ratelimit-reset", &*reset),
            ]
            .into_boxed_slice(),
        );
        let until = rate_limit_reset(403, &headers(pairs)).unwrap();
        assert!(until > now + Duration::from_secs(590));
        let until = rate_limit_reset(429, &headers(&[("retry-after", "30")])).unwrap();
        assert!(until <= SystemTime::now() + Duration::from_secs(30));
        assert!(rate_limit_reset(429, &headers(&[])).is_some());
        assert_eq!(in_words(now + Duration::from_secs(150)), "in 3 minutes");
    }
}
