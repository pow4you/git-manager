//! The forge layer: what the app reads from and asks of the host behind a remote (GitHub or
//! GitLab), behind one set of functions.
//!
//! Each provider is a plain module of functions (`github`, `gitlab`) that take an [`http::Client`]
//! and a [`ForgeRepo`]; this module picks one by [`Kind`] with a `match`. What does not depend on
//! the host (which branches to check, pushing, the draft of a request) lives here once.
//!
//! The host type comes from a rule: github.com and gitlab.com are built in, other hosts (GitHub
//! Enterprise, self-hosted GitLab) are named in Settings. Names are never guessed.
//!
//! Auth (see `auth.rs`): the token comes from git's credential helper through `git credential
//! fill`, for the login the repo is pinned to, and is kept in memory only.

pub mod auth;
pub mod authors;
pub mod cache;
pub mod github;
pub mod gitlab;
pub mod http;
pub mod outgoing;
pub mod owners;
pub mod pipelines;
pub mod releases;
pub mod requests;
pub mod secrets;

use std::collections::{BTreeMap, HashMap, HashSet};
use std::sync::Mutex;

use serde::{Deserialize, Serialize};

use crate::core::repo_ctx::RepoCtx;
use crate::services::branches::branching::in_words;
use crate::services::changes::engine::telling;
use crate::services::remotes;

pub use auth::{sign_in, sign_in_again};
use http::Client;
pub use outgoing::push;

/// Which kind of forge a host runs.
#[derive(Serialize, Deserialize, Debug, Clone, Copy, PartialEq, Eq, Hash)]
#[serde(rename_all = "lowercase")]
pub enum Kind {
    /// github.com or GitHub Enterprise.
    Github,
    /// gitlab.com or a self-hosted GitLab.
    Gitlab,
}

impl Kind {
    /// The name shown in messages.
    pub fn label(self) -> &'static str {
        match self {
            Kind::Github => "GitHub",
            Kind::Gitlab => "GitLab",
        }
    }

    /// Reads `github` or `gitlab` (from a Settings rule).
    fn parse(s: &str) -> Option<Kind> {
        match s.trim().to_lowercase().as_str() {
            "github" => Some(Kind::Github),
            "gitlab" => Some(Kind::Gitlab),
            _ => None,
        }
    }
}

/// A forge host: its name (with a port when the https URL has one) and kind.
#[derive(Debug, Clone, PartialEq, Eq, Hash)]
pub struct Host {
    /// The host name, lower case, e.g. `github.com` or `gitlab.example.org:8443`.
    pub name: String,
    /// What runs there.
    pub kind: Kind,
}

impl Host {
    /// github.com, the host used when nothing else says which.
    pub fn github_com() -> Host {
        Host {
            name: "github.com".into(),
            kind: Kind::Github,
        }
    }

    /// The host by name, when a rule says what it is.
    pub fn named(ctx: &RepoCtx, name: &str) -> Option<Host> {
        let name = name.trim().to_lowercase();
        kind_of(ctx, &name).map(|kind| Host { name, kind })
    }

    /// The REST API base URL. `GIT_MANAGER_GITHUB_API` and `GIT_MANAGER_GITLAB_API` override
    /// it for github.com and gitlab.com, for tests.
    pub fn api_base(&self) -> String {
        let over = |var: &str| std::env::var(var).ok();
        match (self.kind, self.name.as_str()) {
            (Kind::Github, "github.com") => {
                over("GIT_MANAGER_GITHUB_API").unwrap_or_else(|| "https://api.github.com".into())
            }
            (Kind::Gitlab, "gitlab.com") => {
                over("GIT_MANAGER_GITLAB_API").unwrap_or_else(|| "https://gitlab.com/api/v4".into())
            }
            (Kind::Github, host) => format!("https://{host}/api/v3"),
            (Kind::Gitlab, host) => format!("https://{host}/api/v4"),
        }
    }

    /// The GraphQL API's URL: next to the REST API's version (`/api/graphql`), or under
    /// `api.github.com`.
    pub fn graphql_url(&self) -> String {
        let base = self.api_base();
        let root = base.strip_suffix("/v3").or_else(|| base.strip_suffix("/v4"));
        format!("{}/graphql", root.unwrap_or(&base))
    }
}

/// Host rules from Settings (host to kind), on top of the built-in ones.
#[derive(Default)]
struct HostRules(Mutex<BTreeMap<String, Kind>>, Mutex<HashSet<String>>);

