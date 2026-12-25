//! Data for finding things: recently checked-out branches, tags, commit search, tracked files.

use std::collections::HashSet;

use serde::{Deserialize, Serialize};

use crate::core::repo_ctx::RepoCtx;

/// How far back the HEAD reflog is read for recent branches (as GitHub Desktop does).
const REFLOG_LIMIT: &str = "2500";

/// Branch names in the order they were last checked out, newest first, without duplicates.
/// `subjects` are reflog subjects (`%gs`), newest first. A branch renamed later is dropped under
/// its old name. Targets that are not branches (a detached commit) are left to the caller.
pub fn parse_checkouts(subjects: &str) -> Vec<String> {
    let mut seen = HashSet::new();
    let mut renamed_away = HashSet::new();
    let mut out = Vec::new();
    for line in subjects.lines() {
        let target = if let Some(rest) = line.strip_prefix("checkout: moving from ") {
            rest.rsplit_once(" to ").map(|(_, to)| to)
        } else if let Some(rest) = line.strip_prefix("Branch: renamed ") {
            rest.split_once(" to ").map(|(from, to)| {
                renamed_away.insert(from.trim_start_matches("refs/heads/").to_string());
                to.trim_start_matches("refs/heads/")
            })
        } else {
            None
        };
        let Some(name) = target.map(str::trim).filter(|n| !n.is_empty()) else {
            continue;
        };
        if renamed_away.contains(name) || !seen.insert(name.to_string()) {
            continue;
        }
        out.push(name.to_string());
    }
    out
}

/// Local branches in the order they were last checked out, newest first. Only names in
/// `locals` count; an unborn or reflog-less repository gives none.
pub fn recent_branches(ctx: &RepoCtx, locals: &HashSet<String>) -> Vec<String> {
    let subjects = ctx.try_run(
        &[
            "log",
            "-g",
            "--format=%gs",
            "-n",
            REFLOG_LIMIT,
            "HEAD",
            "--",
        ],
    )
    .unwrap_or_default();
    parse_checkouts(&subjects)
        .into_iter()
        .filter(|n| locals.contains(n))
        .collect()
}

/// A tag, for the sidebar and search.
#[derive(Serialize, Deserialize, Clone, Debug, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct Tag {
    /// The tag name without `refs/tags/`.
    pub name: String,
    /// The commit it points at (annotated tags are peeled).
    pub hash: String,
    /// Creation date (the tag's own date, or the commit's for a lightweight tag), unix seconds.
    pub date: i64,
    /// An annotated tag (a tag object) rather than a lightweight one.
    pub annotated: bool,
}

/// Tags, newest first.
pub fn tags(ctx: &RepoCtx) -> Vec<Tag> {
    let out = ctx.try_run(
        &[
            "for-each-ref",
            "--sort=-creatordate",
            "--format=%(refname:short)%1f%(objectname)%1f%(*objectname)%1f%(creatordate:unix)%1f%(objecttype)",
            "refs/tags",
        ],
    )
    .unwrap_or_default();
    parse_tags(&out)
}

/// Parse the `for-each-ref` lines of [`tags`]' format.
fn parse_tags(out: &str) -> Vec<Tag> {
    out.lines()
        .filter_map(|line| {
            let f: Vec<&str> = line.split('\x1f').collect();
            if f.len() < 5 {
                return None;
            }
            let annotated = f[4] == "tag";
            let hash = if annotated && !f[2].is_empty() {
                f[2]
            } else {
                f[1]
            };
            Some(Tag {
                name: f[0].to_string(),
                hash: hash.to_string(),
                date: f[3].parse().unwrap_or(0),
                annotated,
            })
        })
        .collect()
}

/// A commit found by the search box.
#[derive(Serialize, Clone, Debug, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct CommitHit {
    /// The full hash.
    pub hash: String,
    /// The subject line.
    pub subject: String,
    /// The author's name.
    pub author: String,
    /// Committer date, unix seconds.
    pub date: i64,
}

