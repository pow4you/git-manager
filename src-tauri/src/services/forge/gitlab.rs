//! The GitLab provider (gitlab.com and self-hosted, REST v4): merge requests and their
//! approvals, pipeline jobs as checks, pipelines, releases, creating a merge request, the
//! signed-in account, and its projects.
//!
//! A project is addressed by its URL-encoded path (`team%2Fweb%2Fcard`), so subgroups work and
//! no id lookup is needed.

use serde_json::Value;

use super::http::Client;
use super::pipelines::Pipeline;
use super::releases::{EditRelease, NewRelease, Release, ReleaseFile, ReleaseText};
use super::{
    Checks, CreatedRepo, ForgeRepo, NewAccount, NewRepository, NewRequest, Outcome, PullRequest,
    RemoteRepo, Tally,
};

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

/// Whether the branch is protected.
pub(crate) fn protects(client: &Client, fr: &ForgeRepo, branch: &str) -> Result<Option<bool>, String> {
    let info = client.get(&format!("{}/repository/branches/{}", base(fr), encode(branch)))?;
    Ok(info["protected"].as_bool())
}

/// The project's repository size in bytes (`statistics.repository_size`; GitLab shows it to
/// members with the Reporter role and up, so it can be missing).
pub(crate) fn repo_size(client: &Client, fr: &ForgeRepo) -> Result<Option<u64>, String> {
    let info = client.get(&format!("{}?statistics=true", base(fr)))?;
    Ok(info["statistics"]["repository_size"].as_u64())
}

/// Every open merge request, also those from forks.
pub(crate) fn open_requests(client: &Client, fr: &ForgeRepo) -> Result<Vec<PullRequest>, String> {
    let list = client.get(&format!(
        "{}/merge_requests?state=opened&per_page=100",
        base(fr)
    ))?;
    Ok(parse_mrs(&list))
}

/// Whether a merge request is approved: `approved` once anyone approved, else None.
pub(crate) fn review_state(
    client: &Client,
    fr: &ForgeRepo,
    iid: u64,
) -> Result<Option<String>, String> {
    let v = client.get(&format!("{}/merge_requests/{iid}/approvals", base(fr)))?;
    let approved = v["approved_by"].as_array().is_some_and(|a| !a.is_empty());
    Ok(approved.then(|| "approved".into()))
}

/// Ask people to review a merge request. Says who GitLab did not take: without a paid plan it
/// keeps one reviewer.
pub(crate) fn ask_reviewers(client: &Client, fr: &ForgeRepo, iid: u64, names: &[String]) -> Result<(), String> {
    let mut ids = Vec::new();
    for name in names {
        let found = client.get(&format!("/users?username={}", encode(name)))?;
        let id = found[0]["id"].as_u64().ok_or(format!("GitLab has no user {name}."))?;
        ids.push(id);
    }
    let v = client.put(
        &format!("{}/merge_requests/{iid}", base(fr)),
        &serde_json::json!({ "reviewer_ids": ids }),
    )?;
    let taken = |name: &str| {
        let list = v["reviewers"].as_array().into_iter().flatten();
        list.filter_map(|r| r["username"].as_str()).any(|u| u.eq_ignore_ascii_case(name))
    };
    let left: Vec<&str> = names.iter().map(String::as_str).filter(|n| !taken(n)).collect();
    if left.is_empty() {
        Ok(())
    } else {
        Err(format!("GitLab did not take {} as reviewer.", left.join(", ")))
    }
}

/// Commits asked about in one query: gitlab.com refuses one with more than about 12.
const AUTHORS_PER_QUERY: usize = 10;

/// Who wrote the commits of `rows` (`[hash, email]`): each address with the username GitLab links
/// it to, None when it knows none. Commits the project does not have are left out.
pub(crate) fn authors(
    client: &Client,
    fr: &ForgeRepo,
    rows: &[&[String; 2]],
) -> Result<Vec<(String, Option<String>)>, String> {
    let mut out = Vec::new();
    for some in rows.chunks(AUTHORS_PER_QUERY) {
        // The newest commit in the tree of a commit is that commit.
        let asked: String = some
            .iter()
            .enumerate()
            .filter(|(_, r)| r[0].bytes().all(|b| b.is_ascii_hexdigit()))
            .map(|(i, r)| format!("c{i}: tree(ref: \"{}\") {{ lastCommit {{ author {{ username }} }} }}\n", r[0]))
            .collect();
        let query = format!("query($path: ID!) {{ project(fullPath: $path) {{ repository {{ {asked} }} }} }}");
        let path = format!("{}/{}", fr.owner, fr.name);
        let data = client.graphql(&query, serde_json::json!({ "path": path }))?;
        out.extend(parse_authors(&data["project"]["repository"], some));
    }
    Ok(out)
}

