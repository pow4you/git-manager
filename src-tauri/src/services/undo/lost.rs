//! Commits and stashes that nothing shows any more: on no branch, tag or remote branch, not on the
//! stash list and not in the Archive, but still in the repository. The reflogs, the undo log and
//! the timeline name most of them at once; `git fsck` finds the ones that nothing points to at
//! all, which takes a while in a large repository, so the window asks for it separately.
//!
//! What hangs together is one entry: the newest commit, with how many are under it.

use std::collections::{HashMap, HashSet};

use serde::Serialize;

use super::archive;
use super::timeline::{self, kinds_of, snapshot::EMAIL};
use crate::core::repo_ctx::RepoCtx;

/// At most so many lost commits are read, newest first.
const MOST: &str = "--max-count=2000";

/// Commits that can come back, by the newest of them; or a stash.
#[derive(Serialize, Debug, Clone, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct Lost {
    /// `commit` or `stash`.
    pub kind: &'static str,
    pub hash: String,
    /// The message's first line.
    pub subject: String,
    pub author: String,
    /// When it was committed, unix seconds.
    pub time: i64,
    /// How many lost commits come back with it, itself included.
    pub count: usize,
    /// Every one of them has a newer version on a branch: a rebase or an amend left it behind.
    pub replaced: bool,
}

struct Commit {
    hash: String,
    parents: Vec<String>,
    subject: String,
    author: String,
    /// Author time and subject, which a rewrite keeps.
    same: (String, String),
    time: i64,
}

/// What can come back, newest first. `deep` also asks `git fsck`.
pub fn list(ctx: &RepoCtx, deep: bool) -> Result<Vec<Lost>, String> {
    let commits = lost_commits(ctx, deep)?;
    let by_hash: HashMap<&str, &Commit> = commits.iter().map(|c| (c.hash.as_str(), c)).collect();
    let children: HashSet<&str> = commits.iter().flat_map(|c| &c.parents).map(String::as_str).collect();
    let oldest = commits.iter().filter_map(|c| c.same.0.parse::<i64>().ok()).min();
    let on_branches = oldest.map(|t| rewritten(ctx, t)).unwrap_or_default();
    let tips = commits.iter().filter(|c| !children.contains(c.hash.as_str()));
    let mut out: Vec<Lost> = tips
        // What `git stash` made on the way.
        .filter(|c| !c.subject.starts_with("index on ") && !c.subject.starts_with("untracked files on "))
        .map(|tip| {
            let index = tip.parents.get(1).and_then(|p| by_hash.get(p.as_str()));
            let stash = index.is_some_and(|c| c.subject.starts_with("index on "));
            let under = if stash { vec![tip] } else { reach(tip, &by_hash) };
            Lost {
                kind: if stash { "stash" } else { "commit" },
                hash: tip.hash.clone(),
                subject: tip.subject.clone(),
                author: tip.author.clone(),
                time: tip.time,
                count: under.len(),
                replaced: !stash && under.iter().all(|c| on_branches.contains(&c.same)),
            }
        })
        .collect();
    out.sort_by_key(|l| std::cmp::Reverse(l.time));
    Ok(out)
}

/// The lost commits that `tip` brings along, itself first.
fn reach<'a>(tip: &'a Commit, all: &HashMap<&str, &'a Commit>) -> Vec<&'a Commit> {
    let mut seen = HashSet::from([tip.hash.as_str()]);
    let mut out = vec![tip];
    let mut next = 0;
    while next < out.len() {
        let commit = out[next];
        next += 1;
        for p in &commit.parents {
            if let Some(&c) = all.get(p.as_str())
                && seen.insert(c.hash.as_str())
            {
                out.push(c);
            }
        }
    }
    out
}

/// The object id in a line of `git fsck`, whose words and their order depend on git's language:
/// `dangling commit <id>` is `commit <id> unreferenziert` in German. What kind of object it is,
/// [`kinds_of`] asks git.
fn id_in(line: &str) -> Option<&str> {
    line.split_whitespace()
        .find(|w| matches!(w.len(), 40 | 64) && w.bytes().all(|b| b.is_ascii_hexdigit()))
}

fn lost_commits(ctx: &RepoCtx, deep: bool) -> Result<Vec<Commit>, String> {
    let mut from = timeline::commits(ctx);
    if deep {
        let found = ctx.run(&["fsck", "--connectivity-only", "--no-progress", "--dangling"])?;
        from.extend(found.lines().filter_map(id_in).map(str::to_string));
    }
    let mut input = String::new();
    for (hash, kind) in kinds_of(ctx, from)? {
        if kind == "commit" {
            input += &format!("{hash}\n");
        }
    }
    let listed = ctx.try_run(&["stash", "list", "--format=%H"]).unwrap_or_default();
    let archived = archive::list(ctx, 0).into_iter().map(|a| a.hash);
    for hash in listed.lines().map(str::to_string).chain(archived) {
        input += &format!("^{hash}\n");
    }
    let args = [
        "log",
        "--format=%H%x1f%P%x1f%an%x1f%ae%x1f%at%x1f%ct%x1f%s",
        MOST,
        "--reflog",
        "--glob=refs/git-manager/undo",
        "--glob=refs/git-manager/redo",
        "--stdin",
        "--not",
        "HEAD",
        "--branches",
        "--tags",
        "--remotes",
    ];
    let out = ctx.run_with_input(&args, input.as_bytes())?;
    Ok(out
        .lines()
        .filter_map(|line| {
            let f: Vec<&str> = line.splitn(7, '\x1f').collect();
            let [hash, parents, author, email, authored, time, subject] = f[..] else { return None };
            // The timeline's own commits: what they hold is on it.
            (email != EMAIL).then(|| Commit {
                hash: hash.to_string(),
                parents: parents.split(' ').filter(|p| !p.is_empty()).map(str::to_string).collect(),
                subject: subject.to_string(),
                author: author.to_string(),
                same: (authored.to_string(), subject.to_string()),
                time: time.parse().unwrap_or(0),
            })
        })
        .collect())
}