/// Take the host rules from Settings (`forgeHosts`); unknown kinds are skipped.
pub fn install_rules(ctx: &RepoCtx, rules: &BTreeMap<String, String>) {
    let map = rules
        .iter()
        .filter_map(|(h, k)| Some((h.trim().to_lowercase(), Kind::parse(k)?)))
        .collect();
    let gitea = rules
        .iter()
        .filter(|(_, k)| k.trim().eq_ignore_ascii_case("gitea"))
        .map(|(h, _)| h.trim().to_lowercase())
        .collect();
    let known = ctx.shared::<HostRules>();
    *known.0.lock().unwrap_or_else(|e| e.into_inner()) = map;
    *known.1.lock().unwrap_or_else(|e| e.into_inner()) = gitea;
}

/// Whether Settings says `host` runs Gitea or Forgejo: the app signs in there, no more.
pub fn is_gitea(ctx: &RepoCtx, host: &str) -> bool {
    let known = ctx.shared::<HostRules>();
    known.1.lock().unwrap_or_else(|e| e.into_inner()).contains(&host.to_lowercase())
}

/// What runs on `host`: a Settings rule, else github.com and gitlab.com; None for any other.
pub fn kind_of(ctx: &RepoCtx, host: &str) -> Option<Kind> {
    let host = host.to_lowercase();
    let rules = ctx.shared::<HostRules>();
    let rules = rules.0.lock().unwrap_or_else(|e| e.into_inner());
    let bare = host.split(':').next().unwrap_or(&host);
    if let Some(k) = rules.get(&host).or_else(|| rules.get(bare)) {
        return Some(*k);
    }
    match bare {
        "github.com" => Some(Kind::Github),
        "gitlab.com" => Some(Kind::Gitlab),
        _ => None,
    }
}

/// The repository on a forge that a git remote points to.
#[derive(Serialize, Deserialize, Debug, Clone, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct ForgeRepo {
    /// GitHub or GitLab.
    pub kind: Kind,
    /// The host, e.g. `github.com`.
    pub host: String,
    /// The owner: a user or organization on GitHub, a namespace (`group/subgroup`) on GitLab.
    pub owner: String,
    /// The repository name.
    pub name: String,
    /// Name of the git remote that points to it.
    pub remote: String,
    /// The repository's page, `https://host/owner/name`.
    pub web_url: String,
}

impl ForgeRepo {
    /// The host it lives on.
    pub fn host(&self) -> Host {
        Host {
            name: self.host.clone(),
            kind: self.kind,
        }
    }
}

/// Host and path (`owner/name`, or `group/sub/name`) of an https, ssh or scp-style remote URL.
/// The port stays on an https host (the API is there too) and is dropped for ssh.
pub fn parse_url(url: &str) -> Option<(String, String)> {
    let url = url.trim();
    let (host, path) = if let Some((scheme, rest)) = url.split_once("://") {
        let (authority, path) = rest.split_once('/')?;
        let authority = authority.rsplit_once('@').map_or(authority, |(_, h)| h);
        let host = match scheme {
            "https" | "http" => authority,
            "ssh" | "git+ssh" => authority.split(':').next()?,
            _ => return None,
        };
        (host, path)
    } else {
        // scp style, `git@host:owner/name.git`; the user part keeps Windows paths out.
        let (user_host, path) = url.split_once(':')?;
        let (_, host) = user_host.split_once('@')?;
        (host, path)
    };
    let path = path.trim_matches('/');
    let path = path
        .strip_suffix(".git")
        .unwrap_or(path)
        .trim_end_matches('/');
    if host.is_empty() || path.is_empty() || path.split('/').any(str::is_empty) {
        return None;
    }
    Some((host.to_lowercase(), path.to_string()))
}

/// The forge repository behind a remote URL, when its host has a rule. GitHub paths are
/// exactly `owner/name`; GitLab ones may have subgroups.
pub fn parse_remote(ctx: &RepoCtx, url: &str) -> Option<(Host, String, String)> {
    let (host, path) = parse_url(url)?;
    let host = Host::named(ctx, &host)?;
    let (owner, name) = path.rsplit_once('/')?;
    if host.kind == Kind::Github && owner.contains('/') {
        return None;
    }
    Some((host, owner.to_string(), name.to_string()))
}