/// The `repository` part of the [`authors`] answer for `rows`, one alias (`c0`, `c1`) each.
pub fn parse_authors(repo: &Value, rows: &[&[String; 2]]) -> Vec<(String, Option<String>)> {
    rows.iter()
        .enumerate()
        .filter_map(|(i, r)| {
            let commit = &repo[format!("c{i}")]["lastCommit"];
            let login = commit["author"]["username"].as_str().map(str::to_lowercase);
            commit.is_object().then(|| (r[1].to_lowercase(), login))
        })
        .collect()
}

/// Recent pipelines on a branch.
pub(crate) fn pipelines(
    client: &Client,
    fr: &ForgeRepo,
    branch: &str,
    count: usize,
) -> Result<Vec<Pipeline>, String> {
    let v = client.get(&format!(
        "{}/pipelines?ref={}&per_page={count}",
        base(fr),
        encode(branch)
    ))?;
    Ok(parse_pipelines(&v))
}

/// Pipelines from the API's JSON. The list has no start time, so the creation time stands in.
pub fn parse_pipelines(v: &Value) -> Vec<Pipeline> {
    v.as_array()
        .into_iter()
        .flatten()
        .map(|p| {
            let state = match p["status"].as_str().unwrap_or("") {
                "success" => "success",
                "failed" => "failure",
                "canceled" | "canceling" => "canceled",
                "skipped" => "skipped",
                "running" => "running",
                "manual" | "scheduled" => "waiting",
                _ => "queued",
            };
            let started = p["started_at"]
                .as_str()
                .or_else(|| p["created_at"].as_str())
                .unwrap_or("");
            let name = p["name"]
                .as_str()
                .filter(|n| !n.is_empty())
                .or_else(|| p["source"].as_str())
                .unwrap_or("pipeline");
            Pipeline {
                id: p["id"].as_u64().unwrap_or(0),
                number: p["iid"].as_u64().unwrap_or(0),
                name: name.to_string(),
                branch: p["ref"].as_str().unwrap_or("").to_string(),
                sha: p["sha"].as_str().unwrap_or("").to_string(),
                state: state.into(),
                url: p["web_url"].as_str().unwrap_or("").to_string(),
                started_at: started.to_string(),
                updated_at: p["updated_at"].as_str().unwrap_or(started).to_string(),
            }
        })
        .filter(|p| p.id != 0)
        .collect()
}

/// Retry the failed jobs of a pipeline.
pub(crate) fn retry(client: &Client, fr: &ForgeRepo, id: u64) -> Result<(), String> {
    client
        .post(
            &format!("{}/pipelines/{id}/retry", base(fr)),
            &serde_json::json!({}),
        )
        .map(|_| ())
}

/// Start the project's pipeline on `branch`.
pub(crate) fn run_pipeline(client: &Client, fr: &ForgeRepo, branch: &str) -> Result<(), String> {
    client
        .post(&format!("{}/pipeline", base(fr)), &serde_json::json!({ "ref": branch }))
        .map(|_| ())
}

/// The newest releases.
pub(crate) fn releases(client: &Client, fr: &ForgeRepo, count: usize) -> Result<Vec<Release>, String> {
    let v = client.get(&format!("{}/releases?per_page={count}", base(fr)))?;
    Ok(v.as_array()
        .into_iter()
        .flatten()
        .map(parse_release)
        .collect())
}

/// A release from the API's JSON. GitLab has no drafts; an upcoming release (dated in the
/// future) shows as a pre-release.
pub fn parse_release(r: &Value) -> Release {
    let tag = r["tag_name"].as_str().unwrap_or("").to_string();
    Release {
        id: 0,
        name: r["name"]
            .as_str()
            .filter(|n| !n.trim().is_empty())
            .unwrap_or(&tag)
            .to_string(),
        tag,
        draft: false,
        prerelease: r["upcoming_release"].as_bool().unwrap_or(false),
        date: r["released_at"]
            .as_str()
            .or_else(|| r["created_at"].as_str())
            .unwrap_or("")
            .to_string(),
        url: r["_links"]["self"].as_str().unwrap_or("").to_string(),
        files: parse_links(&r["assets"]["links"]),
        runs: Vec::new(),
    }
}

