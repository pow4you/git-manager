//! The GitHub provider (github.com and GitHub Enterprise, REST v3): pull requests, checks
//! (check runs and commit statuses), creating a pull request, the signed-in account, and its
//! repositories.

use serde_json::Value;

use super::http::Client;
use super::{Checks, ForgeRepo, NewAccount, NewRequest, Outcome, PullRequest, RemoteRepo, Tally};

/// `/repos/owner/name`.
fn base(fr: &ForgeRepo) -> String {
    format!("/repos/{}/{}", fr.owner, fr.name)
}

/// The repository's default branch.
pub(crate) fn default_branch(client: &Client, fr: &ForgeRepo) -> Result<Option<String>, String> {
    let info = client.get(&base(fr))?;
    Ok(info["default_branch"].as_str().map(str::to_string))
}

/// The repository's size in bytes, as GitHub reports it (`size`, in KiB, about what a full
/// clone downloads).
pub(crate) fn repo_size(client: &Client, fr: &ForgeRepo) -> Result<Option<u64>, String> {
    let info = client.get(&base(fr))?;
    Ok(info["size"].as_u64().map(|kib| kib * 1024))
}

/// Open pull requests whose head branch lives in this repository.
pub(crate) fn open_requests(client: &Client, fr: &ForgeRepo) -> Result<Vec<PullRequest>, String> {
    let list = client.get(&format!("{}/pulls?state=open&per_page=100", base(fr)))?;
    Ok(parse_prs(&list, &fr.owner, &fr.name))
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
    let mut t = Tally::default();
    for run in check_runs["check_runs"].as_array().into_iter().flatten() {
        let url = run["html_url"].as_str();
        let outcome = if run["status"].as_str() != Some("completed") {
            Outcome::Pending
        } else {
            match run["conclusion"].as_str().unwrap_or("") {
                "success" | "neutral" | "skipped" => Outcome::Passed,
                _ => Outcome::Failed,
            }
        };
        t.add(outcome, url);
    }
    for s in statuses["statuses"].as_array().into_iter().flatten() {
        let outcome = match s["state"].as_str().unwrap_or("") {
            "success" => Outcome::Passed,
            "pending" => Outcome::Pending,
            _ => Outcome::Failed,
        };
        t.add(outcome, s["target_url"].as_str());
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
