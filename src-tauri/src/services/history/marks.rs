//! What "Only this branch" says about single commits (M43, after Sapling's smartlog): not pushed
//! yet, landed on the default branch as another commit, or replaced by a rewritten one.
//!
//! Two commits are taken for the same change when git finds the same patch in them
//! (`--cherry-mark`), or when author, author date and subject are equal: those stay when a commit
//! is amended or rebased, also when that changed its patch.

use std::collections::{BTreeMap, HashMap, HashSet};

use serde::Serialize;

use super::graph::scope::Near;
use crate::core::repo_ctx::RepoCtx;

/// Branches further apart than this many commits are not compared: every patch would be read.
const FAR_APART: usize = 3000;
/// At most this many commits are marked as not pushed.
const MOST_UNPUSHED: &str = "1000";

/// The marks of the commits that have one.
#[derive(Serialize, Default, Debug, PartialEq)]
pub struct Marks {
    /// Commits that no remote branch has. Empty without remote branches.
    pub unpushed: Vec<String>,
    /// Commits that landed or were rewritten, by hash.
    pub replaced: BTreeMap<String, Replaced>,
}

/// A commit whose change is in another commit.
#[derive(Serialize, Debug, Clone, PartialEq)]
pub struct Replaced {
    /// `landed` (on the default branch) or `rewritten`.
    pub how: &'static str,
    /// The branch with the other commit, by its short name.
    pub on: String,
    /// The other commit, when it is known which one.
    pub by: Option<String>,
}

/// The marks of the commits that "Only this branch" shows.
pub fn marks(ctx: &RepoCtx) -> Marks {
    let near = Near::of(ctx);
    let mut replaced = BTreeMap::new();
    let mut compare = |how, with: &String, branch: &String, squash| {
        for (hash, by) in same_changes(ctx, with, branch, squash) {
            let on = short(with).to_string();
            replaced.entry(hash).or_insert(Replaced { how, on, by });
        }
    };
    let locals = near.locals();
    // Landed says more than rewritten, so it goes first.
    let targets: Vec<&String> = near.default_remote.iter().chain(&near.default).collect();
    for branch in locals.iter().filter(|b| !targets.contains(b)) {
        for target in &targets {
            compare("landed", target, branch, true);
        }
    }
    // An upstream that still has the commits from before a rebase or amend.
    for (branch, upstream) in &near.upstreams {
        compare("rewritten", branch, upstream, false);
    }
    // A branch that stands on commits its parent has rewritten.
    let line: Vec<&String> = near.head.iter().chain(&near.parents).collect();
    for pair in line.windows(2) {
        compare("rewritten", pair[1], pair[0], false);
    }
    Marks {
        unpushed: unpushed(ctx, &near, &locals),
        replaced,
    }
}

fn short(name: &str) -> &str {
    name.strip_prefix("refs/heads/")
        .or_else(|| name.strip_prefix("refs/remotes/"))
        .unwrap_or(name)
}

/// Commits of these branches and HEAD that no remote branch has.
fn unpushed(ctx: &RepoCtx, near: &Near, locals: &[String]) -> Vec<String> {
    let remote = ctx.try_run(&["for-each-ref", "--count=1", "refs/remotes"]);
    if remote.is_none_or(|r| r.trim().is_empty()) {
        return Vec::new();
    }
    let mut args = vec!["rev-list", "-n", MOST_UNPUSHED];
    args.extend(locals.iter().map(String::as_str));
    if near.head.is_none() {
        args.push("HEAD");
    }
    args.extend(["--not", "--remotes"]);
    let out = ctx.try_run(&args).unwrap_or_default();
    out.lines().map(str::to_string).collect()
}

/// The commits that only `branch` has whose change is also in one that only `with` has, and that
/// one when it is known. With `squash`, also all of them when one commit there has all their
/// changes together.
pub(crate) fn same_changes(
    ctx: &RepoCtx,
    with: &str,
    branch: &str,
    squash: bool,
) -> HashMap<String, Option<String>> {
    let none = HashMap::new();
    let range = format!("{with}...{branch}");
    let most = format!("--max-count={}", FAR_APART + 1);
    let Some(apart) =
        ctx.try_run(&["rev-list", "--no-merges", "--left-right", &most, &range, "--"])
    else {
        return none;
    };
    let ours: HashSet<&str> = apart.lines().filter_map(|l| l.strip_prefix('>')).collect();
    let all = apart.lines().count();
    if ours.is_empty() || ours.len() == all || all > FAR_APART {
        return none;
    }
    // `=` for a commit whose patch is on both sides. Needs the files' contents, which a partial
    // clone may lack: then only the people and dates are compared.
    let log = |mark: &str| {
        let format = "--format=%m%x1f%H%x1f%ae%x1f%at%x1f%s";
        ctx.try_run(&["log", "--no-merges", mark, format, &range, "--"])
    };
    let Some(log) = log("--cherry-mark").or_else(|| log("--left-right")) else {
        return none;
    };
    let commits: Vec<(&str, &str, &str)> = log
        .lines()
        .filter_map(|l| {
            let mut f = l.splitn(3, '\x1f');
            Some((f.next()?, f.next()?, f.next()?))
        })
        .collect();
    let theirs: HashMap<&str, &str> = commits
        .iter()
        .filter(|(_, hash, _)| !ours.contains(hash))
        .map(|(_, hash, who)| (*who, *hash))
        .collect();
    let mut found: HashMap<String, Option<String>> = HashMap::new();
    for (mark, hash, who) in commits.iter().filter(|(_, hash, _)| ours.contains(hash)) {
        let by = theirs.get(who).map(|h| h.to_string());
        if by.is_some() || *mark == "=" {
            found.insert(hash.to_string(), by);
        }
    }
    if found.is_empty() && squash && let Some(by) = squashed(ctx, with, branch) {
        found.extend(ours.iter().map(|h| (h.to_string(), Some(by.clone()))));
    }
    found
}

/// The commit of `with` that has everything `branch` changed since they parted, as a squash merge
/// makes it. The branch's files are put in one loose commit, which git then compares; it gets the
/// same hash each time, and no ref.
fn squashed(ctx: &RepoCtx, with: &str, branch: &str) -> Option<String> {
    let base = ctx.try_run(&["merge-base", with, branch])?;
    let base = base.trim();
    let tree = ctx.rev(&format!("{branch}^{{tree}}"))?;
    if ctx.rev(&format!("{base}^{{tree}}"))? == tree {
        return None;
    }
    let who = [
        ("GIT_AUTHOR_NAME", "git-manager"),
        ("GIT_AUTHOR_EMAIL", "git-manager@localhost"),
        ("GIT_AUTHOR_DATE", "@0 +0000"),
        ("GIT_COMMITTER_NAME", "git-manager"),
        ("GIT_COMMITTER_EMAIL", "git-manager@localhost"),
        ("GIT_COMMITTER_DATE", "@0 +0000"),
    ];
    let one = ctx
        .run_env(&["commit-tree", &tree, "-p", base, "-m", "squash"], &who)
        .ok()?;
    let range = format!("{with}...{}", one.trim());
    let marked = ctx.try_run(&[
        "rev-list",
        "--no-merges",
        "--cherry-mark",
        "--left-only",
        &range,
        "--",
    ])?;
    marked
        .lines()
        .find_map(|l| l.strip_prefix('='))
        .map(str::to_string)
}