/// A release's asset links. The source archives (`assets.sources`) are GitLab's own and not
/// listed. A link to a package file is downloaded through its `direct_asset_url` when it has one.
pub fn parse_links(v: &Value) -> Vec<ReleaseFile> {
    v.as_array()
        .into_iter()
        .flatten()
        .map(|l| ReleaseFile {
            id: l["id"].as_u64().unwrap_or(0),
            name: l["name"].as_str().unwrap_or("").to_string(),
            size: None,
            downloads: None,
            url: l["direct_asset_url"]
                .as_str()
                .or_else(|| l["url"].as_str())
                .unwrap_or("")
                .to_string(),
        })
        .filter(|f| f.id != 0)
        .collect()
}

/// A file in the package registry that a release links to.
pub(crate) struct AssetLink {
    /// The name shown on the release.
    pub name: String,
    /// The package file's download address.
    pub url: String,
    /// The release's own address for it (`/-/releases/<tag>/downloads<path>`).
    pub path: String,
}

/// A package name, version or file name GitLab accepts: letters, digits and `._-+~`; anything
/// else becomes `-`.
pub fn package_part(s: &str) -> String {
    let out: String = s
        .chars()
        .map(|c| if c.is_ascii_alphanumeric() || "._-+~".contains(c) { c } else { '-' })
        .collect();
    if out.is_empty() { "release".into() } else { out }
}

/// Upload a file to the project's generic package registry as `package`/`version`/`file`,
/// `len` bytes read from `body`; answers its download address.
pub(crate) fn upload_package(
    client: &Client,
    fr: &ForgeRepo,
    package: &str,
    version: &str,
    file: &str,
    len: u64,
    body: impl std::io::Read,
) -> Result<String, String> {
    let url = format!(
        "{}{}/packages/generic/{}/{}/{}",
        client.host.api_base(),
        base(fr),
        encode(package),
        encode(version),
        encode(file)
    );
    client.upload("PUT", &url, len, body)?;
    Ok(url)
}

/// Make (and so publish) a release of a tag the project already has, linking `links`.
pub(crate) fn create_release(
    client: &Client,
    fr: &ForgeRepo,
    r: &NewRelease,
    name: &str,
    links: &[AssetLink],
) -> Result<Release, String> {
    let mut body = serde_json::json!({
        "tag_name": r.tag,
        "name": name,
        "description": r.notes,
    });
    if !links.is_empty() {
        let list: Vec<Value> = links
            .iter()
            .map(|l| serde_json::json!({ "name": l.name, "url": l.url, "direct_asset_path": l.path, "link_type": "package" }))
            .collect();
        body["assets"] = serde_json::json!({ "links": list });
    }
    let v = client.post(&format!("{}/releases", base(fr)), &body)?;
    Ok(parse_release(&v))
}

/// `/projects/<path>/releases/<tag>`.
fn release_path(fr: &ForgeRepo, tag: &str) -> String {
    format!("{}/releases/{}", base(fr), encode(tag))
}

/// A release's title and notes as they are now.
pub(crate) fn release_text(client: &Client, fr: &ForgeRepo, tag: &str) -> Result<ReleaseText, String> {
    let v = client.get(&release_path(fr, tag))?;
    Ok(ReleaseText::new(parse_release(&v), v["description"].as_str()))
}

/// Change a release's title and notes.
pub(crate) fn edit_release(client: &Client, fr: &ForgeRepo, e: &EditRelease, name: &str) -> Result<Release, String> {
    let body = serde_json::json!({ "name": name, "description": e.notes });
    Ok(parse_release(&client.put(&release_path(fr, &e.tag), &body)?))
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

/// Let a merge request merge into another branch.
pub(crate) fn set_base(client: &Client, fr: &ForgeRepo, number: u64, base_branch: &str) -> Result<(), String> {
    let body = serde_json::json!({ "target_branch": base_branch });
    client.put(&format!("{}/merge_requests/{number}", base(fr)), &body).map(|_| ())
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
        fork: {
            let (src, dst) = (&v["source_project_id"], &v["target_project_id"]);
            !(src.is_u64() && src == dst)
        },
        review: match v["detailed_merge_status"].as_str() {
            Some("requested_changes") => "changes".into(),
            Some("not_approved") => "waiting".into(),
            _ if v["reviewers"].as_array().is_some_and(|a| !a.is_empty()) => "waiting".into(),
            _ => super::no_review(),
        },
    }
}