/// The forge repository behind the main remote, or behind the first remote on a known host.
pub fn repo_of(ctx: &RepoCtx) -> Option<ForgeRepo> {
    let remotes = ctx.try_run(&["remote"])?;
    let mut names: Vec<&str> = remotes
        .lines()
        .map(str::trim)
        .filter(|l| !l.is_empty())
        .collect();
    let main = remotes::main(ctx);
    names.sort_by_key(|n| main.as_deref() != Some(*n));
    names.into_iter().find_map(|remote| {
        // The URL as git uses it (after `insteadOf` rewrites), else as configured.
        let (host, owner, name) = ctx.try_run(&["remote", "get-url", remote])
            .and_then(|url| parse_remote(ctx, &url))
            .or_else(|| {
                let key = format!("remote.{remote}.url");
                parse_remote(ctx, &ctx.try_run(&["config", "--get", &key])?)
            })?;
        Some(ForgeRepo {
            web_url: format!("https://{}/{owner}/{name}", host.name),
            kind: host.kind,
            host: host.name,
            owner,
            name,
            remote: remote.to_string(),
        })
    })
}

/// The host whose account a repository uses: its forge's, else github.com.
pub fn account_host(ctx: &RepoCtx) -> Host {
    repo_of(ctx)
        .map(|r| r.host())
        .unwrap_or_else(Host::github_com)
}

/// An open pull request (GitHub) or merge request (GitLab).
#[derive(Serialize, Deserialize, Debug, Clone, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct PullRequest {
    /// The number: GitHub's PR number, GitLab's `iid` (`!12`).
    pub number: u64,
    /// The title.
    pub title: String,
    /// Its page.
    pub url: String,
    /// The branch it merges from.
    pub head: String,
    /// The commit at the head of that branch.
    pub head_sha: String,
    /// The branch it merges into.
    pub base: String,
    /// A draft.
    pub draft: bool,
    /// The author's login.
    pub author: String,
    /// The head branch lives in a fork; it can be fetched as `pull/<n>/head`
    /// (GitLab: `merge-requests/<n>/head`) but not as a branch of the remote.
    #[serde(default)]
    pub fork: bool,
    /// Where review stands: `approved`, `changes` (changes requested), `waiting` (reviewers
    /// asked, no verdict yet) or `none`.
    #[serde(default = "no_review")]
    pub review: String,
}

/// The review state of a request nobody was asked to review.
pub(crate) fn no_review() -> String {
    "none".into()
}

/// The combined check (GitHub) or pipeline job (GitLab) results of one commit.
#[derive(Serialize, Deserialize, Debug, Clone, Default, PartialEq)]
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

/// Counts check results into [`Checks`], keeping the page of the first failure (else the first).
#[derive(Default)]
pub(crate) struct Tally {
    checks: Checks,
    first_failed: Option<String>,
    first: Option<String>,
}

/// How one check ended, for [`Tally::add`].
pub(crate) enum Outcome {
    Passed,
    Failed,
    Pending,
}

impl Tally {
    /// Count one check.
    pub(crate) fn add(&mut self, outcome: Outcome, url: Option<&str>) {
        let url = url.filter(|u| !u.is_empty()).map(str::to_string);
        match outcome {
            Outcome::Passed => self.checks.passed += 1,
            Outcome::Pending => self.checks.pending += 1,
            Outcome::Failed => {
                self.checks.failed += 1;
                if self.first_failed.is_none() {
                    self.first_failed = url.clone();
                }
            }
        }
        if self.first.is_none() {
            self.first = url;
        }
    }

    /// The summary.
    pub(crate) fn finish(self) -> Checks {
        let mut c = self.checks;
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
        c.url = self.first_failed.or(self.first);
        c
    }
}

/// The checks of one branch's tip.
#[derive(Serialize, Deserialize, Debug, Clone)]
#[serde(rename_all = "camelCase")]
pub struct BranchChecks {
    /// Branch name on the forge remote.
    pub branch: String,
    /// The commit the checks ran on.
    pub sha: String,
    /// The combined results.
    pub checks: Checks,
}

/// What the toolbar and sidebar show about the forge for a repository.
#[derive(Serialize, Deserialize, Debug, Default, Clone)]
#[serde(rename_all = "camelCase")]
pub struct ForgeStatus {
    /// The forge repository, if a remote points to one.
    pub repo: Option<ForgeRepo>,
    /// The login the repository uses on that host.
    pub login: Option<String>,
    /// Open pull or merge requests.
    pub prs: Vec<PullRequest>,
    /// Check results of the branches with requests (at most [`MAX_CHECKED`]).
    pub checks: Vec<BranchChecks>,
    /// The repository's default branch on the forge.
    pub default_branch: Option<String>,
    /// Why requests and checks could not be loaded; the rest of the app works without them.
    pub error: Option<String>,
    /// When `prs`, `checks` and `default_branch` were read (Unix seconds); None before the
    /// first answer.
    pub fetched_at: Option<u64>,
    /// They come from the cache on disk, not from the forge just now.
    #[serde(default)]
    pub stale: bool,
    /// Recent pipeline runs on the checked-out and the default branch, newest first.
    #[serde(default)]
    pub pipelines: Vec<pipelines::Pipeline>,
    /// Releases, newest first (drafts only when the account may see them).
    #[serde(default)]
    pub releases: Vec<releases::Release>,
    /// Why pipelines or releases could not be loaded; requests and checks may still be there.
    #[serde(default)]
    pub extras_error: Option<String>,
}

