//! Receipt before a rebase (M42): which commits it rewrites, where they go, and which other refs
//! keep the old ones. Read-only, and quick: a few git calls however long the branch is. Whether a
//! step would stop on a conflict takes one merge per commit, so [`super::precheck`] answers that
//! on its own.
//!
//! Only the checked-out branch moves: every rebase the app runs sets `rebase.updateRefs=false`,
//! since Undo records one branch. Other refs that point at a rewritten commit, or build on one,
//! are named instead.

use std::collections::{HashMap, HashSet};

use serde::Serialize;

use crate::core::git;
use crate::core::repo_ctx::RepoCtx;
use crate::core::repo_state::current_branch;
use crate::services::rewrite::reshape::Step;

/// What happens to one commit.
#[derive(Serialize, Debug, Clone, Copy, PartialEq)]
#[serde(rename_all = "camelCase")]
pub enum Fate {
    /// Comes back as a new commit.
    Rewritten,
    /// Goes into the commit before it.
    Squashed,
    /// The rebase stops there so it can be committed again in parts.
    Split,
    /// Dropped on the Reshape board.
    Dropped,
    /// Left out: the other side has a commit with the same patch.
    Present,
    /// A merge commit, which a rebase leaves out; the commits it brought in are replayed.
    Merge,
}

/// A commit the rebase does not leave as it is.
#[derive(Serialize, Debug, Clone, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct ReceiptCommit {
    /// The full hash.
    pub hash: String,
    /// The subject line.
    pub subject: String,
    /// What happens to it.
    pub fate: Fate,
}

/// What a rebase would do.
#[derive(Serialize, Debug)]
#[serde(rename_all = "camelCase")]
pub struct Receipt {
    /// The branch that moves: the checked-out one, or one of a stack.
    pub branch: String,
    /// The commit the new ones go on top of.
    pub onto: String,
    /// Its subject line.
    pub onto_subject: String,
    /// Commits of the branch that stay as they are (the ones before the first change of a
    /// reshape).
    pub kept: usize,
    /// The others, oldest first.
    pub commits: Vec<ReceiptCommit>,
    /// How many of `commits` a remote-tracking branch already has.
    pub pushed: usize,
    /// Other local branches and tags that have some of `commits` and keep them.
    pub left_behind: Vec<String>,
}

/// One commit of the range that is looked at.
struct Commit {
    hash: String,
    parents: Vec<String>,
    subject: String,
    /// The other side has the same patch.
    present: bool,
}

/// The commits of `tip` that `other` does not have, oldest first.
fn own_commits(ctx: &RepoCtx, other: &str, tip: &str) -> Result<Vec<Commit>, String> {
    let out = ctx.run(&[
        "log",
        "--reverse",
        "--topo-order",
        "--right-only",
        "--cherry-mark",
        "--format=%m%x1f%H%x1f%P%x1f%s%x1e",
        &format!("{other}...{tip}"),
    ])?;
    Ok(git::records(&out, '\x1e')
        .filter_map(|r| {
            let f: Vec<&str> = r.trim_start().splitn(4, '\x1f').collect();
            (f.len() == 4).then(|| Commit {
                present: f[0] == "=",
                hash: f[1].to_string(),
                parents: f[2].split_whitespace().map(str::to_string).collect(),
                subject: f[3].trim_end().to_string(),
            })
        })
        .collect())
}

/// Local branches (not `branch`) and tags that have any of `commits`.
fn left_behind(ctx: &RepoCtx, branch: &str, commits: &[&Commit]) -> Result<Vec<String>, String> {
    // What has one of them has one that builds on none of the others, so asking for those is enough.
    let all: HashSet<&str> = commits.iter().map(|c| c.hash.as_str()).collect();
    let roots: Vec<String> = commits
        .iter()
        .filter(|c| !c.parents.iter().any(|p| all.contains(p.as_str())))
        .map(|c| format!("--contains={}", c.hash))
        .collect();
    if roots.is_empty() {
        return Ok(Vec::new());
    }
    let mut args = vec!["for-each-ref", "--format=%(refname)"];
    args.extend(roots.iter().map(String::as_str));
    args.extend(["refs/heads", "refs/tags"]);
    let own = format!("refs/heads/{branch}");
    Ok(ctx
        .run(&args)?
        .lines()
        .filter(|r| *r != own)
        .filter_map(|r| r.strip_prefix("refs/heads/").or_else(|| r.strip_prefix("refs/tags/")))
        .map(str::to_string)
        .collect())
}

