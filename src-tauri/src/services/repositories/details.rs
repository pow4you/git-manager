//! What the repository switcher shows of each repository besides its name and path: where it is
//! published and who owns it, who contributes to it, and when something in it changed last.
//!
//! Everything but the uncommitted files depends on the refs and the config only, so it is a saved
//! answer (see [`saved`](crate::core::saved)): with nothing new, a repository costs one `git status`.

use std::collections::HashMap;
use std::path::Path;
use std::time::UNIX_EPOCH;

use serde::{Deserialize, Serialize};

use crate::core::repo_ctx::RepoCtx;
use crate::core::repo_state::now;
use crate::core::saved::Read;
use crate::core::refs;
use crate::services::forge::{self, ForgeRepo, authors};
use crate::services::worktrees;

/// This many contributors come with their name and login; the others are only counted.
const SHOWN: usize = 3;

/// One repository in the switcher, in detail.
#[derive(Serialize, Debug, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct RepoDetails {
    /// The forge repository a remote points to; `None` when it is not published.
    pub forge: Option<ForgeRepo>,
    /// The contributors with the most commits, most first; at most [`SHOWN`].
    pub contributors: Vec<Contributor>,
    /// How many people have commits in the checked-out branch.
    pub contributor_count: usize,
    /// When it changed last, in unix seconds: the newest commit of the local branches, or an
    /// uncommitted file written after it. `None` without commits or changes.
    pub edited: Option<i64>,
    /// Its other worktrees whose folders exist; none when this is one itself.
    pub worktrees: Vec<LinkedWorktree>,
}

/// Another worktree of a repository in the switcher.
#[derive(Serialize, Deserialize, Debug, Clone, PartialEq)]
pub struct LinkedWorktree {
    pub path: String,
    /// The folder's name.
    pub name: String,
    /// The branch it has checked out; `None` when detached.
    pub branch: Option<String>,
}

/// Someone with commits in a repository.
#[derive(Serialize, Deserialize, Debug, Clone, PartialEq)]
pub struct Contributor {
    pub name: String,
    /// Their private commit address if they have one, else the one with the most commits.
    pub email: String,
    /// Their login, for the picture, when it is known.
    pub login: Option<String>,
    /// The host the login is on; github.com when not given.
    #[serde(default)]
    pub host: Option<String>,
}

/// The part that holds while no ref and no config changes.
#[derive(Serialize, Deserialize)]
struct About {
    forge: Option<ForgeRepo>,
    contributors: Vec<Contributor>,
    count: usize,
    committed: Option<i64>,
    worktrees: Vec<LinkedWorktree>,
}

const ABOUT: Read<About> = Read {
    domain: "about",
    basis: refs::fingerprint,
    ask: |ctx, same| Ok(same.unwrap_or_else(|| about(ctx))),
};

/// [`ABOUT`]'s contributors with the logins the forge knows; apart, because it may ask it.
const LOGINS: Read<Vec<Contributor>> = Read {
    domain: "contributor-logins",
    basis: refs::fingerprint,
    ask: |ctx, same| match same {
        Some(same) => Ok(same),
        None => Ok(with_logins(ctx, ABOUT.now(ctx)?.value.contributors)),
    },
};

/// The details of a repository. What git cannot tell (the folder is gone) stays empty. With
/// `pictures`, the forge is asked for logins that the addresses do not name.
pub fn details(ctx: &RepoCtx, pictures: bool) -> Result<RepoDetails, String> {
    let about = ABOUT.now(ctx)?.value;
    let contributors = if pictures {
        LOGINS.now(ctx)?.value
    } else {
        about.contributors
    };
    Ok(RepoDetails {
        forge: about.forge,
        contributors,
        contributor_count: about.count,
        edited: about.committed.max(last_written(ctx)),
        worktrees: about
            .worktrees
            .into_iter()
            .filter(|w| Path::new(&w.path).exists())
            .collect(),
    })
}

fn about(ctx: &RepoCtx) -> About {
    let log = ctx.try_run(&["shortlog", "-s", "-n", "-e", "--no-merges", "HEAD"]);
    let forge = forge::repo_of(ctx);
    let mut contributors = people(&log.unwrap_or_default(), forge.as_ref());
    let count = contributors.len();
    contributors.truncate(SHOWN);
    let newest = [
        "for-each-ref",
        "--sort=-committerdate",
        "--count=1",
        "--format=%(committerdate:unix)",
        "refs/heads",
    ];
    About {
        forge,
        contributors,
        count,
        committed: ctx.try_run(&newest).and_then(|t| t.trim().parse().ok()),
        worktrees: worktrees::linked(ctx)
            .into_iter()
            .map(|w| LinkedWorktree {
                path: w.path,
                name: w.name,
                branch: w.branch,
            })
            .collect(),
    }
}

