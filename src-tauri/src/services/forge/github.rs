//! The GitHub provider (github.com and GitHub Enterprise, REST v3 and one GraphQL query): pull
//! requests and their reviews, checks (check runs and commit statuses), Actions runs, releases, creating a pull
//! request, the signed-in account, and its repositories.

use std::collections::HashMap;

use serde_json::Value;

use super::http::Client;
use super::pipelines::Pipeline;
use super::releases::{EditRelease, NewRelease, Release, ReleaseFile, ReleaseText};
use super::{
    Checks, CreatedRepo, ForgeRepo, NewAccount, NewRepository, NewRequest, Outcome, Overview,
    PullRequest, RemoteRepo, Tally, gitlab, requests,
};

/// `/repos/owner/name`.
fn base(fr: &ForgeRepo) -> String {
    format!("/repos/{}/{}", fr.owner, fr.name)
}

/// The repository's default branch.
pub(crate) fn default_branch(client: &Client, fr: &ForgeRepo) -> Result<Option<String>, String> {
    let info = client.get(&base(fr))?;
    Ok(info["default_branch"].as_str().map(str::to_string))
}

/// Whether a branch protection rule or ruleset covers the branch.
pub(crate) fn protects(client: &Client, fr: &ForgeRepo, branch: &str) -> Result<Option<bool>, String> {
    let info = client.get(&format!("{}/branches/{}", base(fr), gitlab::encode(branch)))?;
    Ok(info["protected"].as_bool())
}

/// The repository's size in bytes, as GitHub reports it (`size`, in KiB, about what a full
/// clone downloads).
pub(crate) fn repo_size(client: &Client, fr: &ForgeRepo) -> Result<Option<u64>, String> {
    let info = client.get(&base(fr))?;
    Ok(info["size"].as_u64().map(|kib| kib * 1024))
}

/// The query behind [`overview`]; `{commits}` is where the commits asked for go, one alias each.
const OVERVIEW: &str = "
query($owner: String!, $name: String!) {
  repository(owner: $owner, name: $name) {
    defaultBranchRef { name }
    pullRequests(states: OPEN, first: 100, orderBy: { field: CREATED_AT, direction: DESC }) {
      nodes {
        number title url isDraft headRefName headRefOid baseRefName isCrossRepository
        author { __typename login }
        reviewRequests(first: 1) { totalCount }
        latestOpinionatedReviews(first: 50) { nodes { state } }
        commits(last: 1) { nodes { commit { ...Checks } } }
      }
    }
    {commits}
  }
}
fragment Checks on Commit {
  oid
  statusCheckRollup {
    contexts(first: 100) {
      nodes {
        __typename
        ... on CheckRun { status conclusion url }
        ... on StatusContext { state targetUrl }
      }
    }
  }
}";

/// The default branch, every open pull request with its reviews and checks, and the checks of
/// `shas`, in one GraphQL query.
pub(crate) fn overview(client: &Client, fr: &ForgeRepo, shas: &[String]) -> Result<Overview, String> {
    let commits: String = shas
        .iter()
        .filter(|sha| sha.bytes().all(|b| b.is_ascii_hexdigit()))
        .enumerate()
        .map(|(i, sha)| format!("c{i}: object(oid: \"{sha}\") {{ ...Checks }}\n"))
        .collect();
    let query = OVERVIEW.replace("{commits}", &commits);
    let data = client.graphql(&query, serde_json::json!({ "owner": fr.owner, "name": fr.name }))?;
    parse_overview(&data["repository"]).ok_or_else(|| "GitHub did not describe the repository.".into())
}

/// The `repository` part of the [`OVERVIEW`] answer.
pub fn parse_overview(repo: &Value) -> Option<Overview> {
    let nodes = repo["pullRequests"]["nodes"].as_array()?;
    let heads = nodes.iter().map(|p| &p["commits"]["nodes"][0]["commit"]);
    let asked = repo.as_object()?.values().filter(|v| v["oid"].is_string());
    Some(Overview {
        default_branch: repo["defaultBranchRef"]["name"].as_str().map(str::to_string),
        prs: nodes.iter().map(parse_node).collect(),
        checks: heads
            .chain(asked)
            .filter_map(|c| Some((c["oid"].as_str()?.to_string(), rollup(c))))
            .collect::<HashMap<_, _>>(),
    })
}