/// The `git log` format [`parse_hits`] reads.
const HIT_FORMAT: &str = "--format=%H%x00%s%x00%an%x00%ct";

/// Parse `git log` output in [`HIT_FORMAT`].
fn parse_hits(out: &str) -> Vec<CommitHit> {
    out.lines()
        .filter_map(|line| {
            let f: Vec<&str> = line.split('\0').collect();
            (f.len() >= 4).then(|| CommitHit {
                hash: f[0].to_string(),
                subject: f[1].to_string(),
                author: f[2].to_string(),
                date: f[3].parse().unwrap_or(0),
            })
        })
        .collect()
}

/// Commits on branches, remote branches and tags whose message or author contains `query`
/// (case-insensitive, taken literally), newest first. A query that names a commit (a SHA or
/// its prefix) puts that commit first. Stashes are not searched.
pub fn search_commits(ctx: &RepoCtx, query: &str, limit: usize) -> Vec<CommitHit> {
    let q = query.trim();
    if q.is_empty() {
        return Vec::new();
    }
    let n = limit.max(1).to_string();
    let mut hits = Vec::new();
    if q.len() >= 4 && q.chars().all(|c| c.is_ascii_hexdigit()) {
        if let Some(hash) = ctx.commit_of(q) {
            hits.extend(parse_hits(
                &ctx.try_run(&["log", "-1", HIT_FORMAT, &hash, "--"]).unwrap_or_default(),
            ));
        }
    }
    let base = [
        "log",
        "--branches",
        "--remotes",
        "--tags",
        "-i",
        "-F",
        "-n",
        &n,
        HIT_FORMAT,
    ];
    let mut found = Vec::new();
    for filter in [format!("--grep={q}"), format!("--author={q}")] {
        let mut args: Vec<&str> = base.to_vec();
        args.push(&filter);
        args.push("--");
        found.extend(parse_hits(&ctx.try_run(&args).unwrap_or_default()));
    }
    found.sort_by(|a, b| b.date.cmp(&a.date));
    let mut seen: HashSet<String> = hits.iter().map(|h| h.hash.clone()).collect();
    for h in found {
        if hits.len() >= limit {
            break;
        }
        if seen.insert(h.hash.clone()) {
            hits.push(h);
        }
    }
    hits
}

/// Commits found by graph search, among those the graph shows.
#[derive(Debug, Serialize, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct GraphSearch {
    /// The matching commits, newest first.
    pub hashes: Vec<String>,
    /// More commits matched than `limit`.
    pub truncated: bool,
}

/// `text` with every regex character escaped, for `git log -G`.
fn regex_literal(text: &str) -> String {
    let mut out = String::with_capacity(text.len());
    for c in text.chars() {
        if "\\.^$|?*+()[]{}".contains(c) {
            out.push('\\');
        }
        out.push(c);
    }
    out
}

