//! GitHub: pull requests and CI status per branch, creating a pull request, and pushing.
//!
//! The API token comes from Git Credential Manager through `git credential fill`, for the
//! GitHub login the repo is pinned to (see `profiles.rs`); GCM shows its own sign-in window when
//! it has no token yet. Tokens are cached in memory for the session only.

use std::collections::{HashMap, HashSet};
use std::path::{Path, PathBuf};
use std::sync::{Mutex, OnceLock};
use std::time::Duration;

use serde::Serialize;
use serde_json::Value;

use crate::git;
use crate::profiles::CREDENTIAL_KEY;
use crate::reshape::{ensure_idle, rev};

/// The GitHub repository a git remote points to.
#[derive(Serialize, Debug, Clone, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct GithubRepo {
    /// The owner (user or organization).
    pub owner: String,
    /// The repository name.
    pub name: String,
    /// Name of the git remote that points to it.
    pub remote: String,
    /// The repository's page, `https://github.com/owner/name`.
    pub web_url: String,
}

/// An open pull request.
#[derive(Serialize, Debug, Clone, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct PullRequest {
    /// The PR number.
    pub number: u64,
    /// The title.
    pub title: String,
    /// Its page on GitHub.
    pub url: String,
    /// The branch it merges from.
    pub head: String,
    /// The commit at the head of that branch.
    pub head_sha: String,
    /// The branch it merges into.
    pub base: String,
    /// A draft PR.
    pub draft: bool,
    /// The author's login.
    pub author: String,
}

/// The combined check results of one commit.
#[derive(Serialize, Debug, Clone, Default, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct Checks {
    /// `success`, `failure`, `pending` or `none` (no checks reported).
    pub state: String,
    /// Checks that succeeded.
    pub passed: usize,
    /// Checks that failed.
    pub failed: usize,
    /// Checks still running or queued.
    pub pending: usize,
    /// Page to open: the first failing check, else the first one.
    pub url: Option<String>,
}

/// The checks of one branch's tip.
#[derive(Serialize, Debug, Clone)]
#[serde(rename_all = "camelCase")]
pub struct BranchChecks {
    /// Branch name on the GitHub remote.
    pub branch: String,
    /// The commit the checks ran on.
    pub sha: String,
    /// The combined results.
    pub checks: Checks,
}

/// What the toolbar and sidebar show about GitHub for a repository.
#[derive(Serialize, Debug, Default)]
#[serde(rename_all = "camelCase")]
pub struct GithubStatus {
    /// The GitHub repository, if a remote points to one.
    pub repo: Option<GithubRepo>,
    /// The GitHub login the repository uses.
    pub login: Option<String>,
    /// Open pull requests.
    pub prs: Vec<PullRequest>,
    /// Check results of the branches with pull requests (at most [`MAX_CHECKED`]).
    pub checks: Vec<BranchChecks>,
    /// The repository's default branch on GitHub.
    pub default_branch: Option<String>,
    /// Why PRs and checks could not be loaded; the rest of the app works without them.
    pub error: Option<String>,
}

/// The most branches whose checks are loaded.
const MAX_CHECKED: usize = 20;

/// `owner/name` from an https or ssh GitHub remote URL.
pub fn parse_remote(url: &str) -> Option<(String, String)> {
    let url = url.trim();
    let rest = url
        .strip_prefix("https://")
        .or_else(|| url.strip_prefix("http://"))
        .or_else(|| url.strip_prefix("ssh://"))
        .map(|r| r.rsplit_once('@').map_or(r, |(_, h)| h))
        .map(|r| r.strip_prefix("github.com/"))
        .unwrap_or_else(|| url.strip_prefix("git@github.com:"))?;
    let rest = rest.trim_end_matches('/');
    let rest = rest.strip_suffix(".git").unwrap_or(rest);
    let (owner, name) = rest.split_once('/')?;
    if owner.is_empty() || name.is_empty() || name.contains('/') {
        return None;
    }
    Some((owner.to_string(), name.to_string()))
}

