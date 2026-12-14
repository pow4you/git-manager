//! The GitLab provider (gitlab.com and self-hosted, REST v4): merge requests, pipeline jobs as
//! checks, creating a merge request, the signed-in account, and its projects.
//!
//! A project is addressed by its URL-encoded path (`team%2Fweb%2Fcard`), so subgroups work and
//! no id lookup is needed.

use serde_json::Value;

use super::http::Client;
use super::{Checks, ForgeRepo, NewAccount, NewRequest, Outcome, PullRequest, RemoteRepo, Tally};

/// `/projects/<encoded path>`.
fn base(fr: &ForgeRepo) -> String {
    format!("/projects/{}", encode(&format!("{}/{}", fr.owner, fr.name)))
}

/// Percent-encode a path segment (GitLab project paths, usernames, branch names).
pub fn encode(s: &str) -> String {
    s.bytes()
        .map(|b| match b {
            b'A'..=b'Z' | b'a'..=b'z' | b'0'..=b'9' | b'-' | b'_' | b'.' | b'~' => {
                (b as char).to_string()
            }
            _ => format!("%{b:02X}"),
        })
        .collect()
}

/// The project's default branch.
pub(crate) fn default_branch(client: &Client, fr: &ForgeRepo) -> Result<Option<String>, String> {
    let info = client.get(&base(fr))?;
    Ok(info["default_branch"].as_str().map(str::to_string))
}

/// The project's repository size in bytes (`statistics.repository_size`; GitLab shows it to
/// members with the Reporter role and up, so it can be missing).
pub(crate) fn repo_size(client: &Client, fr: &ForgeRepo) -> Result<Option<u64>, String> {
    let info = client.get(&format!("{}?statistics=true", base(fr)))?;
    Ok(info["statistics"]["repository_size"].as_u64())
}

/// Open merge requests whose source branch lives in this project.
pub(crate) fn open_requests(client: &Client, fr: &ForgeRepo) -> Result<Vec<PullRequest>, String> {
    let list = client.get(&format!(
        "{}/merge_requests?state=opened&per_page=100",
        base(fr)
    ))?;
    Ok(parse_mrs(&list))
}

/// The pipeline jobs and external statuses of one commit, as checks.
pub(crate) fn checks(client: &Client, fr: &ForgeRepo, sha: &str) -> Result<Checks, String> {
    let list = client.get(&format!(
        "{}/repository/commits/{sha}/statuses?per_page=100",
        base(fr)
    ))?;
    Ok(summarize(&list))
}

/// Open a merge request; a draft gets GitLab's `Draft:` title prefix.
pub(crate) fn create_request(
    client: &Client,
    fr: &ForgeRepo,
    r: &NewRequest,
) -> Result<PullRequest, String> {
    let title = if r.draft {
        format!("Draft: {}", r.title)
    } else {
        r.title.to_string()
    };
    let v = client.post(
        &format!("{}/merge_requests", base(fr)),
        &serde_json::json!({
            "source_branch": r.head,
            "target_branch": r.base,
            "title": title,
            "description": r.body,
        }),
    )?;
    Ok(parse_mr(&v))
}

/// A merge request from the API's JSON.
fn parse_mr(v: &Value) -> PullRequest {
    PullRequest {
        number: v["iid"].as_u64().unwrap_or(0),
        title: v["title"].as_str().unwrap_or("").to_string(),
        url: v["web_url"].as_str().unwrap_or("").to_string(),
        head: v["source_branch"].as_str().unwrap_or("").to_string(),
        head_sha: v["sha"].as_str().unwrap_or("").to_string(),
        base: v["target_branch"].as_str().unwrap_or("").to_string(),
        draft: v["draft"]
            .as_bool()
            .or_else(|| v["work_in_progress"].as_bool())
            .unwrap_or(false),
        author: v["author"]["username"].as_str().unwrap_or("").to_string(),
    }
}

/// Open merge requests from this project's own branches (not from forks).
pub fn parse_mrs(list: &Value) -> Vec<PullRequest> {
    list.as_array()
        .map(|a| {
            a.iter()
                .filter(|v| {
                    let (src, dst) = (&v["source_project_id"], &v["target_project_id"]);
                    src.is_u64() && src == dst
                })
                .map(parse_mr)
                .collect()
        })
        .unwrap_or_default()
}