/// Graph search: commits of the graph's branches and tags whose message or author contains the
/// text (case ignored), or whose SHA starts with it; with `diffs`, also those whose changes add
/// or remove a line containing it. Words starting with `path:` limit the search to those paths;
/// with only paths, every commit that touched them matches. `from`: the commits a graph that does
/// not show every branch starts from ([`graph::shown_from`](super::graph::shown_from)).
pub fn graph_search(
    ctx: &RepoCtx,
    query: &str,
    diffs: bool,
    limit: usize,
    from: Option<&[String]>,
) -> GraphSearch {
    let mut paths = Vec::new();
    let mut words = Vec::new();
    // Only at plain spaces: any other kind is something to look for.
    for word in query.split(' ').filter(|w| !w.is_empty()) {
        match word.strip_prefix("path:") {
            Some(p) if !p.is_empty() => paths.push(p.to_string()),
            Some(_) => {}
            None => words.push(word),
        }
    }
    let text = words.join(" ");
    if text.is_empty() && paths.is_empty() {
        return GraphSearch {
            hashes: Vec::new(),
            truncated: false,
        };
    }
    let n = (limit + 1).to_string();
    let mut base = vec!["log", "-i", "-n", &n, "--format=%H"];
    match from {
        Some(_) => base.push("--stdin"),
        None => base.extend(["--branches", "--remotes", "--tags", "HEAD"]),
    }
    let tips = from.map(|f| f.join("\n") + "\n").unwrap_or_default();
    let run = |filter: Option<&str>, fixed: bool| -> Vec<String> {
        let mut args: Vec<&str> = base.clone();
        if fixed {
            args.push("-F");
        }
        if let Some(f) = filter {
            args.push(f);
        }
        args.push("--");
        args.extend(paths.iter().map(String::as_str));
        let out = match from {
            Some([]) => None,
            Some(_) => ctx.run_with_input(&args, tips.as_bytes()).ok(),
            None => ctx.try_run(&args),
        };
        let out = out.unwrap_or_default();
        out.lines().map(str::to_string).collect()
    };

    let mut found: Vec<String> = Vec::new();
    if text.is_empty() {
        found = run(None, false);
    } else {
        if text.len() >= 4 && text.chars().all(|c| c.is_ascii_hexdigit()) {
            let lower = text.to_ascii_lowercase();
            found.extend(
                run(None, false)
                    .into_iter()
                    .filter(|h| h.starts_with(&lower)),
            );
            if paths.is_empty() && from.is_none() {
                if let Some(h) = ctx.commit_of(&text) {
                    found.push(h);
                }
            }
        }
        found.extend(run(Some(&format!("--grep={text}")), true));
        found.extend(run(Some(&format!("--author={text}")), true));
        if diffs {
            found.extend(run(Some(&format!("-G{}", regex_literal(&text))), false));
        }
    }
    let mut seen = HashSet::new();
    found.retain(|h| seen.insert(h.clone()));
    let truncated = found.len() > limit;
    found.truncate(limit);
    GraphSearch {
        hashes: found,
        truncated,
    }
}

/// Files tracked in the index, as repository-relative paths with forward slashes.
pub fn list_files(ctx: &RepoCtx) -> Result<Vec<String>, String> {
    let out = ctx.run_raw(&["ls-files", "-z"])?;
    Ok(out
        .split(|b| *b == 0)
        .filter(|p| !p.is_empty())
        .map(|p| String::from_utf8_lossy(p).into_owned())
        .collect())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn checkouts_newest_first_without_duplicates() {
        let reflog = "commit: tweak\n\
                      checkout: moving from feat/src to main\n\
                      checkout: moving from main to feat/src\n\
                      checkout: moving from M19 to main\n\
                      reset: moving to HEAD~1\n\
                      checkout: moving from main to M19\n";
        assert_eq!(parse_checkouts(reflog), ["main", "feat/src", "M19"]);
    }

    #[test]
    fn renamed_branches_keep_only_the_new_name() {
        let reflog = "checkout: moving from main to docs/new\n\
                      Branch: renamed refs/heads/docs/old to refs/heads/docs/new\n\
                      checkout: moving from main to docs/old\n";
        assert_eq!(parse_checkouts(reflog), ["docs/new"]);
    }

    #[test]
    fn detached_targets_are_left_to_the_caller() {
        let reflog =
            "checkout: moving from main to 1a2b3c4d\ncheckout: moving from 1a2b3c4d to main\n";
        assert_eq!(parse_checkouts(reflog), ["1a2b3c4d", "main"]);
    }

    #[test]
    fn tags_peel_annotated() {
        let out = "v1.1\x1ftagobj\x1fcommit1\x1f200\x1ftag\nv1.0\x1fcommit0\x1f\x1f100\x1fcommit\n";
        assert_eq!(
            parse_tags(out),
            [
                Tag {
                    name: "v1.1".into(),
                    hash: "commit1".into(),
                    date: 200,
                    annotated: true
                },
                Tag {
                    name: "v1.0".into(),
                    hash: "commit0".into(),
                    date: 100,
                    annotated: false
                },
            ]
        );
    }
}
