//! Conflict radar (M42): where the checked-out branch would conflict with other branches, local and
//! remote, that change the same files. A prediction: every merge is tried in memory
//! (`git merge-tree`), and nothing is written. Asked for, since it takes a few git calls per branch.

use std::collections::HashSet;
use std::sync::atomic::{AtomicUsize, Ordering};

use serde::Serialize;

use crate::core::repo_ctx::RepoCtx;
use crate::core::repo_state::current_branch;
use crate::services::rewrite::in_memory::merge_trees;

/// At most this many branches are compared, the ones with the newest commits.
const MAX_BRANCHES: usize = 60;
/// How many are compared at once. Each waits for git, so this is not a matter of cores.
const AT_ONCE: usize = 6;

/// A branch that changes files the checked-out branch changes too.
#[derive(Serialize, Debug, Clone, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct Overlap {
    /// Its short name (`feature`, `origin/feature`).
    pub branch: String,
    /// It is a remote-tracking branch.
    pub remote: bool,
    /// Who wrote its newest commit.
    pub author: String,
    /// When that was committed, unix seconds.
    pub time: i64,
    /// How many files both change.
    pub shared: usize,
    /// The files that would conflict; empty when a merge would be clean.
    pub conflicts: Vec<String>,
}

/// The comparison with every other branch.
#[derive(Serialize, Debug, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct Radar {
    /// The checked-out branch.
    pub branch: String,
    /// How many branches were compared.
    pub compared: usize,
    /// Branches left out because there were more than fit.
    pub left_out: usize,
    /// The ones that change the same files: conflicts first, then the newest.
    pub overlaps: Vec<Overlap>,
}

/// A branch to compare with.
struct Other {
    name: String,
    full_ref: String,
    author: String,
    time: i64,
}

/// Branches with commits HEAD does not have, newest first; one per commit, local ones preferred.
/// The branch's own copies on remotes are not other work.
fn others(ctx: &RepoCtx, branch: &str) -> Result<Vec<Other>, String> {
    let out = ctx.run(&[
        "for-each-ref",
        "--sort=-committerdate",
        "--no-merged=HEAD",
        "--format=%(refname)%00%(objectname)%00%(symref)%00%(authorname)%00%(committerdate:unix)",
        "refs/heads",
        "refs/remotes",
    ])?;
    let upstream = ctx
        .try_run(&["rev-parse", "--symbolic-full-name", "@{upstream}"])
        .map(|u| u.trim().to_string());
    let remotes = ctx.run(&["remote"])?;
    let mut own: HashSet<String> = remotes.lines().map(|r| format!("refs/remotes/{}/{branch}", r.trim())).collect();
    own.extend(upstream);
    let rows: Vec<Vec<&str>> = out.lines().map(|l| l.split('\0').collect()).collect();
    let local: HashSet<&str> =
        rows.iter().filter(|r| r[0].starts_with("refs/heads/")).filter_map(|r| r.get(1).copied()).collect();
    let mut seen = HashSet::new();
    Ok(rows
        .iter()
        .filter_map(|r| {
            let [full, hash, symref, author, time] = r[..] else { return None };
            let is_local = full.starts_with("refs/heads/");
            if !symref.is_empty() || own.contains(full) || (!is_local && local.contains(hash)) || !seen.insert(hash) {
                return None;
            }
            let name = full.strip_prefix("refs/heads/").or_else(|| full.strip_prefix("refs/remotes/"))?;
            Some(Other { name: name.into(), full_ref: full.into(), author: author.into(), time: time.parse().unwrap_or(0) })
        })
        .collect())
}

/// The files changed from `base` to `tip`.
fn changed(ctx: &RepoCtx, base: &str, tip: &str) -> Result<HashSet<String>, String> {
    let out = ctx.run(&["diff", "--name-only", "--no-renames", "-z", base, tip])?;
    Ok(out.split('\0').filter(|p| !p.is_empty()).map(str::to_string).collect())
}

/// How `other` and HEAD overlap; none when they change different files.
fn overlap(ctx: &RepoCtx, other: &Other) -> Result<Option<Overlap>, String> {
    let Some(base) = ctx.try_run(&["merge-base", "HEAD", &other.full_ref]) else {
        return Ok(None); // No history in common.
    };
    let base = base.trim();
    let ours = changed(ctx, base, "HEAD")?;
    if ours.is_empty() {
        return Ok(None);
    }
    let shared = changed(ctx, base, &other.full_ref)?.intersection(&ours).count();
    if shared == 0 {
        return Ok(None);
    }
    Ok(Some(Overlap {
        branch: other.name.clone(),
        remote: other.full_ref.starts_with("refs/remotes/"),
        author: other.author.clone(),
        time: other.time,
        shared,
        conflicts: merge_trees(ctx, "HEAD", &other.full_ref, None)?.err().unwrap_or_default(),
    }))
}

/// Compare the checked-out branch with every other one.
pub fn scan(ctx: &RepoCtx) -> Result<Radar, String> {
    let branch = current_branch(ctx)?;
    let mut list = others(ctx, &branch)?;
    let left_out = list.len().saturating_sub(MAX_BRANCHES);
    list.truncate(MAX_BRANCHES);
    let next = AtomicUsize::new(0);
    let work = || {
        let mut found = Vec::new();
        while let Some(other) = list.get(next.fetch_add(1, Ordering::Relaxed)) {
            found.extend(overlap(ctx, other)?);
        }
        Ok::<_, String>(found)
    };
    let mut overlaps = std::thread::scope(|s| {
        let workers: Vec<_> = (0..AT_ONCE.min(list.len())).map(|_| s.spawn(work)).collect();
        workers
            .into_iter()
            .map(|w| w.join().unwrap_or_else(|_| Err("The comparison stopped.".into())))
            .collect::<Result<Vec<_>, String>>()
    })?
    .concat();
    overlaps.sort_by_key(|o| (o.conflicts.is_empty(), std::cmp::Reverse(o.time), o.branch.clone()));
    Ok(Radar { branch, compared: list.len(), left_out, overlaps })
}