/// The GitHub repository behind `origin`, or behind the first remote on github.com.
pub fn repo_of(repo: &Path) -> Option<GithubRepo> {
    let remotes = git::try_run(repo, &["remote"])?;
    let mut names: Vec<&str> = remotes
        .lines()
        .map(str::trim)
        .filter(|l| !l.is_empty())
        .collect();
    names.sort_by_key(|n| *n != "origin");
    names.into_iter().find_map(|remote| {
        let url = git::try_run(repo, &["remote", "get-url", remote])?;
        let (owner, name) = parse_remote(&url)?;
        Some(GithubRepo {
            web_url: format!("https://github.com/{owner}/{name}"),
            owner,
            name,
            remote: remote.to_string(),
        })
    })
}

/// The API base URL; `GIT_MANAGER_GITHUB_API` overrides it for tests.
fn api_base() -> String {
    std::env::var("GIT_MANAGER_GITHUB_API").unwrap_or_else(|_| "https://api.github.com".into())
}

/// Tokens by login, cached in memory for the session.
fn tokens() -> &'static Mutex<HashMap<String, String>> {
    static CACHE: OnceLock<Mutex<HashMap<String, String>>> = OnceLock::new();
    CACHE.get_or_init(|| Mutex::new(HashMap::new()))
}

/// The GitHub login the repository is set up with (`credential.https://github.com.username`).
fn login_of(repo: &Path) -> Option<String> {
    git::try_run(repo, &["config", "--get", CREDENTIAL_KEY])
        .map(|s| s.trim().to_string())
        .filter(|s| !s.is_empty())
}

/// The `git credential` request for a login on github.com.
fn credential_request(login: &str) -> String {
    format!("protocol=https\nhost=github.com\nusername={login}\n\n")
}

/// Logins whose token was handed back to the credential manager this session.
fn approved() -> &'static Mutex<HashSet<String>> {
    static SET: OnceLock<Mutex<HashSet<String>>> = OnceLock::new();
    SET.get_or_init(|| Mutex::new(HashSet::new()))
}

/// Tell the credential manager the token works, as git does after a successful push; GCM
/// stores a token from a new sign-in only then.
fn approve(dir: &Path, login: &str, token: &str) {
    if login.is_empty() || approved().lock().unwrap().contains(login) {
        return;
    }
    let input = format!("protocol=https\nhost=github.com\nusername={login}\npassword={token}\n\n");
    if git::run_with_input(dir, &["credential", "approve"], input.as_bytes()).is_ok() {
        approved().lock().unwrap().insert(login.to_string());
    }
}

/// Remember a token that was just obtained for `login` (see `hub::add_account`).
pub(crate) fn remember(login: &str, token: &str) {
    tokens()
        .lock()
        .unwrap()
        .insert(login.to_string(), token.to_string());
}

/// The token of `login`: from the session cache, else from `git credential fill` (GCM may
/// show its sign-in).
fn token(repo: &Path, login: &str) -> Result<String, String> {
    if let Some(t) = tokens().lock().unwrap().get(login) {
        return Ok(t.clone());
    }
    let out = git::run_with_input(
        repo,
        &["credential", "fill"],
        credential_request(login).as_bytes(),
    )
    .map_err(|e| format!("Could not get a GitHub sign-in for {login}: {e}"))?;
    let token = out
        .lines()
        .find_map(|l| l.strip_prefix("password="))
        .map(str::to_string)
        .filter(|t| !t.is_empty())
        .ok_or(format!(
            "Git Credential Manager returned no token for {login}."
        ))?;
    tokens()
        .lock()
        .unwrap()
        .insert(login.to_string(), token.clone());
    Ok(token)
}

/// Forget a login's token, so the next call asks GCM again.
fn forget(login: &str) {
    tokens().lock().unwrap().remove(login);
    approved().lock().unwrap().remove(login);
}