/// A pull request from the GraphQL answer.
fn parse_node(v: &Value) -> PullRequest {
    let text = |k: &str| v[k].as_str().unwrap_or("").to_string();
    let reviewed = |state: &str| {
        let list = v["latestOpinionatedReviews"]["nodes"].as_array();
        list.is_some_and(|a| a.iter().any(|r| r["state"] == state))
    };
    let listed = if v["reviewRequests"]["totalCount"].as_u64().unwrap_or(0) > 0 {
        "waiting"
    } else {
        "none"
    };
    let verdict = if reviewed("CHANGES_REQUESTED") {
        "changes"
    } else if reviewed("APPROVED") {
        "approved"
    } else {
        "none"
    };
    let author = v["author"]["login"].as_str().unwrap_or("");
    PullRequest {
        number: v["number"].as_u64().unwrap_or(0),
        title: text("title"),
        url: text("url"),
        head: text("headRefName"),
        head_sha: text("headRefOid"),
        base: text("baseRefName"),
        draft: v["isDraft"].as_bool().unwrap_or(false),
        // REST names an app `dependabot[bot]`, GraphQL `dependabot`.
        author: match v["author"]["__typename"].as_str() {
            Some("Bot") => format!("{author}[bot]"),
            _ => author.to_string(),
        },
        fork: v["isCrossRepository"].as_bool().unwrap_or(false),
        review: requests::combine(listed, verdict),
    }
}

/// The checks of a commit from the GraphQL answer; none without a rollup.
fn rollup(commit: &Value) -> Checks {
    let mut t = Tally::default();
    let nodes = commit["statusCheckRollup"]["contexts"]["nodes"].as_array();
    for c in nodes.into_iter().flatten() {
        if c["__typename"] == "CheckRun" {
            t.add(run_outcome(&c["status"], &c["conclusion"]), c["url"].as_str());
        } else {
            t.add(status_outcome(&c["state"]), c["targetUrl"].as_str());
        }
    }
    t.finish()
}

/// How a check run stands, from its status and conclusion (REST writes them in lower case,
/// GraphQL in upper case).
fn run_outcome(status: &Value, conclusion: &Value) -> Outcome {
    let is = |v: &Value, word: &str| v.as_str().is_some_and(|s| s.eq_ignore_ascii_case(word));
    if !is(status, "completed") {
        Outcome::Pending
    } else if ["success", "neutral", "skipped"].iter().any(|w| is(conclusion, w)) {
        Outcome::Passed
    } else {
        Outcome::Failed
    }
}

/// How a commit status stands (upper or lower case, as with [`run_outcome`]). `expected` is one
/// a branch rule waits for.
fn status_outcome(state: &Value) -> Outcome {
    match state.as_str().unwrap_or("").to_ascii_lowercase().as_str() {
        "success" => Outcome::Passed,
        "pending" | "expected" => Outcome::Pending,
        _ => Outcome::Failed,
    }
}

/// Every open pull request, also those from forks.
pub(crate) fn open_requests(client: &Client, fr: &ForgeRepo) -> Result<Vec<PullRequest>, String> {
    let list = client.get(&format!("{}/pulls?state=open&per_page=100", base(fr)))?;
    Ok(parse_prs(&list, &fr.owner, &fr.name))
}

/// The verdict of a pull request's reviews: `changes`, `approved` or None.
pub(crate) fn review_state(
    client: &Client,
    fr: &ForgeRepo,
    number: u64,
) -> Result<Option<String>, String> {
    let list = client.get(&format!("{}/pulls/{number}/reviews?per_page=100", base(fr)))?;
    Ok(verdict(&list))
}

/// Each reviewer's last approval or change request counts (a dismissed review clears it);
/// any change request wins over approvals.
pub fn verdict(reviews: &Value) -> Option<String> {
    let mut last: Vec<(String, String)> = Vec::new();
    for r in reviews.as_array().into_iter().flatten() {
        let who = r["user"]["login"].as_str().unwrap_or("").to_string();
        let state = r["state"].as_str().unwrap_or("");
        if !matches!(state, "APPROVED" | "CHANGES_REQUESTED" | "DISMISSED") {
            continue;
        }
        last.retain(|(w, _)| *w != who);
        last.push((who, state.to_string()));
    }
    if last.iter().any(|(_, s)| s == "CHANGES_REQUESTED") {
        Some("changes".into())
    } else if last.iter().any(|(_, s)| s == "APPROVED") {
        Some("approved".into())
    } else {
        None
    }
}