/// The most branches whose checks are loaded.
const MAX_CHECKED: usize = 20;

/// Branches as the forge remote has them, each with its commit.
struct RemoteTips {
    /// The remote's default branch, when `origin/HEAD` names it.
    default: Option<(String, String)>,
    /// The remote branch of every local branch.
    locals: Vec<(String, String)>,
}

/// Read [`RemoteTips`] from the remote-tracking branches.
fn remote_tips(ctx: &RepoCtx, fr: &ForgeRepo) -> RemoteTips {
    let prefix = format!("refs/remotes/{}/", fr.remote);
    let tip = |b: &str| Some((b.to_string(), ctx.rev(&format!("{prefix}{b}"))?));
    let default = ctx
        .try_run(&["symbolic-ref", "--quiet", &format!("{prefix}HEAD")])
        .and_then(|head| tip(head.trim().strip_prefix(&prefix)?));
    let locals = ctx
        .try_run(&["for-each-ref", "--format=%(refname:short)", "refs/heads/"])
        .unwrap_or_default();
    RemoteTips {
        default,
        locals: locals
            .lines()
            .map(str::trim)
            .filter(|l| !l.is_empty())
            .filter_map(tip)
            .collect(),
    }
}

/// Branches (on the forge remote) whose checks are shown: the default branch, branches with an
/// open request, and the remote branch of every local branch.
fn checked_branches(tips: &RemoteTips, prs: &[PullRequest]) -> Vec<(String, String)> {
    let mut out: Vec<(String, String)> = Vec::new();
    let mut seen = HashSet::new();
    let mut add = |branch: &str, sha: &str| {
        if !sha.is_empty() && seen.insert(branch.to_string()) {
            out.push((branch.to_string(), sha.to_string()));
        }
    };
    if let Some((branch, sha)) = &tips.default {
        add(branch, sha);
    }
    for pr in prs {
        // A fork's branch name may match one of ours; its checks are found by commit.
        let key = if pr.fork {
            format!("pr/{}", pr.number)
        } else {
            pr.head.clone()
        };
        add(&key, &pr.head_sha);
    }
    for (branch, sha) in &tips.locals {
        add(branch, sha);
    }
    out.truncate(MAX_CHECKED);
    out
}

/// The repository's forge state. Never fails: errors go into [`ForgeStatus::error`]. A
/// good answer is saved in `cache.db`, and a failed one shows the last saved state.
pub fn status(ctx: &RepoCtx) -> ForgeStatus {
    let Some(fr) = repo_of(ctx) else {
        return ForgeStatus::default();
    };
    let mut st = ForgeStatus {
        login: auth::login_of(ctx, &fr.host()),
        repo: Some(fr.clone()),
        ..Default::default()
    };
    match load_remote_state(ctx, &fr, &mut st) {
        Ok(()) => {
            st.fetched_at = Some(cache::now());
            cache::save(ctx, &st);
        }
        Err(e) => {
            st.error = Some(e);
            if let Some(old) = cache::load(ctx)
                && old.repo.as_ref() == Some(&fr)
            {
                st.prs = old.prs;
                st.checks = old.checks;
                st.default_branch = old.default_branch;
                st.pipelines = old.pipelines;
                st.releases = old.releases;
                st.fetched_at = old.fetched_at;
                st.stale = true;
            }
        }
    }
    st
}

/// What one GitHub query answers: everything [`load_remote_state`] otherwise asks for request by
/// request.
pub(crate) struct Overview {
    /// The repository's default branch.
    pub default_branch: Option<String>,
    /// Open requests, their review state included.
    pub prs: Vec<PullRequest>,
    /// Checks by commit: of the requests' heads and of the commits asked for.
    pub checks: HashMap<String, Checks>,
}