/// Drop the stored sign-in for the repo's login in GCM and sign in again.
pub fn sign_in_again(repo: &Path) -> Result<(), String> {
    let login = login_of(repo).ok_or("This repo has no GitHub login. Choose a profile first.")?;
    forget(&login);
    git::run_with_input(
        repo,
        &["credential", "reject"],
        credential_request(&login).as_bytes(),
    )?;
    token(repo, &login).map(|_| ())
}

/// A GitHub API client for one login.
pub(crate) struct Client {
    /// The HTTP agent (20 second timeout).
    agent: ureq::Agent,
    /// None for the endpoints that need no sign-in (gitignore templates).
    token: Option<String>,
    /// The login the token belongs to; empty for anonymous calls.
    login: String,
    /// Folder git runs in for credential calls.
    dir: PathBuf,
}

impl Client {
    /// A client for the repo's login only when its token is already known this session, so a
    /// background lookup never brings up a sign-in.
    pub(crate) fn if_signed_in(repo: &Path) -> Option<Client> {
        let login = login_of(repo)?;
        let token = tokens().lock().unwrap().get(&login).cloned()?;
        Some(Client::with_token(repo, &login, Some(token)))
    }

    /// A client for the repository's login, signing in when needed.
    fn new(repo: &Path) -> Result<Client, String> {
        let login = login_of(repo).ok_or(
            "Choose a profile with a GitHub login for this repo to see pull requests and checks.",
        )?;
        Client::for_login(repo, &login)
    }

    /// A client for one GitHub account; GCM shows its sign-in when it has no token yet.
    pub(crate) fn for_login(dir: &Path, login: &str) -> Result<Client, String> {
        let token = token(dir, login)?;
        Ok(Client::with_token(dir, login, Some(token)))
    }

    /// A client without a token, for public endpoints.
    pub(crate) fn anonymous() -> Client {
        Client::with_token(&std::env::temp_dir(), "", None)
    }

    /// A client with a known token (or none).
    pub(crate) fn with_token(dir: &Path, login: &str, token: Option<String>) -> Client {
        let agent = ureq::AgentBuilder::new()
            .timeout(Duration::from_secs(20))
            .build();
        Client {
            agent,
            token,
            login: login.to_string(),
            dir: dir.to_path_buf(),
        }
    }

    /// A request to the API with GitHub's headers and, when signed in, the token.
    fn request(&self, method: &str, path: &str) -> ureq::Request {
        let req = self
            .agent
            .request(method, &format!("{}{path}", api_base()))
            .set("Accept", "application/vnd.github+json")
            .set("X-GitHub-Api-Version", "2022-11-28")
            .set("User-Agent", "git-manager");
        match &self.token {
            Some(t) => req.set("Authorization", &format!("Bearer {t}")),
            None => req,
        }
    }

    /// Turn a response into JSON or a readable error. A success confirms the token to the
    /// credential manager; a 401 forgets it so the next call signs in again.
    fn handle(&self, result: Result<ureq::Response, ureq::Error>) -> Result<Value, String> {
        match result {
            Ok(resp) => {
                if let Some(t) = &self.token {
                    approve(&self.dir, &self.login, t);
                }
                resp.into_json().map_err(|e| e.to_string())
            }
            Err(ureq::Error::Status(code, resp)) => {
                let body: Value = resp.into_json().unwrap_or(Value::Null);
                if code == 401 {
                    forget(&self.login);
                    return Err(format!(
                        "GitHub did not accept the sign-in for {}. Use \"Sign in again\".",
                        self.login
                    ));
                }
                Err(api_message(code, &body))
            }
            Err(e) => Err(format!("Could not reach GitHub: {e}")),
        }
    }

    /// `GET` an API path (`/repos/…`), parsed as JSON.
    pub(crate) fn get(&self, path: &str) -> Result<Value, String> {
        self.logged("GET", path, || self.request("GET", path).call())
    }