/// Ask people and teams (`organization/team`) to review a pull request.
pub(crate) fn ask_reviewers(client: &Client, fr: &ForgeRepo, number: u64, names: &[String]) -> Result<(), String> {
    let (teams, people): (Vec<&str>, Vec<&str>) = names.iter().map(String::as_str).partition(|n| n.contains('/'));
    let slugs: Vec<&str> = teams.iter().filter_map(|t| t.rsplit('/').next()).collect();
    client
        .post(
            &format!("{}/pulls/{number}/requested_reviewers", base(fr)),
            &serde_json::json!({ "reviewers": people, "team_reviewers": slugs }),
        )
        .map(|_| ())
}

/// A page of commits from `sha` back, each with the account of its author.
pub(crate) fn commit_page(client: &Client, fr: &ForgeRepo, sha: &str) -> Result<Value, String> {
    client.get(&format!("{}/commits?sha={sha}&per_page=100", base(fr)))
}

/// Recent Actions runs on a branch.
pub(crate) fn runs(
    client: &Client,
    fr: &ForgeRepo,
    branch: &str,
    count: usize,
) -> Result<Vec<Pipeline>, String> {
    let v = client.get(&format!(
        "{}/actions/runs?branch={}&per_page={count}",
        base(fr),
        gitlab::encode(branch)
    ))?;
    Ok(parse_runs(&v))
}

/// Workflow runs from the API's JSON.
pub fn parse_runs(v: &Value) -> Vec<Pipeline> {
    v["workflow_runs"]
        .as_array()
        .into_iter()
        .flatten()
        .map(|r| {
            let state = match (r["status"].as_str().unwrap_or(""), r["conclusion"].as_str()) {
                ("completed", Some("success")) => "success",
                ("completed", Some("cancelled")) => "canceled",
                ("completed", Some("skipped" | "neutral")) => "skipped",
                ("completed", Some("action_required")) => "waiting",
                ("completed", _) => "failure",
                ("in_progress", _) => "running",
                ("waiting" | "action_required", _) => "waiting",
                _ => "queued",
            };
            let started = r["run_started_at"]
                .as_str()
                .or_else(|| r["created_at"].as_str())
                .unwrap_or("");
            Pipeline {
                id: r["id"].as_u64().unwrap_or(0),
                number: r["run_number"].as_u64().unwrap_or(0),
                name: r["name"].as_str().unwrap_or("").to_string(),
                branch: r["head_branch"].as_str().unwrap_or("").to_string(),
                sha: r["head_sha"].as_str().unwrap_or("").to_string(),
                state: state.into(),
                url: r["html_url"].as_str().unwrap_or("").to_string(),
                started_at: started.to_string(),
                updated_at: r["updated_at"].as_str().unwrap_or(started).to_string(),
            }
        })
        .filter(|p| p.id != 0)
        .collect()
}

/// Run the failed jobs of a workflow run again.
pub(crate) fn rerun(client: &Client, fr: &ForgeRepo, id: u64) -> Result<(), String> {
    client
        .post(
            &format!("{}/actions/runs/{id}/rerun-failed-jobs", base(fr)),
            &serde_json::json!({}),
        )
        .map(|_| ())
}

/// Start a workflow that runs on `workflow_dispatch` on `branch`.
pub(crate) fn dispatch(client: &Client, fr: &ForgeRepo, file: &str, branch: &str) -> Result<(), String> {
    client
        .post(
            &format!("{}/actions/workflows/{}/dispatches", base(fr), super::gitlab::encode(file)),
            &serde_json::json!({ "ref": branch }),
        )
        .map(|_| ())
}

/// The newest releases, drafts included when the account may see them.
pub(crate) fn releases(client: &Client, fr: &ForgeRepo, count: usize) -> Result<Vec<Release>, String> {
    let v = client.get(&format!("{}/releases?per_page={count}", base(fr)))?;
    Ok(v.as_array()
        .into_iter()
        .flatten()
        .map(parse_release)
        .collect())
}