/// Open merge requests, each marked when its source branch lives in a fork.
pub fn parse_mrs(list: &Value) -> Vec<PullRequest> {
    list.as_array()
        .map(|a| a.iter().map(parse_mr).collect())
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

/// The full paths of the groups the account may make projects in (Developer role and up; a group
/// can ask for more, which GitLab then says).
pub(crate) fn groups(client: &Client) -> Result<Vec<String>, String> {
    let v = client.get("/groups?min_access_level=30&order_by=path&per_page=100")?;
    let list = v.as_array().into_iter().flatten();
    Ok(list.filter_map(|g| g["full_path"].as_str().map(str::to_string)).collect())
}

/// Make an empty project, for the account itself or in one of its groups.
pub(crate) fn create_repository(client: &Client, r: &NewRepository) -> Result<CreatedRepo, String> {
    let mut body = serde_json::json!({
        "name": r.name,
        "path": r.name,
        "description": r.description,
        "visibility": if r.private { "private" } else { "public" },
    });
    if r.owner != r.login {
        let group = client.get(&format!("/namespaces/{}", encode(r.owner)))?;
        let id = group["id"].as_u64().ok_or(format!("GitLab did not say which group {} is.", r.owner))?;
        body["namespace_id"] = id.into();
    }
    let v = client.post("/projects", &body)?;
    let url = v["http_url_to_repo"].as_str().ok_or("GitLab did not return the new project's URL.")?;
    Ok(CreatedRepo {
        clone_url: url.to_string(),
        web_url: v["web_url"].as_str().unwrap_or(url).to_string(),
    })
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
    fn release_files_are_the_links_not_the_sources() {
        let r = parse_release(&json!({ "tag_name": "v1.2", "name": "v1.2", "assets": {
            "count": 3,
            "sources": [{ "format": "zip", "url": "https://x/source.zip" }],
            "links": [
                { "id": 5, "name": "app.tar.gz", "url": "https://x/pkg/app.tar.gz",
                  "direct_asset_url": "https://x/-/releases/v1.2/downloads/app.tar.gz", "link_type": "package" },
                { "id": 6, "name": "docs", "url": "https://docs.example" },
            ],
        } }));
        let names: Vec<&str> = r.files.iter().map(|f| f.name.as_str()).collect();
        assert_eq!(names, ["app.tar.gz", "docs"]);
        assert_eq!(r.files[0].url, "https://x/-/releases/v1.2/downloads/app.tar.gz");
        assert_eq!((r.files[1].url.as_str(), r.files[1].size), ("https://docs.example", None));
    }

    #[test]
    fn authors_come_with_their_commits() {
        let rows = [["aa", "Kim@x.org"], ["bb", "bo@x.org"], ["cc", "gone@x.org"]].map(|r| r.map(String::from));
        let repo = json!({
            "c0": { "lastCommit": { "author": { "username": "Kim" } } },
            "c1": { "lastCommit": { "author": null } },
            "c2": { "lastCommit": null },
        });
        assert_eq!(
            parse_authors(&repo, &rows.iter().collect::<Vec<_>>()),
            [("kim@x.org".to_string(), Some("kim".to_string())), ("bo@x.org".to_string(), None)]
        );
    }

    #[test]
    fn paths_are_encoded() {
        assert_eq!(encode("team/web/card"), "team%2Fweb%2Fcard");
        assert_eq!(encode("lea.p_x-1"), "lea.p_x-1");
    }

    #[test]
    fn merge_requests_from_forks_are_marked() {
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
        assert_eq!(mrs.len(), 3);
        assert!(!mrs[0].fork && mrs[1].fork && !mrs[2].fork);
        let mrs: Vec<_> = mrs.into_iter().filter(|m| !m.fork).collect();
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
    fn pipelines_get_one_state() {
        let v = json!([
            { "id": 5, "iid": 2, "status": "failed", "ref": "main", "sha": "a", "web_url": "u",
              "source": "push", "created_at": "2026-12-01T10:00:00Z", "updated_at": "2026-12-01T10:04:00Z" },
            { "id": 6, "iid": 3, "status": "waiting_for_resource", "name": "Nightly" },
        ]);
        let list = parse_pipelines(&v);
        assert_eq!(
            (list[0].state.as_str(), list[0].name.as_str(), list[0].started_at.as_str()),
            ("failure", "push", "2026-12-01T10:00:00Z")
        );
        assert_eq!((list[1].state.as_str(), list[1].name.as_str()), ("queued", "Nightly"));
    }

    #[test]
    fn merge_request_reviews() {
        let mr = |extra: Value| {
            let mut v = json!({ "iid": 1, "source_project_id": 1, "target_project_id": 1 });
            v.as_object_mut().unwrap().extend(extra.as_object().unwrap().clone());
            parse_mrs(&json!([v])).remove(0).review
        };
        assert_eq!(mr(json!({ "detailed_merge_status": "requested_changes" })), "changes");
        assert_eq!(mr(json!({ "detailed_merge_status": "not_approved" })), "waiting");
        assert_eq!(mr(json!({ "reviewers": [{ "username": "a" }] })), "waiting");
        assert_eq!(mr(json!({ "detailed_merge_status": "mergeable" })), "none");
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