    /// `POST` JSON to an API path, parsed as JSON.
    pub(crate) fn post(&self, path: &str, body: &Value) -> Result<Value, String> {
        self.logged("POST", path, || {
            self.request("POST", path).send_json(body.clone())
        })
    }

    /// Send a request and log it: method, path and duration at `debug` (`info` for writes),
    /// failures at `warn`. Headers, and so the token, are never logged.
    fn logged(
        &self,
        method: &str,
        path: &str,
        send: impl FnOnce() -> Result<ureq::Response, ureq::Error>,
    ) -> Result<Value, String> {
        let started = std::time::Instant::now();
        let result = send();
        let status = match &result {
            Ok(r) => r.status().to_string(),
            Err(ureq::Error::Status(code, _)) => code.to_string(),
            Err(_) => "no response".into(),
        };
        let shown = crate::redact::secrets(path);
        let ms = started.elapsed().as_millis();
        let level = if method == "GET" { log::Level::Debug } else { log::Level::Info };
        log::log!(level, "GitHub {method} {shown} as {:?}: {status} in {ms} ms", self.login);
        let value = self.handle(result);
        if let Err(e) = &value {
            log::warn!("GitHub {method} {shown} failed: {}", crate::redact::secrets(e));
        }
        value
    }
}

/// GitHub's error text, including the per-field messages of a 422.
fn api_message(code: u16, body: &Value) -> String {
    let mut text = body["message"]
        .as_str()
        .map(str::to_string)
        .unwrap_or_else(|| format!("GitHub answered with status {code}."));
    if let Some(errors) = body["errors"].as_array() {
        let details: Vec<String> = errors
            .iter()
            .filter_map(|e| e["message"].as_str().map(str::to_string))
            .collect();
        if !details.is_empty() {
            text = format!("{text}: {}", details.join("; "));
        }
    }
    text
}

/// A pull request from the API's JSON.
fn parse_pr(v: &Value) -> PullRequest {
    PullRequest {
        number: v["number"].as_u64().unwrap_or(0),
        title: v["title"].as_str().unwrap_or("").to_string(),
        url: v["html_url"].as_str().unwrap_or("").to_string(),
        head: v["head"]["ref"].as_str().unwrap_or("").to_string(),
        head_sha: v["head"]["sha"].as_str().unwrap_or("").to_string(),
        base: v["base"]["ref"].as_str().unwrap_or("").to_string(),
        draft: v["draft"].as_bool().unwrap_or(false),
        author: v["user"]["login"].as_str().unwrap_or("").to_string(),
    }
}

/// Open PRs whose head branch lives in this repository (not in a fork).
pub fn parse_prs(list: &Value, owner: &str, name: &str) -> Vec<PullRequest> {
    let full = format!("{owner}/{name}").to_lowercase();
    list.as_array()
        .map(|a| {
            a.iter()
                .filter(|v| {
                    v["head"]["repo"]["full_name"]
                        .as_str()
                        .is_some_and(|f| f.to_lowercase() == full)
                })
                .map(parse_pr)
                .collect()
        })
        .unwrap_or_default()
}

/// Combine check runs (GitHub Actions and apps) and commit statuses into one summary.
pub fn summarize(check_runs: &Value, statuses: &Value) -> Checks {
    let mut c = Checks::default();
    let mut first_failed: Option<String> = None;
    let mut first: Option<String> = None;
    let mut note = |url: Option<&str>, failed: bool| {
        let url = url.filter(|u| !u.is_empty()).map(str::to_string);
        if failed && first_failed.is_none() {
            first_failed = url.clone();
        }
        if first.is_none() {
            first = url;
        }
    };
    for run in check_runs["check_runs"].as_array().into_iter().flatten() {
        let url = run["html_url"].as_str();
        if run["status"].as_str() != Some("completed") {
            c.pending += 1;
            note(url, false);
            continue;
        }
        match run["conclusion"].as_str().unwrap_or("") {
            "success" | "neutral" | "skipped" => {
                c.passed += 1;
                note(url, false);
            }
            _ => {
                c.failed += 1;
                note(url, true);
            }
        }
    }
    for s in statuses["statuses"].as_array().into_iter().flatten() {
        let url = s["target_url"].as_str();
        match s["state"].as_str().unwrap_or("") {
            "success" => {
                c.passed += 1;
                note(url, false);
            }
            "pending" => {
                c.pending += 1;
                note(url, false);
            }
            _ => {
                c.failed += 1;
                note(url, true);
            }
        }
    }
    c.state = if c.failed > 0 {
        "failure"
    } else if c.pending > 0 {
        "pending"
    } else if c.passed > 0 {
        "success"
    } else {
        "none"
    }
    .into();
    c.url = first_failed.or(first);
    c
}