/// A release from the API's JSON.
pub fn parse_release(r: &Value) -> Release {
    let tag = r["tag_name"].as_str().unwrap_or("").to_string();
    Release {
        id: r["id"].as_u64().unwrap_or(0),
        name: r["name"]
            .as_str()
            .filter(|n| !n.trim().is_empty())
            .unwrap_or(&tag)
            .to_string(),
        tag,
        draft: r["draft"].as_bool().unwrap_or(false),
        prerelease: r["prerelease"].as_bool().unwrap_or(false),
        date: r["published_at"]
            .as_str()
            .or_else(|| r["created_at"].as_str())
            .unwrap_or("")
            .to_string(),
        url: r["html_url"].as_str().unwrap_or("").to_string(),
        files: parse_assets(&r["assets"]),
        runs: Vec::new(),
    }
}

/// A release's uploaded assets; ones still uploading (state `new`) are left out.
pub fn parse_assets(v: &Value) -> Vec<ReleaseFile> {
    v.as_array()
        .into_iter()
        .flatten()
        .filter(|a| a["state"].as_str().unwrap_or("uploaded") == "uploaded")
        .map(|a| ReleaseFile {
            id: a["id"].as_u64().unwrap_or(0),
            name: a["name"].as_str().unwrap_or("").to_string(),
            size: a["size"].as_u64(),
            downloads: a["download_count"].as_u64(),
            url: a["browser_download_url"].as_str().unwrap_or("").to_string(),
        })
        .filter(|f| f.id != 0)
        .collect()
}

/// Make a release of a tag; a draft unless `publish`. `commit` is where GitHub makes the tag if
/// it does not exist yet when the release is published (a draft saved before its tag is pushed).
pub(crate) fn create_release(
    client: &Client,
    fr: &ForgeRepo,
    r: &NewRelease,
    name: &str,
    commit: Option<&str>,
) -> Result<Release, String> {
    let mut body = serde_json::json!({
        "tag_name": r.tag,
        "name": name,
        "body": r.notes,
        "draft": !r.publish,
        "prerelease": r.prerelease,
    });
    if let Some(c) = commit {
        body["target_commitish"] = c.into();
    }
    let v = client.post(&format!("{}/releases", base(fr)), &body)?;
    Ok(parse_release(&v))
}

/// Publish a draft release.
pub(crate) fn publish_release(client: &Client, fr: &ForgeRepo, id: u64) -> Result<Release, String> {
    let v = client.patch(
        &format!("{}/releases/{id}", base(fr)),
        &serde_json::json!({ "draft": false }),
    )?;
    Ok(parse_release(&v))
}

/// A release's title and notes as they are now.
pub(crate) fn release_text(client: &Client, fr: &ForgeRepo, id: u64) -> Result<ReleaseText, String> {
    let v = client.get(&format!("{}/releases/{id}", base(fr)))?;
    Ok(ReleaseText::new(parse_release(&v), v["body"].as_str()))
}

/// Change a release's title, notes and pre-release mark; a draft stays one.
pub(crate) fn edit_release(client: &Client, fr: &ForgeRepo, e: &EditRelease, name: &str) -> Result<Release, String> {
    let v = client.patch(
        &format!("{}/releases/{}", base(fr), e.id),
        &serde_json::json!({ "name": name, "body": e.notes, "prerelease": e.prerelease }),
    )?;
    Ok(parse_release(&v))
}

/// Delete a release that is still a draft; a published one is refused here.
pub(crate) fn delete_draft(client: &Client, fr: &ForgeRepo, id: u64) -> Result<(), String> {
    let path = format!("{}/releases/{id}", base(fr));
    let r = client.get(&path)?;
    if !r["draft"].as_bool().unwrap_or(false) {
        return Err("This release is published; delete it on GitHub if you mean to.".into());
    }
    client.delete(&path)
}

/// One release, read again (its files and whether it is still a draft).
pub(crate) fn release(client: &Client, fr: &ForgeRepo, id: u64) -> Result<Release, String> {
    Ok(parse_release(&client.get(&format!("{}/releases/{id}", base(fr)))?))
}

/// Upload a file to a release as `name`, `len` bytes read from `body`. The upload address comes
/// from the release (`upload_url`, a template like `…/assets{?name,label}`); on github.com it is
/// `uploads.github.com`, on Enterprise the API host.
pub(crate) fn upload_asset(
    client: &Client,
    fr: &ForgeRepo,
    id: u64,
    name: &str,
    len: u64,
    body: impl std::io::Read,
) -> Result<ReleaseFile, String> {
    let r = client.get(&format!("{}/releases/{id}", base(fr)))?;
    let url = r["upload_url"]
        .as_str()
        .and_then(|u| u.split('{').next())
        .filter(|u| !u.is_empty())
        .ok_or("GitHub did not say where to upload the release's files.")?;
    let v = client.upload("POST", &format!("{url}?name={}", gitlab::encode(name)), len, body)?;
    parse_assets(&serde_json::json!([v]))
        .pop()
        .ok_or_else(|| format!("GitHub took {name} but did not describe it."))
}