/// The receipt for `commits` (with their fates) going on top of `onto`.
fn receipt(
    ctx: &RepoCtx,
    branch: String,
    onto: String,
    kept: usize,
    commits: Vec<(&Commit, Fate)>,
    tip: &str,
) -> Result<Receipt, String> {
    let touched: Vec<&Commit> = commits.iter().map(|(c, _)| *c).collect();
    let local: HashSet<String> =
        ctx.run(&["rev-list", tip, "--not", "--remotes"])?.lines().map(str::to_string).collect();
    Ok(Receipt {
        left_behind: left_behind(ctx, &branch, &touched)?,
        pushed: touched.iter().filter(|c| !local.contains(&c.hash)).count(),
        onto_subject: ctx.subject(&onto),
        commits: commits
            .into_iter()
            .map(|(c, fate)| ReceiptCommit { hash: c.hash.clone(), subject: c.subject.clone(), fate })
            .collect(),
        branch,
        onto,
        kept,
    })
}

/// What `git rebase <other>` would do to the checked-out branch.
pub fn rebase(ctx: &RepoCtx, other: &str) -> Result<Receipt, String> {
    let branch = current_branch(ctx)?;
    let onto = ctx.commit_of(other).ok_or_else(|| format!("{other} is not a commit."))?;
    let own = own_commits(ctx, &onto, "HEAD")?;
    let commits = own
        .iter()
        .map(|c| {
            let fate = match c {
                _ if c.parents.len() > 1 => Fate::Merge,
                _ if c.present => Fate::Present,
                _ => Fate::Rewritten,
            };
            (c, fate)
        })
        .collect();
    receipt(ctx, branch, onto, 0, commits, "HEAD")
}

/// What moving a branch of a stack onto `onto` would do; `fates` says what happens to each of its
/// own commits, by hash. The commits it has from branches below it are not listed.
pub(crate) fn stacked(ctx: &RepoCtx, branch: &str, onto: &str, fates: &HashMap<String, Fate>) -> Result<Receipt, String> {
    let tip = format!("refs/heads/{branch}");
    let all = own_commits(ctx, onto, &tip)?;
    let commits = all.iter().filter_map(|c| Some((c, *fates.get(&c.hash)?))).collect();
    receipt(ctx, branch.to_string(), onto.to_string(), 0, commits, &tip)
}

/// The receipt for commits of the checked-out branch that are written again where they are: hash,
/// parents and subject of each, oldest first.
pub fn rewriting(ctx: &RepoCtx, branch: &str, commits: Vec<(String, Vec<String>, String)>) -> Result<Receipt, String> {
    let commits: Vec<Commit> = commits
        .into_iter()
        .map(|(hash, parents, subject)| Commit { hash, parents, subject, present: false })
        .collect();
    let onto = commits.first().and_then(|c| c.parents.first()).cloned().unwrap_or_default();
    receipt(ctx, branch.to_string(), onto, 0, commits.iter().map(|c| (c, Fate::Rewritten)).collect(), "HEAD")
}

/// How many of the first steps leave their commit as it is: git fast-forwards over them.
fn unchanged_steps(steps: &[Step], original: &[Commit]) -> usize {
    let same = steps
        .iter()
        .zip(original)
        .take_while(|(s, c)| {
            s.hash == c.hash
                && s.action == "pick"
                && s.message.as_deref().is_none_or(|m| m.trim().is_empty())
        })
        .count();
    // The commit another one is squashed into changes too.
    let next = steps[same..].iter().find(|s| s.action != "drop");
    if next.is_some_and(|s| s.action == "squash") { same.saturating_sub(1) } else { same }
}

/// What the Reshape board's `steps` on `base` would do to the checked-out branch.
pub fn reshape(ctx: &RepoCtx, base: &str, steps: &[Step]) -> Result<Receipt, String> {
    let branch = current_branch(ctx)?;
    let base = ctx.commit_of(base).ok_or_else(|| format!("{base} is not a commit."))?;
    let original = own_commits(ctx, &base, "HEAD")?;
    let kept = unchanged_steps(steps, &original);
    let commits = steps[kept..]
        .iter()
        .map(|s| {
            let c = original
                .iter()
                .find(|c| c.hash == s.hash)
                .ok_or("The branch changed since the plan was loaded. Reload and try again.")?;
            let fate = match s.action.as_str() {
                "drop" => Fate::Dropped,
                "squash" => Fate::Squashed,
                "split" => Fate::Split,
                _ => Fate::Rewritten,
            };
            Ok((c, fate))
        })
        .collect::<Result<Vec<_>, String>>()?;
    let onto = match kept {
        0 => base,
        n => original[n - 1].hash.clone(),
    };
    receipt(ctx, branch, onto, kept, commits, "HEAD")
}