/// Branches (on the GitHub remote) whose checks are shown: the default branch, branches with an
/// open PR, and the remote branch of every local branch.
fn checked_branches(repo: &Path, gh: &GithubRepo, prs: &[PullRequest]) -> Vec<(String, String)> {
    let mut out: Vec<(String, String)> = Vec::new();
    let mut seen = HashSet::new();
    let mut add = |branch: &str, sha: Option<String>| {
        if let Some(sha) = sha.filter(|s| !s.is_empty())
            && seen.insert(branch.to_string())
        {
            out.push((branch.to_string(), sha));
        }
    };
    let prefix = format!("refs/remotes/{}/", gh.remote);
    if let Some(head) = git::try_run(repo, &["symbolic-ref", "--quiet", &format!("{prefix}HEAD")])
        && let Some(b) = head.trim().strip_prefix(&prefix)
    {
        add(b, rev(repo, &format!("{prefix}{b}")));
    }
    for pr in prs {
        add(&pr.head, Some(pr.head_sha.clone()));
    }
    let locals = git::try_run(
        repo,
        &["for-each-ref", "--format=%(refname:short)", "refs/heads/"],
    )
    .unwrap_or_default();
    for b in locals.lines().map(str::trim).filter(|l| !l.is_empty()) {
        add(b, rev(repo, &format!("{prefix}{b}")));
    }
    out.truncate(MAX_CHECKED);
    out
}

/// The repository's GitHub state. Never fails: errors go into [`GithubStatus::error`].
pub fn status(repo: &Path) -> GithubStatus {
    let mut st = GithubStatus {
        repo: repo_of(repo),
        login: login_of(repo),
        ..Default::default()
    };
    let Some(gh) = st.repo.clone() else {
        return st;
    };
    if let Err(e) = load_remote_state(repo, &gh, &mut st) {
        st.error = Some(e);
    }
    st
}

/// Load default branch, open pull requests and their checks into `st`.
fn load_remote_state(repo: &Path, gh: &GithubRepo, st: &mut GithubStatus) -> Result<(), String> {
    let client = Client::new(repo)?;
    let base = format!("/repos/{}/{}", gh.owner, gh.name);
    // For the default branch detection when origin/HEAD is not set (repositories that were pushed
    // rather than cloned). Not fatal: PRs and checks still load without it.
    if let Ok(info) = client.get(&base)
        && let Some(b) = info["default_branch"].as_str()
    {
        crate::branching::remember_github_default(repo, b);
        st.default_branch = Some(b.to_string());
    }
    let list = client.get(&format!("{base}/pulls?state=open&per_page=100"))?;
    st.prs = parse_prs(&list, &gh.owner, &gh.name);
    for (branch, sha) in checked_branches(repo, gh, &st.prs) {
        let runs = client.get(&format!("{base}/commits/{sha}/check-runs?per_page=100"))?;
        let statuses = client.get(&format!("{base}/commits/{sha}/status"))?;
        st.checks.push(BranchChecks {
            branch,
            sha,
            checks: summarize(&runs, &statuses),
        });
    }
    Ok(())
}