/// Commit statuses (pipeline jobs and external ones) as one summary. Allowed failures, skipped
/// and manual jobs count as passed, as GitLab does not block on them.
pub fn summarize(statuses: &Value) -> Checks {
    let mut t = Tally::default();
    for s in statuses.as_array().into_iter().flatten() {
        let allowed = s["allow_failure"].as_bool().unwrap_or(false);
        let outcome = match s["status"].as_str().unwrap_or("") {
            "success" | "skipped" | "manual" => Outcome::Passed,
            "failed" | "canceled" if allowed => Outcome::Passed,
            "failed" | "canceled" => Outcome::Failed,
            _ => Outcome::Pending,
        };
        t.add(outcome, s["target_url"].as_str());
    }
    t.finish()
}

/// The private commit address GitLab gives an account (`<id>-<username>@users.noreply.<host>`).
pub fn noreply_email(host: &str, id: u64, username: &str) -> String {
    let bare = host.split(':').next().unwrap_or(host);
    format!("{id}-{username}@users.noreply.{bare}")
}

/// The signed-in account, from `/user` and (when the token may read them) `/user/emails`.
pub(crate) fn account(client: &Client) -> Result<NewAccount, String> {
    let user = client.get("/user")?;
    let emails = client.get("/user/emails").unwrap_or(Value::Null);
    Ok(account_from(&client.host.name, &user, &emails))
}