/// The people in `git shortlog -s -n -e`, most commits first. Lines with the same name, address
/// or login are one person. `forge` is where the repository is published.
fn people(shortlog: &str, forge: Option<&ForgeRepo>) -> Vec<Contributor> {
    let mut found: Vec<(u64, Contributor)> = Vec::new();
    let mut known: HashMap<String, usize> = HashMap::new();
    for line in shortlog.lines() {
        let Some((commits, who)) = line.trim().split_once('\t') else {
            continue;
        };
        let Some((name, email)) = who.strip_suffix('>').and_then(|w| w.rsplit_once('<')) else {
            continue;
        };
        let (name, email) = (name.trim(), email.trim());
        let commits: u64 = commits.trim().parse().unwrap_or(0);
        let account = authors::noreply_author(email, forge);
        let keys: Vec<String> = [
            ("name", Some(name.to_lowercase())),
            ("email", Some(email.to_lowercase())),
            ("login", account.as_ref().map(|a| a.login.clone())),
        ]
        .into_iter()
        .filter_map(|(kind, key)| Some(format!("{kind}:{}", key.filter(|k| !k.is_empty())?)))
        .collect();
        let at = keys.iter().find_map(|k| known.get(k).copied());
        let at = at.unwrap_or_else(|| {
            let person = Contributor {
                name: name.to_string(),
                email: email.to_string(),
                login: None,
                host: None,
            };
            found.push((0, person));
            found.len() - 1
        });
        let (total, person) = &mut found[at];
        *total += commits;
        if person.login.is_none()
            && let Some(a) = account
        {
            person.email = email.to_string();
            (person.login, person.host) = (Some(a.login), Some(a.host));
        }
        for key in keys {
            known.entry(key).or_insert(at);
        }
    }
    found.sort_by_key(|(commits, _)| std::cmp::Reverse(*commits));
    found.into_iter().map(|(_, person)| person).collect()
}

/// Look up the logins that the addresses do not name, one commit of each person at a time.
fn with_logins(ctx: &RepoCtx, mut people: Vec<Contributor>) -> Vec<Contributor> {
    for p in people.iter_mut().filter(|p| p.login.is_none()) {
        let author = format!("--author=<{}>", p.email);
        let newest = ["log", "-1", "--format=%H", "--fixed-strings", &author, "HEAD"];
        let Some(hash) = ctx.try_run(&newest) else {
            continue;
        };
        let row = [hash.trim().to_string(), p.email.clone()];
        if let Some(a) = authors::logins(ctx, &[row]).remove(&p.email.to_lowercase()) {
            (p.login, p.host) = (Some(a.login), Some(a.host));
        }
    }
    people
}

/// When the newest of the uncommitted files was written.
fn last_written(ctx: &RepoCtx) -> Option<i64> {
    // Without renames, every entry is "XY path".
    let status = ctx.try_run(&["status", "--porcelain", "-z", "--no-renames"])?;
    let written = |entry: &str| {
        let meta = std::fs::metadata(ctx.path().join(entry.get(3..)?)).ok()?;
        let since = meta.modified().ok()?.duration_since(UNIX_EPOCH).ok()?;
        Some(since.as_secs() as i64)
    };
    // A file from a computer whose clock is ahead was not written in the future.
    let newest = status.split('\0').filter_map(written).max()?;
    Some(newest.min(now()))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn one_person_with_several_addresses_counts_once() {
        let log = "    10\tKim <kim@work.example>\n     7\tLea <lea@example.org>\n     5\tLea <12+lea-x@users.noreply.github.com>\n     1\tlea-x <lea-x@users.noreply.github.com>\n     1\tBo <bo@example.org>\n";
        let found = people(log, None);
        let shown: Vec<_> = found
            .iter()
            .map(|p| (p.name.as_str(), p.login.as_deref()))
            .collect();
        // Lea's 13 commits come before Kim's 10.
        assert_eq!(
            shown,
            [("Lea", Some("lea-x")), ("Kim", None), ("Bo", None)]
        );
        assert!(people("", None).is_empty());
    }
}