/// Delete one file of a release.
pub(crate) fn delete_asset(client: &Client, fr: &ForgeRepo, asset: u64) -> Result<(), String> {
    client.delete(&format!("{}/releases/assets/{asset}", base(fr)))
}

/// The combined checks of one commit.
pub(crate) fn checks(client: &Client, fr: &ForgeRepo, sha: &str) -> Result<Checks, String> {
    let runs = client.get(&format!(
        "{}/commits/{sha}/check-runs?per_page=100",
        base(fr)
    ))?;
    let statuses = client.get(&format!("{}/commits/{sha}/status", base(fr)))?;
    Ok(summarize(&runs, &statuses))
}

/// Open a pull request.
pub(crate) fn create_request(
    client: &Client,
    fr: &ForgeRepo,
    r: &NewRequest,
) -> Result<PullRequest, String> {
    let v = client.post(
        &format!("{}/pulls", base(fr)),
        &serde_json::json!({
            "title": r.title,
            "head": r.head,
            "base": r.base,
            "body": r.body,
            "draft": r.draft,
        }),
    )?;
    Ok(parse_pr(&v))
}

/// Let a pull request merge into another branch.
pub(crate) fn set_base(client: &Client, fr: &ForgeRepo, number: u64, base_branch: &str) -> Result<(), String> {
    client.patch(&format!("{}/pulls/{number}", base(fr)), &serde_json::json!({ "base": base_branch })).map(|_| ())
}

/// Link pull requests, bottom to top, as one of GitHub's stacks: a new one, or on top of the one
/// the first of them are in.
pub(crate) fn link_stack(client: &Client, fr: &ForgeRepo, numbers: &[u64]) -> Result<(), String> {
    let stacks = format!("{}/stacks", base(fr));
    for n in numbers {
        let found = client.get(&format!("{stacks}?pull_request={n}"))?;
        let Some(stack) = found.as_array().and_then(|a| a.iter().find(|s| s["open"] != false)) else { continue };
        let open: Vec<u64> = stack["pull_requests"]
            .as_array()
            .into_iter()
            .flatten()
            .filter(|p| p["state"] == "open")
            .filter_map(|p| p["number"].as_u64())
            .collect();
        let new = match numbers.strip_prefix(&open[..]) {
            Some([]) => return Ok(()),
            Some(new) => new,
            None if open.starts_with(numbers) => return Ok(()),
            None => return Err(format!("#{n} is in another stack already.")),
        };
        let number = stack["number"].as_u64().unwrap_or(0);
        let body = serde_json::json!({ "pull_requests": new });
        return client.post(&format!("{stacks}/{number}/add"), &body).map(|_| ());
    }
    client.post(&stacks, &serde_json::json!({ "pull_requests": numbers })).map(|_| ())
}

/// A pull request from the API's JSON; `full` is this repository's `owner/name`, lower case.
fn parse_pr_in(v: &Value, full: &str) -> PullRequest {
    let mut pr = parse_pr(v);
    pr.fork = v["head"]["repo"]["full_name"]
        .as_str()
        .is_none_or(|f| f.to_lowercase() != full);
    pr
}

/// A pull request from the API's JSON.
fn parse_pr(v: &Value) -> PullRequest {
    let asked = |k: &str| v[k].as_array().is_some_and(|a| !a.is_empty());
    PullRequest {
        number: v["number"].as_u64().unwrap_or(0),
        title: v["title"].as_str().unwrap_or("").to_string(),
        url: v["html_url"].as_str().unwrap_or("").to_string(),
        head: v["head"]["ref"].as_str().unwrap_or("").to_string(),
        head_sha: v["head"]["sha"].as_str().unwrap_or("").to_string(),
        base: v["base"]["ref"].as_str().unwrap_or("").to_string(),
        draft: v["draft"].as_bool().unwrap_or(false),
        author: v["user"]["login"].as_str().unwrap_or("").to_string(),
        fork: false,
        review: if asked("requested_reviewers") || asked("requested_teams") {
            "waiting".into()
        } else {
            super::no_review()
        },
    }
}