/// Push a local branch to the GitHub remote and set it as upstream. Never forces.
pub fn push(repo: &Path, branch: &str) -> Result<String, String> {
    ensure_idle(repo)?;
    let remote = repo_of(repo)
        .map(|g| g.remote)
        .or_else(|| {
            git::try_run(
                repo,
                &["config", "--get", &format!("branch.{branch}.remote")],
            )
            .map(|s| s.trim().to_string())
        })
        .unwrap_or_else(|| "origin".into());
    rev(repo, &format!("refs/heads/{branch}")).ok_or(format!("{branch} is not a local branch."))?;
    let spec = format!("refs/heads/{branch}:refs/heads/{branch}");
    git::run_env(repo, &["push", "--set-upstream", &remote, &spec], &[])?;
    Ok(format!("Pushed {branch} to {remote}."))
}

/// A suggested pull request, for the Create PR dialog.
#[derive(Serialize, Debug)]
#[serde(rename_all = "camelCase")]
pub struct PrDraft {
    /// Suggested title (the subject of a single commit, else from the branch name).
    pub title: String,
    /// Suggested body (the commit list).
    pub body: String,
    /// Commits on the branch that the base does not have.
    pub commits: usize,
    /// Commits the GitHub remote does not have yet; they are pushed before the PR is opened.
    pub unpushed: usize,
    /// The branch already exists on the GitHub remote.
    pub on_remote: bool,
    /// The GitHub remote's name.
    pub remote: String,
}

/// Suggested title and body for a PR from `head` into `base`, and what still needs pushing.
pub fn pr_draft(repo: &Path, head: &str, base: &str) -> Result<PrDraft, String> {
    let gh = repo_of(repo).ok_or("This repository has no GitHub remote.")?;
    let local = format!("refs/heads/{head}");
    rev(repo, &local).ok_or(format!("{head} is not a local branch."))?;
    let remote_head = format!("refs/remotes/{}/{head}", gh.remote);
    let remote_base = format!("refs/remotes/{}/{base}", gh.remote);
    let base_ref = if rev(repo, &remote_base).is_some() {
        remote_base
    } else {
        format!("refs/heads/{base}")
    };
    let log = git::run(
        repo,
        &[
            "log",
            "--reverse",
            "--no-merges",
            "--format=%s",
            &format!("{base_ref}..{local}"),
        ],
    )?;
    let subjects: Vec<&str> = log.lines().filter(|l| !l.trim().is_empty()).collect();
    let on_remote = rev(repo, &remote_head).is_some();
    let range = if on_remote {
        format!("{remote_head}..{local}")
    } else {
        format!("{base_ref}..{local}")
    };
    let count = |r: &str| -> usize {
        git::try_run(repo, &["rev-list", "--count", r])
            .and_then(|s| s.trim().parse().ok())
            .unwrap_or(0)
    };
    let title = if subjects.len() == 1 {
        subjects[0].to_string()
    } else {
        let words = head.replace(['-', '_', '/'], " ");
        let mut c = words.chars();
        c.next()
            .map(|f| f.to_uppercase().collect::<String>() + c.as_str())
            .unwrap_or_default()
    };
    let body = if subjects.len() > 1 {
        subjects
            .iter()
            .map(|s| format!("- {s}"))
            .collect::<Vec<_>>()
            .join("\n")
    } else {
        String::new()
    };
    Ok(PrDraft {
        title,
        body,
        commits: count(&format!("{base_ref}..{local}")),
        unpushed: count(&range),
        on_remote,
        remote: gh.remote,
    })
}

