//! Finding the first commit that fails, between a good and a bad one. Git's own algorithm picks
//! the commit to try (`git rev-list --bisect-all`), from the marks the window holds: no
//! `git bisect start`, so no state in the repository and no checkout in the work tree. The runner
//! marks the commits ([`run`]), or the user does, who can look at a commit's files in the managed
//! folder ([`files`]).

use serde::{Deserialize, Serialize};

use super::checks::{self, CommitCheck, Tell};
use super::{NO_COMMAND, Session};
use crate::core::git::CANCELLED;
use crate::core::repo_ctx::RepoCtx;

/// At most this many suspects are listed when skipped commits hide the first bad one.
const MOST_SUSPECTS: usize = 20;

/// What is known so far: commits, or names of commits.
#[derive(Deserialize, Debug, Clone, Default)]
#[serde(rename_all = "camelCase")]
pub struct Marks {
    /// Commits without the problem; at least one.
    pub good: Vec<String>,
    /// The oldest commit known to have it.
    pub bad: String,
    /// Commits that could not be judged.
    #[serde(default)]
    pub skipped: Vec<String>,
}

/// A commit as the dialog shows it.
#[derive(Serialize, Debug, Clone, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct Suspect {
    /// The full hash.
    pub hash: String,
    /// Its subject line.
    pub subject: String,
}

/// Where the search stands.
#[derive(Serialize, Debug, Clone, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct Step {
    /// The marks with full hashes.
    pub good: Vec<String>,
    /// See `good`.
    pub bad: String,
    /// See `good`.
    pub skipped: Vec<String>,
    /// The commit to try next; None when there is nothing left to try.
    pub next: Option<Suspect>,
    /// How many commits could be the first bad one.
    pub left: usize,
    /// About how many tries that takes.
    pub steps: usize,
    /// The first bad commit, once it is certain.
    pub found: Option<Suspect>,
    /// The commits it could be, when only skipped ones are left to try.
    pub suspects: Vec<Suspect>,
}

fn commit(ctx: &RepoCtx, name: &str) -> Result<String, String> {
    let name = name.trim();
    ctx.commit_of(name).filter(|_| !name.is_empty()).ok_or_else(|| format!("\"{name}\" is not a commit."))
}

fn suspect(ctx: &RepoCtx, hash: &str) -> Suspect {
    Suspect { hash: hash.to_string(), subject: ctx.subject(hash) }
}

/// The next commit to try, or the first bad one.
pub fn step(ctx: &RepoCtx, marks: &Marks) -> Result<Step, String> {
    let bad = commit(ctx, &marks.bad)?;
    let good = marks.good.iter().map(|g| commit(ctx, g)).collect::<Result<Vec<_>, _>>()?;
    let skipped = marks.skipped.iter().map(|s| commit(ctx, s)).collect::<Result<Vec<_>, _>>()?;
    if good.is_empty() {
        return Err("Pick a commit without the problem.".into());
    }
    for g in &good {
        if *g == bad || !ctx.is_ancestor(g, &bad)? {
            return Err("The good commit has to come before the bad one.".into());
        }
    }
    let mut args = vec!["rev-list", "--bisect-vars", "--bisect-all", bad.as_str(), "--not"];
    args.extend(good.iter().map(String::as_str));
    let out = ctx.run(&args)?;
    // The commits, the best one to try first, then a line of dashes and the numbers.
    let (list, vars) = out.split_once("------").ok_or("Git did not say which commit to try.")?;
    let all: Vec<&str> = list.lines().filter_map(|l| l.split_whitespace().next()).collect();
    let number = |name: &str| {
        let line = vars.lines().find_map(|l| l.strip_prefix(name)?.strip_prefix('='));
        line.and_then(|v| v.trim().parse().ok()).unwrap_or(0)
    };
    let next = all.iter().find(|h| **h != bad && !skipped.iter().any(|s| s == *h)).map(|h| suspect(ctx, h));
    let certain = all.len() <= 1;
    let suspects = if next.is_none() && !certain {
        all.iter().take(MOST_SUSPECTS).map(|h| suspect(ctx, h)).collect()
    } else {
        Vec::new()
    };
    Ok(Step {
        left: all.len(),
        // Git counts the tries after this one.
        steps: number("bisect_steps") + usize::from(next.is_some()),
        found: certain.then(|| suspect(ctx, &bad)),
        next,
        suspects,
        good,
        bad,
        skipped,
    })
}

/// Let `command` mark the commits until the first bad one is certain: exit code 0 is good, 125
/// skips the commit, any other is bad (as for `git bisect run`). Both ends are checked first, since
/// a wrong mark there leads to a wrong answer. Results are kept as for any check.
pub fn run(ctx: &RepoCtx, marks: &Marks, command: &str, tell: Tell) -> Result<Step, String> {
    let command = command.trim();
    if command.is_empty() {
        return Err(NO_COMMAND.into());
    }
    let mut at = step(ctx, marks)?;
    let session = Session::open(ctx)?;
    let check = |hash: &str| -> Result<CommitCheck, String> {
        if session.stopped() {
            return Err(CANCELLED.into());
        }
        checks::one(ctx, &session, 0, hash, command, false, tell)
    };
    if check(&at.bad)?.state == "passed" {
        return Err("The command passes on the bad commit, so it does not find this problem.".into());
    }
    for g in &at.good {
        if check(g)?.state == "failed" {
            return Err("The command fails on the good commit too. Pick an older one.".into());
        }
    }
    while let Some(next) = at.next.take() {
        let mut marks = Marks { good: at.good, bad: at.bad, skipped: at.skipped };
        match check(&next.hash)?.state {
            "passed" => marks.good.push(next.hash),
            "skipped" => marks.skipped.push(next.hash),
            _ => marks.bad = next.hash,
        }
        at = step(ctx, &marks)?;
    }
    Ok(at)
}

/// Check a commit out in the managed folder, to look at it or try it by hand; gives the folder.
/// The next command or commit there replaces it.
pub fn files(ctx: &RepoCtx, hash: &str) -> Result<String, String> {
    let hash = commit(ctx, hash)?;
    let dir = Session::open(ctx)?.files(ctx, &hash)?;
    Ok(dir.to_string_lossy().replace('\\', "/"))
}
