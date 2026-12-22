//! Logins for commit authors, for the pictures in the graph's author column.
//!
//! No request per commit: a private commit address names the login itself
//! (`<id>+<login>@users.noreply.github.com`, `<id>-<username>@users.noreply.gitlab.com`). Other
//! addresses are looked up on the repository's forge from the rows in view: on GitHub with one
//! `GET /repos/{owner}/{repo}/commits` page, which gives each commit's `author.login`; on GitLab,
//! whose REST API does not say who wrote a commit, with a GraphQL query. What was found (and what
//! the forge does not know) is kept per repository in `cache.db`, so only new addresses cost a
//! request.

use std::collections::BTreeMap;

use serde::Serialize;
use serde_json::Value;

use crate::core::repo_ctx::RepoCtx;
use crate::core::store::repo_key;
use crate::services::forge::{self, ForgeRepo, Kind, github, gitlab, http::Client};

/// An author's account: where its picture is.
#[derive(Serialize, Debug, Clone, PartialEq)]
pub struct Author {
    /// The host the account is on.
    pub host: String,
    /// Its login (GitLab: username).
    pub login: String,
}

/// The account a private commit address stands for: on github.com, gitlab.com or the host of
/// `repo`. A repository can have commits made on another forge.
pub fn noreply_author(email: &str, repo: Option<&ForgeRepo>) -> Option<Author> {
    let email = email.to_ascii_lowercase();
    let (local, domain) = email.rsplit_once('@')?;
    let domain = domain.strip_prefix("users.noreply.")?;
    let here = repo.filter(|r| r.host.split(':').next() == Some(domain));
    let (kind, host) = match (here, domain) {
        (Some(r), _) => (r.kind, r.host.as_str()),
        (None, "github.com") => (Kind::Github, domain),
        (None, "gitlab.com") => (Kind::Gitlab, domain),
        _ => return None,
    };
    let mark = match kind {
        Kind::Github => '+',
        Kind::Gitlab => '-',
    };
    // The account's number comes first, except in old addresses.
    let login = match local.split_once(mark) {
        Some((id, login)) if id.bytes().all(|b| b.is_ascii_digit()) => login,
        _ => local,
    };
    (!login.is_empty()).then(|| Author {
        host: host.to_string(),
        login: login.to_string(),
    })
}

/// What `author_login` keeps a repository's logins under. Those of another host than github.com
/// name it, so a repository that moved to another forge starts anew.
fn kept_as(ctx: &RepoCtx, host: &str) -> String {
    let repo = repo_key(ctx.path());
    if host == "github.com" { repo } else { format!("{repo} on {host}") }
}

/// What was found for the repository on `host` before: email -> login, "" for an address the
/// forge does not know. Empty when it cannot be read.
fn load(ctx: &RepoCtx, host: &str) -> BTreeMap<String, String> {
    let known = ctx.cache().read(|c| {
        let mut q = c.prepare("SELECT email, login FROM author_login WHERE repo = ?1")?;
        let rows = q.query_map([kept_as(ctx, host)], |r| Ok((r.get(0)?, r.get(1)?)))?;
        Ok(rows.collect::<rusqlite::Result<_>>()?)
    });
    known.unwrap_or_else(|e| {
        log::debug!("could not read the known author logins: {e}");
        BTreeMap::new()
    })
}

/// Keep what was found for new addresses.
fn save(ctx: &RepoCtx, host: &str, found: &BTreeMap<String, String>) {
    let result = ctx.cache().change(|tx| {
        let mut q = tx.prepare(
            "INSERT OR REPLACE INTO author_login (repo, email, login) VALUES (?1, ?2, ?3)",
        )?;
        for (email, login) in found {
            q.execute((kept_as(ctx, host), email, login))?;
        }
        Ok(())
    });
    if let Err(e) = result {
        log::debug!("could not keep the author logins: {e}");
    }
}

/// Emails and logins from one page of GitHub's commit list.
pub fn parse_commits(list: &Value) -> Vec<(String, Option<String>)> {
    list.as_array()
        .into_iter()
        .flatten()
        .filter_map(|c| {
            let email = c["commit"]["author"]["email"].as_str()?.to_lowercase();
            Some((email, c["author"]["login"].as_str().map(str::to_string)))
        })
        .collect()
}