/// Author time and subject of what is on a branch, for commits made from `since` on.
fn rewritten(ctx: &RepoCtx, since: i64) -> HashSet<(String, String)> {
    let since = format!("--since={since}");
    let args = ["log", "--format=%at%x1f%s", &since, "HEAD", "--branches", "--tags", "--remotes"];
    let out = ctx.try_run(&args).unwrap_or_default();
    out.lines().filter_map(|l| l.split_once('\x1f')).map(|(t, s)| (t.to_string(), s.to_string())).collect()
}

/// Put a lost stash back on the stash list. Lost commits come back as a new branch, through the
/// branch dialog.
pub fn restore_stash(ctx: &RepoCtx, hash: &str) -> Result<String, String> {
    let _lane = ctx.write_lane();
    let hash = ctx.commit_of(hash).ok_or("Git has cleaned up that stash.")?;
    let subject = ctx.run(&["log", "-1", "--format=%s", &hash])?;
    let subject = subject.trim();
    ctx.run(&["stash", "store", "-m", subject, &hash])?;
    super::forget_discard(ctx, &hash);
    Ok(format!("Restored the stash \"{subject}\"."))
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::commands::testing::TestRepo;

    fn found(r: &TestRepo, deep: bool) -> Vec<(String, String, usize, bool)> {
        let all = list(&RepoCtx::open(r.path()), deep).unwrap();
        all.into_iter().map(|l| (l.kind.to_string(), l.subject, l.count, l.replaced)).collect()
    }

    #[test]
    fn commits_that_a_reset_left_behind_are_one_entry() {
        let r = TestRepo::new("lost-reset");
        let first = r.git(&["rev-parse", "HEAD"]);
        r.commit("b.txt", "b\n", "one");
        r.commit("c.txt", "c\n", "two");
        assert!(found(&r, false).is_empty(), "nothing is lost yet");
        r.git(&["reset", "-q", "--hard", &first]);
        assert_eq!(found(&r, false), [("commit".into(), "two".into(), 2, false)]);
    }

    #[test]
    fn an_amended_commit_is_marked_as_replaced() {
        let r = TestRepo::new("lost-amend");
        r.commit("b.txt", "b\n", "one");
        std::fs::write(std::path::Path::new(&r.path()).join("b.txt"), "more\n").unwrap();
        r.git(&["commit", "-q", "-a", "--amend", "--no-edit"]);
        assert_eq!(found(&r, false), [("commit".into(), "one".into(), 1, true)]);
    }

    #[test]
    fn reads_fsck_in_any_language() {
        let id = "032b1d3055efe995d477a5fc180d2a332c63f3e9";
        assert_eq!(id_in(&format!("dangling commit {id}")), Some(id));
        assert_eq!(id_in(&format!("commit {id} unreferenziert")), Some(id));
        let sha256 = "a".repeat(64);
        assert_eq!(id_in(&format!("dangling commit {sha256}")), Some(&sha256[..]));
        assert_eq!(id_in("notice: HEAD points to an unborn branch (main)"), None);
    }

    #[test]
    fn a_dropped_stash_is_found_by_fsck_and_comes_back() {
        let r = TestRepo::new("lost-stash");
        r.commit("b.txt", "b\n", "one");
        std::fs::write(std::path::Path::new(&r.path()).join("b.txt"), "more\n").unwrap();
        r.git(&["stash", "push", "-q", "-m", "half done"]);
        let hash = r.git(&["rev-parse", "refs/stash"]);
        assert!(found(&r, true).is_empty(), "it is on the stash list");
        r.git(&["stash", "drop", "-q"]);
        assert!(found(&r, false).is_empty(), "nothing names it any more");
        assert_eq!(found(&r, true), [("stash".into(), "On main: half done".into(), 1, false)]);
        restore_stash(&RepoCtx::open(r.path()), &hash).unwrap();
        assert_eq!(r.git(&["rev-parse", "refs/stash"]), hash);
        assert!(found(&r, true).is_empty());
    }

    #[test]
    fn what_the_archive_has_is_not_listed_again() {
        let r = TestRepo::new("lost-archived");
        r.git(&["switch", "-q", "-c", "side"]);
        r.commit("b.txt", "b\n", "work");
        r.git(&["switch", "-q", "main"]);
        let ctx = RepoCtx::open(r.path());
        crate::services::rewrite::commits::delete_branch(&ctx, "side").unwrap();
        assert!(list(&ctx, true).unwrap().is_empty());
        let entry = archive::list(&ctx, 0).remove(0);
        archive::forget(&ctx, &entry.ref_name).unwrap();
        assert_eq!(list(&ctx, true).unwrap().len(), 1, "the undo log still has it");
    }
}