/// Open PRs, each marked when its head branch lives in a fork (or a deleted one).
pub fn parse_prs(list: &Value, owner: &str, name: &str) -> Vec<PullRequest> {
    let full = format!("{owner}/{name}").to_lowercase();
    list.as_array()
        .map(|a| a.iter().map(|v| parse_pr_in(v, &full)).collect())
        .unwrap_or_default()
}

/// Combine check runs (GitHub Actions and apps) and commit statuses into one summary.
pub fn summarize(check_runs: &Value, statuses: &Value) -> Checks {
    let mut t = Tally::default();
    for run in check_runs["check_runs"].as_array().into_iter().flatten() {
        t.add(run_outcome(&run["status"], &run["conclusion"]), run["html_url"].as_str());
    }
    for s in statuses["statuses"].as_array().into_iter().flatten() {
        t.add(status_outcome(&s["state"]), s["target_url"].as_str());
    }
    t.finish()
}

/// The `noreply` commit email GitHub gives an account.
pub fn noreply_email(id: u64, login: &str) -> String {
    format!("{id}+{login}@users.noreply.github.com")
}

/// The signed-in account, from `/user` and (when the token may read them) `/user/emails`.
pub(crate) fn account(client: &Client) -> Result<NewAccount, String> {
    let user = client.get("/user")?;
    // The default GCM token may not read email addresses; the noreply address needs only the id.
    let emails = client.get("/user/emails").unwrap_or(Value::Null);
    Ok(account_from(&client.host.name, &user, &emails))
}

/// An account from GitHub's `/user` and `/user/emails` answers.
pub fn account_from(host: &str, user: &Value, emails: &Value) -> NewAccount {
    let login = user["login"].as_str().unwrap_or_default().to_string();
    let id = user["id"].as_u64().unwrap_or(0);
    let mut list: Vec<String> = emails
        .as_array()
        .map(|a| {
            a.iter()
                .filter(|e| e["verified"].as_bool().unwrap_or(false))
                .filter_map(|e| e["email"].as_str().map(str::to_string))
                .collect()
        })
        .unwrap_or_default();
    let noreply = list
        .iter()
        .find(|e| e.ends_with("@users.noreply.github.com"))
        .cloned()
        .unwrap_or_else(|| noreply_email(id, &login));
    list.retain(|e| *e != noreply);
    NewAccount {
        host: host.to_string(),
        name: user["name"]
            .as_str()
            .filter(|n| !n.trim().is_empty())
            .unwrap_or(&login)
            .to_string(),
        login,
        noreply,
        emails: list,
    }
}

/// One page (of 100) of the repositories of the account and of its organizations.
pub(crate) fn repositories(
    client: &Client,
    account: &str,
    page: usize,
) -> Result<Vec<RemoteRepo>, String> {
    let v = client.get(&format!(
        "/user/repos?per_page=100&sort=pushed&affiliation=owner,collaborator,organization_member&page={page}"
    ))?;
    Ok(parse_repos(&client.host.name, &v, account))
}

/// Repositories from one page of GitHub's list, attributed to `account`.
pub fn parse_repos(host: &str, list: &Value, account: &str) -> Vec<RemoteRepo> {
    list.as_array()
        .map(|a| {
            a.iter()
                .map(|r| RemoteRepo {
                    host: host.to_string(),
                    full_name: r["full_name"].as_str().unwrap_or_default().to_string(),
                    clone_url: r["clone_url"].as_str().unwrap_or_default().to_string(),
                    description: r["description"].as_str().unwrap_or_default().to_string(),
                    private: r["private"].as_bool().unwrap_or(false),
                    fork: r["fork"].as_bool().unwrap_or(false),
                    pushed_at: r["pushed_at"].as_str().unwrap_or_default().to_string(),
                    account: account.to_string(),
                    size: r["size"].as_u64().map(|kib| kib * 1024),
                })
                .filter(|r| !r.full_name.is_empty() && !r.clone_url.is_empty())
                .collect()
        })
        .unwrap_or_default()
}

/// The organizations of the signed-in account.
pub(crate) fn organizations(client: &Client) -> Result<Vec<String>, String> {
    let v = client.get("/user/orgs?per_page=100")?;
    let list = v.as_array().into_iter().flatten();
    Ok(list.filter_map(|o| o["login"].as_str().map(str::to_string)).collect())
}