/// The accounts of the authors of `rows` (`[hash, email]`, the rows in view), keyed by lower-case
/// email. Addresses without an account are left out.
pub fn logins(ctx: &RepoCtx, rows: &[[String; 2]]) -> BTreeMap<String, Author> {
    let repo = forge::repo_of(ctx);
    let host = repo.as_ref().map_or("github.com", |r| r.host.as_str());
    let on_host = |login: &str| Author {
        host: host.to_string(),
        login: login.to_string(),
    };
    let known = load(ctx, host);
    let mut out = BTreeMap::new();
    let mut unknown: Vec<&[String; 2]> = Vec::new();
    for row in rows {
        let email = row[1].to_lowercase();
        if email.is_empty() || out.contains_key(&email) {
            continue;
        }
        if let Some(author) = noreply_author(&email, repo.as_ref()) {
            out.insert(email, author);
        } else if let Some(login) = known.get(&email) {
            if !login.is_empty() {
                out.insert(email, on_host(login));
            }
        } else if !unknown.iter().any(|r| r[1].eq_ignore_ascii_case(&email)) {
            unknown.push(row);
        }
    }
    let (Some(fr), Some(first)) = (&repo, unknown.first()) else {
        return out;
    };
    let Some(client) = Client::if_signed_in(ctx, fr) else {
        return out;
    };
    let asked = match fr.kind {
        Kind::Github => github::commit_page(&client, fr, &first[0]).map(|page| parse_commits(&page)),
        Kind::Gitlab => gitlab::authors(&client, fr, &unknown),
    };
    let Ok(list) = asked else {
        return out;
    };
    let mut found = BTreeMap::new();
    for (email, login) in list {
        if known.contains_key(&email) || found.contains_key(&email) {
            continue;
        }
        found.insert(email.clone(), login.clone().unwrap_or_default());
        if let Some(l) = login {
            out.insert(email, on_host(&l));
        }
    }
    if !found.is_empty() {
        save(ctx, host, &found);
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn noreply_addresses_name_the_login() {
        let at = |email: &str, repo: Option<&ForgeRepo>| {
            noreply_author(email, repo).map(|a| format!("{} on {}", a.login, a.host))
        };
        let on = |s: &str| Some(s.to_string());
        assert_eq!(at("12345+Octo-Cat@users.noreply.github.com", None), on("octo-cat on github.com"));
        assert_eq!(at("octocat@users.noreply.github.com", None), on("octocat on github.com"));
        assert_eq!(at("77-lea-v@users.noreply.gitlab.com", None), on("lea-v on gitlab.com"));
        assert_eq!(at("lea-v@users.noreply.gitlab.com", None), on("lea-v on gitlab.com"));
        assert_eq!(at("octocat@example.com", None), None);
        let own = ForgeRepo {
            kind: Kind::Gitlab,
            host: "code.example.org:8443".into(),
            owner: "team".into(),
            name: "card".into(),
            remote: "origin".into(),
            web_url: String::new(),
        };
        let email = "5-kim@users.noreply.code.example.org";
        assert_eq!(at(email, None), None, "an unknown host is not guessed");
        assert_eq!(at(email, Some(&own)), on("kim on code.example.org:8443"));
    }

    #[test]
    fn found_logins_are_kept_per_repository() {
        let ctx = RepoCtx::open("/work/card");
        let found = [("a@x.org", "alice"), ("b@x.org", "")]
            .map(|(e, l)| (e.to_string(), l.to_string()))
            .into();
        save(&ctx, "github.com", &found);
        assert_eq!(load(&ctx, "github.com"), found);
        assert!(load(&ctx, "gitlab.com").is_empty());
        assert!(load(&ctx.at("/work/other"), "github.com").is_empty());
        // Known addresses need no request, and one GitHub does not know has no login.
        let rows = [["h1", "A@x.org"], ["h2", "b@x.org"]].map(|r| r.map(String::from));
        let logins = logins(&ctx, &rows);
        let alice = Author { host: "github.com".into(), login: "alice".into() };
        assert_eq!(logins, [("a@x.org".to_string(), alice)].into());
    }

    #[test]
    fn commit_page_gives_logins() {
        let page = serde_json::json!([
            {"commit": {"author": {"email": "A@x.org"}}, "author": {"login": "alice"}},
            {"commit": {"author": {"email": "b@x.org"}}, "author": null}
        ]);
        assert_eq!(
            parse_commits(&page),
            vec![
                ("a@x.org".to_string(), Some("alice".to_string())),
                ("b@x.org".to_string(), None)
            ]
        );
    }
}