/// Open a pull request for a branch that is already pushed.
pub fn create_pr(
    repo: &Path,
    head: &str,
    base: &str,
    title: &str,
    body: &str,
    draft: bool,
) -> Result<PullRequest, String> {
    let gh = repo_of(repo).ok_or("This repository has no GitHub remote.")?;
    if title.trim().is_empty() {
        return Err("Give the pull request a title.".into());
    }
    let local = rev(repo, &format!("refs/heads/{head}"));
    let remote = rev(repo, &format!("refs/remotes/{}/{head}", gh.remote));
    if remote.is_none() || local != remote {
        return Err(format!(
            "Push {head} first: {} does not have its latest commit.",
            gh.remote
        ));
    }
    let client = Client::new(repo)?;
    let v = client.post(
        &format!("/repos/{}/{}/pulls", gh.owner, gh.name),
        &serde_json::json!({
            "title": title.trim(),
            "head": head,
            "base": base,
            "body": body,
            "draft": draft,
        }),
    )?;
    Ok(parse_pr(&v))
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    #[test]
    fn remote_urls() {
        let ok = |u: &str| parse_remote(u).map(|(o, n)| format!("{o}/{n}"));
        assert_eq!(
            ok("https://github.com/lea/card.git").as_deref(),
            Some("lea/card")
        );
        assert_eq!(
            ok("https://github.com/lea/card").as_deref(),
            Some("lea/card")
        );
        assert_eq!(
            ok("https://user@github.com/lea/card.git/").as_deref(),
            Some("lea/card")
        );
        assert_eq!(
            ok("git@github.com:lea/card.git").as_deref(),
            Some("lea/card")
        );
        assert_eq!(
            ok("ssh://git@github.com/lea/card.git").as_deref(),
            Some("lea/card")
        );
        assert_eq!(ok("https://gitlab.com/lea/card.git"), None);
        assert_eq!(ok("https://github.com/lea"), None);
        assert_eq!(ok("C:/repos/origin.git"), None);
    }

    #[test]
    fn checks_are_summarized() {
        let runs = json!({ "check_runs": [
            { "status": "completed", "conclusion": "success", "html_url": "https://x/1" },
            { "status": "completed", "conclusion": "skipped", "html_url": "https://x/2" },
            { "status": "in_progress", "conclusion": null, "html_url": "https://x/3" },
        ]});
        let none = json!({ "statuses": [] });
        let c = summarize(&runs, &none);
        assert_eq!(
            (c.state.as_str(), c.passed, c.pending, c.failed),
            ("pending", 2, 1, 0)
        );
        assert_eq!(c.url.as_deref(), Some("https://x/1"));

        let statuses = json!({ "statuses": [
            { "state": "success", "target_url": "https://s/1" },
            { "state": "error", "target_url": "https://s/2" },
        ]});
        let c = summarize(&runs, &statuses);
        assert_eq!((c.state.as_str(), c.failed), ("failure", 1));
        assert_eq!(c.url.as_deref(), Some("https://s/2"));

        assert_eq!(summarize(&json!({}), &json!({})).state, "none");
    }

    #[test]
    fn fork_prs_are_left_out() {
        let list = json!([
            { "number": 4, "title": "Search", "html_url": "https://github.com/lea/card/pull/4",
              "draft": false, "user": { "login": "lea" },
              "head": { "ref": "search", "sha": "abc", "repo": { "full_name": "Lea/Card" } },
              "base": { "ref": "main" } },
            { "number": 5, "title": "From a fork", "html_url": "u", "draft": true,
              "user": { "login": "other" },
              "head": { "ref": "main", "sha": "def", "repo": { "full_name": "other/card" } },
              "base": { "ref": "main" } },
            { "number": 6, "title": "Fork deleted", "html_url": "u",
              "head": { "ref": "x", "sha": "1", "repo": null }, "base": { "ref": "main" } }
        ]);
        let prs = parse_prs(&list, "lea", "card");
        assert_eq!(prs.len(), 1);
        assert_eq!(prs[0].number, 4);
        assert_eq!(prs[0].head, "search");
        assert_eq!(prs[0].author, "lea");
    }

    #[test]
    fn api_errors_include_field_messages() {
        let body = json!({ "message": "Validation Failed",
            "errors": [{ "message": "A pull request already exists for lea:search." }] });
        assert_eq!(
            api_message(422, &body),
            "Validation Failed: A pull request already exists for lea:search."
        );
        assert_eq!(
            api_message(500, &Value::Null),
            "GitHub answered with status 500."
        );
    }
}
