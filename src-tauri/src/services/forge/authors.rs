//! GitHub logins for commit authors, for the pictures in the graph's author column.
//!
//! No request per commit: a `<id>+<login>@users.noreply.github.com` address names the login
//! itself; other addresses are looked up with one `GET /repos/{owner}/{repo}/commits` page for
//! the rows in view, which gives each commit's `author.login`. What was found (and what GitHub
//! does not know) is kept per repository in `cache.db`, so only new addresses cost a request.
//! The lookup runs for github.com repositories only, since the pictures come from github.com;
//! GitLab authors keep their initials for now.

use std::collections::BTreeMap;

use serde_json::Value;

use crate::core::repo_ctx::RepoCtx;
use crate::core::store::repo_key;
use crate::services::forge::{self, Kind, http::Client};

/// The login a GitHub noreply address stands for.
pub fn noreply_login(email: &str) -> Option<String> {
    let local = email
        .to_ascii_lowercase()
        .strip_suffix("@users.noreply.github.com")?
        .to_string();
    let login = local.split_once('+').map_or(local.as_str(), |(_, l)| l);
    (!login.is_empty()).then(|| login.to_string())
}

/// What was found for the repository before: email -> login, "" for an address GitHub does not
/// know. Empty when it cannot be read.
fn load(ctx: &RepoCtx) -> BTreeMap<String, String> {
    let known = ctx.cache().read(|c| {
        let mut q = c.prepare("SELECT email, login FROM author_login WHERE repo = ?1")?;
        let rows = q.query_map([repo_key(ctx.path())], |r| Ok((r.get(0)?, r.get(1)?)))?;
        Ok(rows.collect::<rusqlite::Result<_>>()?)
    });
    known.unwrap_or_else(|e| {
        log::debug!("could not read the known author logins: {e}");
        BTreeMap::new()
    })
}

/// Keep what was found for new addresses.
fn save(ctx: &RepoCtx, found: &BTreeMap<String, String>) {
    let result = ctx.cache().change(|tx| {
        let mut q = tx.prepare(
            "INSERT OR REPLACE INTO author_login (repo, email, login) VALUES (?1, ?2, ?3)",
        )?;
        for (email, login) in found {
            q.execute((repo_key(ctx.path()), email, login))?;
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

/// Logins for the authors of `rows` (`[hash, email]`, the rows in view), keyed by lower-case
/// email. Addresses without a login are left out.
pub fn logins(ctx: &RepoCtx, rows: &[[String; 2]]) -> BTreeMap<String, String> {
    let known = load(ctx);
    let mut out = BTreeMap::new();
    let mut unknown: Vec<&[String; 2]> = Vec::new();
    for row in rows {
        let email = row[1].to_lowercase();
        if email.is_empty() || out.contains_key(&email) {
            continue;
        }
        if let Some(login) = noreply_login(&email) {
            out.insert(email, login);
        } else if let Some(login) = known.get(&email) {
            if !login.is_empty() {
                out.insert(email, login.clone());
            }
        } else if !unknown.iter().any(|r| r[1].eq_ignore_ascii_case(&email)) {
            unknown.push(row);
        }
    }
    let Some(gh) = forge::repo_of(ctx).filter(|r| r.kind == Kind::Github && r.host == "github.com")
    else {
        return out;
    };
    let (Some(first), Some(client)) = (unknown.first(), Client::if_signed_in(ctx, &gh)) else {
        return out;
    };
    let url = format!(
        "/repos/{}/{}/commits?sha={}&per_page=100",
        gh.owner, gh.name, first[0]
    );
    let Ok(list) = client.get(&url) else {
        return out;
    };
    let mut found = BTreeMap::new();
    for (email, login) in parse_commits(&list) {
        if known.contains_key(&email) || found.contains_key(&email) {
            continue;
        }
        found.insert(email.clone(), login.clone().unwrap_or_default());
        if let Some(l) = login {
            out.insert(email, l);
        }
    }
    if !found.is_empty() {
        save(ctx, &found);
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn noreply_addresses_name_the_login() {
        assert_eq!(
            noreply_login("12345+Octo-Cat@users.noreply.github.com").as_deref(),
            Some("octo-cat")
        );
        assert_eq!(
            noreply_login("octocat@users.noreply.github.com").as_deref(),
            Some("octocat")
        );
        assert_eq!(noreply_login("octocat@example.com"), None);
    }

    #[test]
    fn found_logins_are_kept_per_repository() {
        let ctx = RepoCtx::open("/work/card");
        let found = [("a@x.org", "alice"), ("b@x.org", "")]
            .map(|(e, l)| (e.to_string(), l.to_string()))
            .into();
        save(&ctx, &found);
        assert_eq!(load(&ctx), found);
        assert!(load(&ctx.at("/work/other")).is_empty());
        // Known addresses need no request, and one GitHub does not know has no login.
        let rows = [["h1", "A@x.org"], ["h2", "b@x.org"]].map(|r| r.map(String::from));
        let logins = logins(&ctx, &rows);
        assert_eq!(
            logins,
            [("a@x.org".to_string(), "alice".to_string())].into()
        );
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