/// An account from GitLab's `/user` and `/user/emails` answers.
pub fn account_from(host: &str, user: &Value, emails: &Value) -> NewAccount {
    let login = user["username"].as_str().unwrap_or_default().to_string();
    let id = user["id"].as_u64().unwrap_or(0);
    let noreply = noreply_email(host, id, &login);
    let mut list: Vec<String> = Vec::new();
    let mut add = |e: Option<&str>| {
        if let Some(e) = e.map(str::trim).filter(|e| e.contains('@'))
            && e != noreply
            && !list.iter().any(|x| x.eq_ignore_ascii_case(e))
        {
            list.push(e.to_string());
        }
    };
    add(user["commit_email"].as_str());
    add(user["email"].as_str());
    add(user["public_email"].as_str());
    for e in emails.as_array().into_iter().flatten() {
        if !e["confirmed_at"].is_null() {
            add(e["email"].as_str());
        }
    }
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

/// One page (of 100) of the projects the account is a member of, most recently active first.
pub(crate) fn repositories(
    client: &Client,
    account: &str,
    page: usize,
) -> Result<Vec<RemoteRepo>, String> {
    let v = client.get(&format!(
        "/projects?membership=true&statistics=true&order_by=last_activity_at&sort=desc&per_page=100&page={page}"
    ))?;
    Ok(parse_repos(&client.host.name, &v, account))
}

/// Projects from one page of GitLab's list, attributed to `account`.
pub fn parse_repos(host: &str, list: &Value, account: &str) -> Vec<RemoteRepo> {
    list.as_array()
        .map(|a| {
            a.iter()
                .map(|r| RemoteRepo {
                    host: host.to_string(),
                    full_name: r["path_with_namespace"]
                        .as_str()
                        .unwrap_or_default()
                        .to_string(),
                    clone_url: r["http_url_to_repo"]
                        .as_str()
                        .unwrap_or_default()
                        .to_string(),
                    description: r["description"].as_str().unwrap_or_default().to_string(),
                    private: r["visibility"].as_str().is_some_and(|v| v != "public"),
                    fork: r["forked_from_project"].is_object(),
                    pushed_at: r["last_activity_at"]
                        .as_str()
                        .unwrap_or_default()
                        .to_string(),
                    account: account.to_string(),
                    size: r["statistics"]["repository_size"].as_u64(),
                })
                .filter(|r| !r.full_name.is_empty() && !r.clone_url.is_empty())
                .collect()
        })
        .unwrap_or_default()
}

/// A user's picture URL, from `/users?username=`; relative URLs get the host.
pub(crate) fn avatar_url(client: &Client, login: &str) -> Option<String> {
    let v = client
        .get(&format!("/users?username={}", encode(login)))
        .ok()?;
    let url = v.get(0)?["avatar_url"].as_str()?;
    Some(if url.starts_with('/') {
        format!("https://{}{url}", client.host.name)
    } else {
        url.to_string()
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    #[test]
    fn paths_are_encoded() {
        assert_eq!(encode("team/web/card"), "team%2Fweb%2Fcard");
        assert_eq!(encode("lea.p_x-1"), "lea.p_x-1");
    }

    #[test]
    fn merge_requests_from_forks_are_left_out() {
        let list = json!([
            { "iid": 7, "title": "Search", "web_url": "https://gitlab.com/team/card/-/merge_requests/7",
              "source_branch": "search", "target_branch": "main", "sha": "abc", "draft": true,
              "author": { "username": "lea" }, "source_project_id": 1, "target_project_id": 1 },
            { "iid": 8, "title": "From a fork", "web_url": "u", "source_branch": "main",
              "target_branch": "main", "sha": "def", "author": { "username": "other" },
              "source_project_id": 9, "target_project_id": 1 },
            { "iid": 9, "title": "Old", "web_url": "u", "source_branch": "old", "target_branch": "main",
              "sha": "1", "work_in_progress": true, "source_project_id": 1, "target_project_id": 1 }
        ]);
        let mrs = parse_mrs(&list);
        assert_eq!(mrs.len(), 2);
        assert_eq!(
            (
                mrs[0].number,
                mrs[0].head.as_str(),
                mrs[0].base.as_str(),
                mrs[0].draft,
                mrs[0].author.as_str()
            ),
            (7, "search", "main", true, "lea")
        );
        assert!(
            mrs[1].draft,
            "work_in_progress counts as a draft on older GitLab"
        );
    }

    #[test]
    fn jobs_are_summarized() {
        let list = json!([
            { "status": "success", "target_url": "https://gl/j/1" },
            { "status": "failed", "allow_failure": true, "target_url": "https://gl/j/2" },
            { "status": "running", "target_url": "https://gl/j/3" },
        ]);
        let c = summarize(&list);
        assert_eq!(
            (c.state.as_str(), c.passed, c.pending, c.failed),
            ("pending", 2, 1, 0)
        );
        let list = json!([
            { "status": "success", "target_url": "https://gl/j/1" },
            { "status": "canceled", "target_url": "https://gl/j/4" },
        ]);
        let c = summarize(&list);
        assert_eq!(
            (c.state.as_str(), c.url.as_deref()),
            ("failure", Some("https://gl/j/4"))
        );
        assert_eq!(summarize(&json!([])).state, "none");
    }

    #[test]
    fn accounts_get_a_private_commit_email() {
        let user = json!({ "username": "lea", "id": 12, "name": "Lea P",
            "email": "lea@example.invalid", "commit_email": "lea@example.invalid" });
        let emails = json!([
            { "email": "work@example.invalid", "confirmed_at": "2026-01-01T00:00:00Z" },
            { "email": "new@example.invalid", "confirmed_at": null }
        ]);
        let a = account_from("gitlab.com", &user, &emails);
        assert_eq!(a.noreply, "12-lea@users.noreply.gitlab.com");
        assert_eq!(a.emails, ["lea@example.invalid", "work@example.invalid"]);
        assert_eq!((a.login.as_str(), a.name.as_str()), ("lea", "Lea P"));
        assert_eq!(
            noreply_email("code.example.org:8443", 3, "x"),
            "3-x@users.noreply.code.example.org"
        );
    }

    #[test]
    fn projects_become_clone_choices() {
        let list = json!([
            { "path_with_namespace": "team/web/card", "http_url_to_repo": "https://gitlab.com/team/web/card.git",
              "description": null, "visibility": "internal", "last_activity_at": "2026-12-01T10:00:00Z",
              "forked_from_project": { "id": 3 } },
            { "path_with_namespace": "lea/notes", "http_url_to_repo": "https://gitlab.com/lea/notes.git",
              "visibility": "public" }
        ]);
        let r = parse_repos("gitlab.com", &list, "lea");
        assert_eq!(r.len(), 2);
        assert!(r[0].private && r[0].fork && r[0].description.is_empty());
        assert!(!r[1].private && !r[1].fork);
        assert_eq!(r[1].account, "lea");
    }
}