/// Load default branch, open requests and their checks into `st`.
fn load_remote_state(ctx: &RepoCtx, fr: &ForgeRepo, st: &mut ForgeStatus) -> Result<(), String> {
    let client = Client::for_repo(ctx, fr)?;
    let tips = remote_tips(ctx, fr);
    let shas: Vec<String> = checked_branches(&tips, &[]).into_iter().map(|(_, sha)| sha).collect();
    // One query on GitHub. When it fails (a token that may not read checks, a GitHub Enterprise
    // without a field), the REST calls below answer or say why not.
    let mut overview = match fr.kind {
        Kind::Github => github::overview(&client, fr, &shas).ok(),
        Kind::Gitlab => None,
    };
    // For the default branch detection when origin/HEAD is not set (repositories that were pushed
    // rather than cloned). Not fatal: requests and checks still load without it.
    let default = match (&mut overview, fr.kind) {
        (Some(o), _) => Ok(o.default_branch.take()),
        (None, Kind::Github) => github::default_branch(&client, fr),
        (None, Kind::Gitlab) => gitlab::default_branch(&client, fr),
    };
    if let Ok(Some(b)) = default {
        crate::services::branches::branching::remember_github_default(ctx, &b);
        st.default_branch = Some(b);
    }
    st.prs = match (&mut overview, fr.kind) {
        (Some(o), _) => std::mem::take(&mut o.prs),
        (None, Kind::Github) => github::open_requests(&client, fr)?,
        (None, Kind::Gitlab) => gitlab::open_requests(&client, fr)?,
    };
    for (branch, sha) in checked_branches(&tips, &st.prs) {
        let checks = match (&overview, fr.kind) {
            (Some(o), _) => o.checks.get(&sha).cloned().unwrap_or_else(|| Tally::default().finish()),
            (None, Kind::Github) => github::checks(&client, fr, &sha)?,
            (None, Kind::Gitlab) => gitlab::checks(&client, fr, &sha)?,
        };
        st.checks.push(BranchChecks {
            branch,
            sha,
            checks,
        });
    }
    if overview.is_none() {
        requests::add_reviews(&client, fr, &mut st.prs);
    }
    requests::forget_closed(ctx, fr, &st.prs);
    // Pipelines and releases are extras: when they fail (Actions or CI turned off, no access),
    // requests and checks still show.
    let mut problems = Vec::new();
    let prefix = format!("refs/remotes/{}/", fr.remote);
    let default = st.default_branch.clone().or_else(|| {
        ctx.try_run(&["symbolic-ref", "--quiet", &format!("{prefix}HEAD")])
            .and_then(|h| h.trim().strip_prefix(&prefix).map(str::to_string))
    });
    let branches = pipelines::branches(ctx, default.as_deref());
    match pipelines::load(&client, fr, &branches) {
        Ok(list) => st.pipelines = list,
        Err(e) => problems.push(e),
    }
    match releases::load(&client, fr) {
        Ok(list) => st.releases = list,
        Err(e) => problems.push(e),
    }
    if !problems.is_empty() {
        st.extras_error = Some(problems.join(" "));
    }
    Ok(())
}

/// The forge repository and a signed-in client for it, for an action the user asked for.
pub(crate) fn connect(ctx: &RepoCtx) -> Result<(ForgeRepo, Client), String> {
    let fr = repo_of(ctx).ok_or(NO_FORGE)?;
    let client = Client::for_repo(ctx, &fr)?;
    Ok((fr, client))
}

/// The subjects of the commits in `range` without merges, newest first: what a request's text and
/// a release's notes list.
pub(crate) fn subjects_in(ctx: &RepoCtx, range: &str) -> Result<Vec<String>, String> {
    let log = ctx.run(&["log", "--no-merges", "--format=%s", range])?;
    Ok(log.lines().filter(|l| !l.trim().is_empty()).map(String::from).collect())
}

/// Commit subjects as a Markdown list, the body of a request or the notes of a release.
pub(crate) fn bullet_list(subjects: &[String]) -> String {
    subjects
        .iter()
        .map(|s| format!("- {s}"))
        .collect::<Vec<_>>()
        .join("\n")
}

/// A suggested pull or merge request, for the Create dialog.
#[derive(Serialize, Debug)]
#[serde(rename_all = "camelCase")]
pub struct PrDraft {
    /// Suggested title (see [`title_for`]).
    pub title: String,
    /// Suggested body (the commit list).
    pub body: String,
    /// Commits on the branch that the base does not have.
    pub commits: usize,
    /// Commits the forge remote does not have yet; they are pushed before the request opens.
    pub unpushed: usize,
    /// The branch already exists on the forge remote.
    pub on_remote: bool,
    /// The forge remote's name.
    pub remote: String,
    /// Who CODEOWNERS names for the changed files.
    pub reviewers: Vec<owners::Reviewer>,
}

/// The message when a repository has no remote on a known host.
const NO_FORGE: &str = "This repository has no GitHub or GitLab remote.";