/// Make an empty repository, for the account itself or in one of its organizations.
pub(crate) fn create_repository(client: &Client, r: &NewRepository) -> Result<CreatedRepo, String> {
    let path = if r.owner == r.login {
        "/user/repos".to_string()
    } else {
        format!("/orgs/{}/repos", r.owner)
    };
    let v = client.post(
        &path,
        &serde_json::json!({ "name": r.name, "description": r.description, "private": r.private }),
    )?;
    let url = v["clone_url"].as_str().ok_or("GitHub did not return the new repository's URL.")?;
    Ok(CreatedRepo {
        clone_url: url.to_string(),
        web_url: v["html_url"].as_str().unwrap_or(url).to_string(),
    })
}

/// A GitHub Enterprise user's picture URL (github.com uses its avatar host directly).
pub(crate) fn avatar_url(client: &Client, login: &str) -> Option<String> {
    client.get(&format!("/users/{login}")).ok()?["avatar_url"]
        .as_str()
        .map(str::to_string)
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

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
    fn one_query_gives_requests_reviews_and_checks() {
        let run = |conclusion: &str| {
            json!({ "__typename": "CheckRun", "status": "COMPLETED", "conclusion": conclusion, "url": "https://x/run" })
        };
        let commit = |oid: &str, contexts: Value| {
            json!({ "oid": oid, "statusCheckRollup": { "contexts": { "nodes": contexts } } })
        };
        let o = parse_overview(&json!({
            "defaultBranchRef": { "name": "trunk" },
            "pullRequests": { "nodes": [
                { "number": 7, "title": "Search", "url": "u7", "isDraft": true, "headRefName": "search",
                  "headRefOid": "aaa", "baseRefName": "trunk", "isCrossRepository": false,
                  "author": { "__typename": "User", "login": "lea" },
                  "reviewRequests": { "totalCount": 0 },
                  "latestOpinionatedReviews": { "nodes": [{ "state": "APPROVED" }, { "state": "DISMISSED" }] },
                  "commits": { "nodes": [{ "commit": commit("aaa", json!([run("SUCCESS"), run("TIMED_OUT")])) }] } },
                { "number": 9, "title": "Bump", "url": "u9", "isDraft": false, "headRefName": "bump",
                  "headRefOid": "bbb", "baseRefName": "trunk", "isCrossRepository": true,
                  "author": { "__typename": "Bot", "login": "dependabot" },
                  "reviewRequests": { "totalCount": 2 },
                  "latestOpinionatedReviews": { "nodes": [] },
                  "commits": { "nodes": [{ "commit": { "oid": "bbb", "statusCheckRollup": null } }] } },
                { "number": 10, "headRefOid": "ddd", "author": null },
            ] },
            "c0": commit("ccc", json!([{ "__typename": "StatusContext", "state": "EXPECTED", "targetUrl": null }])),
            "c1": null,
        }))
        .unwrap();
        assert_eq!(o.default_branch.as_deref(), Some("trunk"));
        let search = &o.prs[0];
        assert_eq!((search.number, search.head.as_str(), search.base.as_str()), (7, "search", "trunk"));
        assert_eq!((search.draft, search.fork, search.review.as_str()), (true, false, "approved"));
        let bump = &o.prs[1];
        assert_eq!((bump.author.as_str(), bump.fork, bump.review.as_str()), ("dependabot[bot]", true, "waiting"));
        // An account that was deleted, and a commit GitHub no longer has.
        assert_eq!((o.prs[2].author.as_str(), o.checks.len()), ("", 3));
        let state = |sha: &str| (o.checks[sha].state.as_str(), o.checks[sha].passed, o.checks[sha].failed);
        assert_eq!(state("aaa"), ("failure", 1, 1));
        assert_eq!(state("bbb"), ("none", 0, 0));
        assert_eq!(state("ccc"), ("pending", 0, 0));
        assert!(parse_overview(&Value::Null).is_none());
    }

    #[test]
    fn fork_prs_are_marked() {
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
        assert_eq!(prs.len(), 3);
        assert_eq!(prs[0].number, 4);
        assert_eq!(prs[0].head, "search");
        assert_eq!(prs[0].author, "lea");
        let forks: Vec<bool> = prs.iter().map(|p| p.fork).collect();
        assert_eq!(forks, [false, true, true]);
        assert_eq!(prs[0].review, "none");
    }

    #[test]
    fn reviews_give_a_verdict() {
        let reviews = json!([
            { "user": { "login": "a" }, "state": "CHANGES_REQUESTED" },
            { "user": { "login": "b" }, "state": "APPROVED" },
            { "user": { "login": "a" }, "state": "COMMENTED" },
        ]);
        assert_eq!(verdict(&reviews).as_deref(), Some("changes"));
        let reviews = json!([
            { "user": { "login": "a" }, "state": "CHANGES_REQUESTED" },
            { "user": { "login": "a" }, "state": "APPROVED" },
        ]);
        assert_eq!(verdict(&reviews).as_deref(), Some("approved"));
        let reviews = json!([
            { "user": { "login": "a" }, "state": "APPROVED" },
            { "user": { "login": "a" }, "state": "DISMISSED" },
        ]);
        assert_eq!(verdict(&reviews), None);
    }

    #[test]
    fn runs_get_one_state() {
        let v = json!({ "workflow_runs": [
            { "id": 1, "run_number": 7, "name": "CI", "head_branch": "main", "head_sha": "a",
              "status": "completed", "conclusion": "timed_out", "html_url": "u",
              "run_started_at": "2026-12-01T10:00:00Z", "updated_at": "2026-12-01T10:05:00Z" },
            { "id": 2, "status": "in_progress", "conclusion": null, "created_at": "2026-12-02T10:00:00Z" },
            { "id": 3, "status": "queued" },
            { "id": 4, "status": "completed", "conclusion": "cancelled" },
        ]});
        let states: Vec<String> = parse_runs(&v).into_iter().map(|p| p.state).collect();
        assert_eq!(states, ["failure", "running", "queued", "canceled"]);
        let first = &parse_runs(&v)[0];
        assert_eq!((first.number, first.name.as_str()), (7, "CI"));
        assert_eq!(parse_runs(&v)[1].started_at, "2026-12-02T10:00:00Z");
    }

    #[test]
    fn releases_fall_back_to_the_tag() {
        let r = parse_release(&json!({ "id": 9, "tag_name": "v1.2", "name": "", "draft": true,
            "prerelease": false, "published_at": null, "created_at": "2026-12-01T10:00:00Z",
            "html_url": "u" }));
        assert_eq!((r.name.as_str(), r.draft, r.date.as_str()), ("v1.2", true, "2026-12-01T10:00:00Z"));
    }

    #[test]
    fn release_files_leave_out_unfinished_uploads() {
        let r = parse_release(&json!({ "id": 9, "tag_name": "v1.2", "assets": [
            { "id": 1, "name": "app_1.2_x64-setup.exe", "size": 4_200_000, "download_count": 12,
              "state": "uploaded", "browser_download_url": "https://x/app.exe" },
            { "id": 2, "name": "app_1.2_aarch64.dmg", "size": 10, "download_count": 0,
              "state": "new", "browser_download_url": "https://x/app.dmg" },
        ] }));
        assert_eq!(r.files.len(), 1);
        let f = &r.files[0];
        assert_eq!((f.id, f.name.as_str(), f.size, f.downloads), (1, "app_1.2_x64-setup.exe", Some(4_200_000), Some(12)));
        assert_eq!(f.url, "https://x/app.exe");
        assert!(parse_release(&json!({ "id": 3, "tag_name": "v1" })).files.is_empty());
    }

    #[test]
    fn accounts_get_a_noreply_email() {
        let user = json!({ "login": "octo", "id": 42, "name": null });
        let a = account_from("github.com", &user, &Value::Null);
        assert_eq!(
            (a.name.as_str(), a.noreply.as_str()),
            ("octo", "42+octo@users.noreply.github.com")
        );
        let emails = json!([
            { "email": "octo@example.invalid", "verified": true },
            { "email": "old@example.invalid", "verified": false },
            { "email": "7+octo@users.noreply.github.com", "verified": true }
        ]);
        let a = account_from(
            "github.com",
            &json!({ "login": "octo", "id": 42, "name": "Octo Cat" }),
            &emails,
        );
        assert_eq!(a.noreply, "7+octo@users.noreply.github.com");
        assert_eq!(a.emails, ["octo@example.invalid"]);
        assert_eq!(a.name, "Octo Cat");
        assert_eq!(a.host, "github.com");
    }
}