/// The title for a request from `head` with these commits (newest first): the subject of a single
/// one; for several, the branch name in words and the commit that says most ("Search box: Add
/// highlightMatch"), or one of the two when they are the same.
pub(crate) fn title_for(head: &str, subjects: &[String]) -> String {
    if let [only] = subjects {
        return only.clone();
    }
    let branch = in_words(head);
    let commit = telling(subjects.iter().rev().map(String::as_str)).trim();
    if commit.is_empty() || commit.to_lowercase() == branch.to_lowercase() {
        branch
    } else if branch.is_empty() {
        commit.to_string()
    } else {
        format!("{branch}: {commit}")
    }
}

/// Suggested title and body for a request from `head` into `base`, and what still needs pushing.
pub fn pr_draft(ctx: &RepoCtx, head: &str, base: &str) -> Result<PrDraft, String> {
    let fr = repo_of(ctx).ok_or(NO_FORGE)?;
    let local = format!("refs/heads/{head}");
    ctx.rev(&local).ok_or(format!("{head} is not a local branch."))?;
    let remote_head = format!("refs/remotes/{}/{head}", fr.remote);
    let remote_base = format!("refs/remotes/{}/{base}", fr.remote);
    let base_ref = if ctx.rev(&remote_base).is_some() {
        remote_base
    } else {
        format!("refs/heads/{base}")
    };
    let subjects = subjects_in(ctx, &format!("{base_ref}..{local}"))?;
    let on_remote = ctx.rev(&remote_head).is_some();
    let range = if on_remote {
        format!("{remote_head}..{local}")
    } else {
        format!("{base_ref}..{local}")
    };
    let count = |r: &str| -> usize {
        ctx.try_run(&["rev-list", "--count", r])
            .and_then(|s| s.trim().parse().ok())
            .unwrap_or(0)
    };
    let title = title_for(head, &subjects);
    let body = if subjects.len() > 1 {
        bullet_list(&subjects)
    } else {
        String::new()
    };
    Ok(PrDraft {
        title,
        body,
        commits: count(&format!("{base_ref}..{local}")),
        unpushed: count(&range),
        on_remote,
        reviewers: owners::suggest(ctx, &fr, &base_ref, &local),
        remote: fr.remote,
    })
}

/// Open a pull or merge request for a branch that is already pushed.
pub fn create_request(
    ctx: &RepoCtx,
    head: &str,
    base: &str,
    title: &str,
    body: &str,
    draft: bool,
) -> Result<PullRequest, String> {
    let fr = repo_of(ctx).ok_or(NO_FORGE)?;
    if title.trim().is_empty() {
        return Err("Give the request a title.".into());
    }
    let local = ctx.rev(&format!("refs/heads/{head}"));
    let remote = ctx.rev(&format!("refs/remotes/{}/{head}", fr.remote));
    if remote.is_none() || local != remote {
        return Err(format!(
            "Push {head} first: {} does not have its latest commit.",
            fr.remote
        ));
    }
    let client = Client::for_repo(ctx, &fr)?;
    let new = NewRequest {
        head,
        base,
        title: title.trim(),
        body,
        draft,
    };
    match fr.kind {
        Kind::Github => github::create_request(&client, &fr, &new),
        Kind::Gitlab => gitlab::create_request(&client, &fr, &new),
    }
}

/// The open requests of the forge repository, asked now.
pub(crate) fn open_requests(client: &Client, fr: &ForgeRepo) -> Result<Vec<PullRequest>, String> {
    match fr.kind {
        Kind::Github => github::open_requests(client, fr),
        Kind::Gitlab => gitlab::open_requests(client, fr),
    }
}

/// Let a request merge into another branch.
pub(crate) fn set_base(client: &Client, fr: &ForgeRepo, number: u64, base: &str) -> Result<(), String> {
    match fr.kind {
        Kind::Github => github::set_base(client, fr, number, base),
        Kind::Gitlab => gitlab::set_base(client, fr, number, base),
    }
}

/// What a new pull or merge request is made of.
pub(crate) struct NewRequest<'a> {
    /// The branch it merges from.
    pub head: &'a str,
    /// The branch it merges into.
    pub base: &'a str,
    /// The title, trimmed.
    pub title: &'a str,
    /// The description.
    pub body: &'a str,
    /// Open as a draft.
    pub draft: bool,
}

/// What a new repository on a forge is made of.
pub(crate) struct NewRepository<'a> {
    /// The signed-in account.
    pub login: &'a str,
    /// Who owns it: the account, or one of its organizations or groups.
    pub owner: &'a str,
    /// Its name, which is its address too.
    pub name: &'a str,
    /// Its description; may be empty.
    pub description: &'a str,
    /// Only people who are invited see it.
    pub private: bool,
}

/// A repository that was just made.
pub(crate) struct CreatedRepo {
    /// The https URL to push to.
    pub clone_url: String,
    /// Its page.
    pub web_url: String,
}

/// Where the account can make repositories besides under its own name: GitHub organizations,
/// GitLab groups.
pub(crate) fn owners_besides(client: &Client) -> Result<Vec<String>, String> {
    match client.host.kind {
        Kind::Github => github::organizations(client),
        Kind::Gitlab => gitlab::groups(client),
    }
}

/// Make an empty repository on the client's host.
pub(crate) fn create_repository(client: &Client, r: &NewRepository) -> Result<CreatedRepo, String> {
    match client.host.kind {
        Kind::Github => github::create_repository(client, r),
        Kind::Gitlab => gitlab::create_repository(client, r),
    }
}

/// What the forge says about a newly signed-in account; the frontend turns it into a profile.
#[derive(Serialize, Debug)]
#[serde(rename_all = "camelCase")]
pub struct NewAccount {
    /// The host the account is on.
    pub host: String,
    /// The login (GitLab: username).
    pub login: String,
    /// Display name; the login when the account has none.
    pub name: String,
    /// The account's private commit address (`noreply`), suggested as the commit email.
    pub noreply: String,
    /// Verified addresses, when the token may read them.
    pub emails: Vec<String>,
}

/// Who a token belongs to on `host`, with the account's addresses.
pub(crate) fn account(client: &Client) -> Result<NewAccount, String> {
    match client.host.kind {
        Kind::Github => github::account(client),
        Kind::Gitlab => gitlab::account(client),
    }
}

/// A repository the Clone dialog offers.
#[derive(Serialize, Debug, Clone)]
#[serde(rename_all = "camelCase")]
pub struct RemoteRepo {
    /// The host it is on.
    pub host: String,
    /// `owner/name` (GitLab: the full namespace path).
    pub full_name: String,
    /// The https URL to clone.
    pub clone_url: String,
    /// Its description; empty when it has none.
    pub description: String,
    /// Not public.
    pub private: bool,
    /// A fork of another repository.
    pub fork: bool,
    /// ISO time of the last push (GitLab: last activity).
    pub pushed_at: String,
    /// The signed-in account that lists it; that account is used to clone it.
    pub account: String,
    /// About what a full clone downloads, in bytes, when the forge says (GitLab only to
    /// members with the Reporter role and up).
    pub size: Option<u64>,
}

/// About how big the repository behind `repo`'s forge remote is in full, in bytes; None when
/// it has no forge remote, the forge cannot be reached or does not say.
pub fn repo_size(ctx: &RepoCtx) -> Option<u64> {
    let fr = repo_of(ctx)?;
    let client = Client::for_repo(ctx, &fr).ok()?;
    match fr.kind {
        Kind::Github => github::repo_size(&client, &fr),
        Kind::Gitlab => gitlab::repo_size(&client, &fr),
    }
    .ok()
    .flatten()
}

/// Pages of 100 repositories read per account.
const REPO_PAGES: usize = 5;

/// The repositories an account can see, most recently pushed first by the forge.
pub(crate) fn repositories(client: &Client, login: &str) -> Result<Vec<RemoteRepo>, String> {
    let mut out = Vec::new();
    for page in 1..=REPO_PAGES {
        let batch = match client.host.kind {
            Kind::Github => github::repositories(client, login, page)?,
            Kind::Gitlab => gitlab::repositories(client, login, page)?,
        };
        let last = batch.len() < 100;
        out.extend(batch);
        if last {
            break;
        }
    }
    Ok(out)
}

/// The URL of an account's profile picture; None when the forge has none.
pub(crate) fn avatar_url(ctx: &RepoCtx, host: &Host, login: &str) -> Option<String> {
    match host.kind {
        Kind::Github if host.name == "github.com" => {
            let base = std::env::var("GIT_MANAGER_AVATAR_BASE")
                .unwrap_or_else(|_| "https://avatars.githubusercontent.com".into());
            Some(format!("{base}/{login}?s=96"))
        }
        // A company's own host often answers only accounts.
        Kind::Github => github::avatar_url(&Client::known(host, ctx), login),
        Kind::Gitlab => gitlab::avatar_url(&Client::known(host, ctx), login),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn remote_urls() {
        let ctx = &RepoCtx::open(std::env::temp_dir());
        let ok =
            |u: &str| parse_remote(ctx, u).map(|(h, o, n)| format!("{}:{:?}:{o}/{n}", h.name, h.kind));
        assert_eq!(
            ok("https://github.com/lea/card.git").as_deref(),
            Some("github.com:Github:lea/card")
        );
        assert_eq!(
            ok("https://github.com/lea/card").as_deref(),
            Some("github.com:Github:lea/card")
        );
        assert_eq!(
            ok("https://user@github.com/lea/card.git/").as_deref(),
            Some("github.com:Github:lea/card")
        );
        assert_eq!(
            ok("git@github.com:lea/card.git").as_deref(),
            Some("github.com:Github:lea/card")
        );
        assert_eq!(
            ok("ssh://git@github.com/lea/card.git").as_deref(),
            Some("github.com:Github:lea/card")
        );
        assert_eq!(ok("https://github.com/lea"), None);
        assert_eq!(ok("https://github.com/a/b/c"), None);
        assert_eq!(ok("C:/repos/origin.git"), None);
        assert_eq!(
            ok("https://example.org/lea/card.git"),
            None,
            "unknown hosts are not guessed"
        );

        assert_eq!(
            ok("https://gitlab.com/lea/card.git").as_deref(),
            Some("gitlab.com:Gitlab:lea/card")
        );
        assert_eq!(
            ok("git@gitlab.com:team/web/card.git").as_deref(),
            Some("gitlab.com:Gitlab:team/web/card")
        );
    }

    #[test]
    fn host_rules_come_from_settings() {
        let ctx = &RepoCtx::open(std::env::temp_dir());
        assert_eq!(
            parse_url("ssh://git@code.example.org:2222/team/card.git"),
            Some(("code.example.org".into(), "team/card".into()))
        );
        assert_eq!(
            parse_url("https://code.example.org:8443/team/card"),
            Some(("code.example.org:8443".into(), "team/card".into()))
        );
        assert_eq!(kind_of(ctx, "code.example.org"), None);
        let mut rules = BTreeMap::new();
        rules.insert("Code.Example.org".to_string(), "gitlab".to_string());
        rules.insert("ghe.example.org".to_string(), "github".to_string());
        rules.insert("odd.example.org".to_string(), "gitea".to_string());
        install_rules(ctx, &rules);
        assert_eq!(kind_of(ctx, "code.example.org:8443"), Some(Kind::Gitlab));
        assert_eq!(kind_of(ctx, "ghe.example.org"), Some(Kind::Github));
        assert_eq!(kind_of(ctx, "odd.example.org"), None);
        assert_eq!(
            Host::named(ctx, "ghe.example.org").unwrap().api_base(),
            "https://ghe.example.org/api/v3"
        );
        let graphql = |h: &str| Host::named(ctx, h).unwrap().graphql_url();
        assert_eq!(graphql("ghe.example.org"), "https://ghe.example.org/api/graphql");
        assert_eq!(graphql("code.example.org"), "https://code.example.org/api/graphql");
    }

    #[test]
    fn titles_have_the_branch_and_the_telling_commit() {
        let title = |head: &str, newest_first: &[&str]| {
            title_for(head, &newest_first.iter().map(|s| s.to_string()).collect::<Vec<_>>())
        };
        assert_eq!(title("feat/heal", &["Add heal to the player"]), "Add heal to the player");
        assert_eq!(
            title("feat/heal-update-take-damage", &["Tweak footer", "Add heal to the player", "Update src (4 files)"]),
            "Heal update take damage: Add heal to the player"
        );
        assert_eq!(title("lea/search_box", &["Fix it", "Add search"]), "Lea search box: Add search");
        assert_eq!(title("fix/footer-layout", &["Tidy up", "Footer layout"]), "Footer layout");
        assert_eq!(title("feat/empty", &[]), "Empty");
    }

    #[test]
    fn tally_keeps_the_first_failure() {
        let mut t = Tally::default();
        t.add(Outcome::Passed, Some("https://x/1"));
        t.add(Outcome::Pending, None);
        let c = t.finish();
        assert_eq!(
            (c.state.as_str(), c.url.as_deref()),
            ("pending", Some("https://x/1"))
        );
        let mut t = Tally::default();
        t.add(Outcome::Passed, Some("https://x/1"));
        t.add(Outcome::Failed, Some("https://x/2"));
        let c = t.finish();
        assert_eq!(
            (c.state.as_str(), c.url.as_deref(), c.failed),
            ("failure", Some("https://x/2"), 1)
        );
        assert_eq!(Tally::default().finish().state, "none");
    }
}
