//! Sync: pulling the current branch, updating it from the default branch, and stashes. Fetching
//! without a click is in [`autosync`], watching the open repository for changes made elsewhere in
//! [`watch`], and telling the window what is different in [`look`]. See `README.md`.
//!
//! Pull fetches, then fast-forwards; when the branch and its upstream have diverged the user
//! picks merge or rebase, which run in the work tree and may stop for conflicts (operation bar).
//! Every way the branch moves is recorded for Undo.

pub mod autosync;
pub mod look;
pub mod story;
pub mod watch;

use serde::{Deserialize, Serialize};

use crate::core::refs;
use crate::core::repo_ctx::RepoCtx;
use crate::core::saved::Read;
use crate::services::rewrite::receipt::{self, Receipt};
use crate::services::rewrite::precheck::{self, StepConflict};
use crate::services::rewrite::reshape::{finish_start, track_onto};
use crate::core::repo_state::{current_branch, ensure_clean, ensure_idle};
use crate::services::rewrite::in_memory::merge_trees;
use crate::services::undo::{self, RefChange, timeline};

/// How the checked-out branch relates to another branch (its upstream, or the default branch).
#[derive(Serialize, Debug)]
#[serde(rename_all = "camelCase")]
pub struct Divergence {
    /// The checked-out branch.
    pub branch: String,
    /// The other side, e.g. `origin/feature` or `origin/main`.
    pub other: String,
    /// Commits only on the current branch.
    pub ahead: usize,
    /// Commits only on the other side.
    pub behind: usize,
    /// Files a merge would conflict in, from `git merge-tree`; empty when it is clean.
    pub conflicts: Vec<String>,
}

/// A rebase moves only the checked-out branch, whatever `rebase.updateRefs` says: Undo records one
/// branch, and the receipt names the refs that stay (as Reshape does).
const KEEP_OTHER_REFS: &str = "rebase.updateRefs=false";

/// The commit a rebase puts the branch's own commits on; `None` for a merge, or when the branch
/// has no commits of its own and only moves forward.
fn rebased_onto(ctx: &RepoCtx, mode: &str, d: &Divergence, other_ref: &str) -> Option<String> {
    (mode == "rebase" && d.ahead > 0).then(|| ctx.commit_of(other_ref)).flatten()
}

/// How many commits only `a` has and only `b` has (`rev-list --left-right --count`).
fn counts(ctx: &RepoCtx, a: &str, b: &str) -> Result<(usize, usize), String> {
    let out = ctx.run(
        &["rev-list", "--left-right", "--count", &format!("{a}...{b}")],
    )?;
    let mut it = out.split_whitespace().map(|n| n.parse().unwrap_or(0));
    Ok((it.next().unwrap_or(0), it.next().unwrap_or(0)))
}

/// Compare HEAD with `other_ref` (shown as `other`): ahead, behind and, when both moved, the
/// files a merge would conflict in.
fn divergence(
    ctx: &RepoCtx,
    branch: &str,
    other: &str,
    other_ref: &str,
) -> Result<Divergence, String> {
    let (ahead, behind) = counts(ctx, "HEAD", other_ref)?;
    let conflicts = if ahead > 0 && behind > 0 {
        merge_trees(ctx, "HEAD", other_ref, None)?
            .err()
            .unwrap_or_default()
    } else {
        Vec::new()
    };
    Ok(Divergence {
        branch: branch.to_string(),
        other: other.to_string(),
        ahead,
        behind,
        conflicts,
    })
}

/// The upstream of `branch` (e.g. `origin/feature`), or an error saying there is none.
fn upstream(ctx: &RepoCtx, branch: &str) -> Result<String, String> {
    ctx.try_run(
        &[
            "rev-parse",
            "--abbrev-ref",
            "--symbolic-full-name",
            "@{upstream}",
        ],
    )
    .map(|s| s.trim().to_string())
    .filter(|s| !s.is_empty())
    .ok_or_else(|| format!("{branch} has no upstream branch yet. Push it first."))
}

/// Fetches the branch's remote and compares the branch with its upstream.
pub fn pull_check(ctx: &RepoCtx) -> Result<Divergence, String> {
    ensure_idle(ctx)?;
    let branch = current_branch(ctx)?;
    let up = upstream(ctx, &branch)?;
    let remote = ctx.try_run(
        &["config", "--get", &format!("branch.{branch}.remote")],
    )
    .map(|s| s.trim().to_string())
    .unwrap_or_else(|| "origin".into());
    if remote != "." {
        ctx.run(&["fetch", "--prune", &remote])?;
    }
    divergence(ctx, &branch, &up, "@{upstream}")
}

/// Pull a branch that is not checked out, without switching to it: fetch its remote, then move
/// the branch to its upstream when that is a fast-forward (`git fetch <remote>` and
/// `git update-ref`, the same as `git fetch <remote> <branch>:<branch>`). Nothing in the work tree
/// changes. Refuses the checked-out branch (use Pull), a branch checked out in another worktree,
/// and a branch that has its own commits (switch to it to merge or rebase). Recorded for Undo.
pub fn pull_branch(ctx: &RepoCtx, branch: &str) -> Result<String, String> {
    ensure_idle(ctx)?;
    if current_branch(ctx).ok().as_deref() == Some(branch) {
        return Err(format!("{branch} is checked out here. Use Pull."));
    }
    if let Some(w) = crate::services::worktrees::checked_out_elsewhere(ctx, branch) {
        return Err(format!(
            "{branch} is checked out in {}. Pull it there, so its files move too.",
            w.path
        ));
    }
    let up = ctx.try_run(
        &[
            "rev-parse",
            "--abbrev-ref",
            "--symbolic-full-name",
            &format!("{branch}@{{upstream}}"),
        ],
    )
    .map(|s| s.trim().to_string())
    .filter(|s| !s.is_empty())
    .ok_or_else(|| format!("{branch} has no upstream branch yet. Push it first."))?;
    let remote = ctx.try_run(
        &["config", "--get", &format!("branch.{branch}.remote")],
    )
    .map(|s| s.trim().to_string())
    .unwrap_or_else(|| "origin".into());
    if remote != "." {
        ctx.run(&["fetch", "--prune", &remote])?;
    }
    // The fetch may have taken long: look again before changing something.
    let _lane = ctx.write_lane();
    ensure_idle(ctx)?;
    let full = format!("refs/heads/{branch}");
    let before = ctx.rev(&full).ok_or_else(|| format!("There is no branch {branch}."))?;
    let after = ctx.rev(&format!("{branch}@{{upstream}}"))
        .ok_or_else(|| format!("{up} is gone from the remote."))?;
    let (ahead, behind) = counts(ctx, &full, &after)?;
    if behind == 0 {
        return Ok(format!("{branch} is up to date with {up}."));
    }
    if ahead > 0 {
        return Err(format!(
            "{branch} and {up} have diverged ({ahead} and {behind} commits). Switch to {branch} to merge or rebase."
        ));
    }
    // The old value makes git refuse if the branch moved since we looked.
    undo::move_refs(
        ctx,
        &format!("Pull {up} into {branch}"),
        vec![RefChange::branch(branch, Some(before), Some(after))],
    )?;
    Ok(format!(
        "Pulled {behind} {} from {up} into {branch}.",
        if behind == 1 { "commit" } else { "commits" }
    ))
}

/// `mode`: `ff` (only fast-forward), `merge` or `rebase`.
pub fn pull(ctx: &RepoCtx, mode: &str) -> Result<String, String> {
    let _lane = ctx.write_lane();
    ensure_idle(ctx)?;
    let branch = current_branch(ctx)?;
    let up = upstream(ctx, &branch)?;
    let d = divergence(ctx, &branch, &up, "@{upstream}")?;
    if d.behind == 0 {
        return Ok(format!("{branch} is up to date with {up}."));
    }
    let before = ctx.rev("HEAD").ok_or("No commits yet.")?;
    ctx.tell_part("files");
    let label = format!("Pull {up} into {branch}");
    if d.ahead == 0 {
        let after = ctx.rev("@{upstream}");
        let intent = undo::intend(ctx, &label, &[RefChange::branch(&branch, Some(before), after)])?;
        let merged = ctx.run(&["merge", "--ff-only", "-q", "@{upstream}"]);
        let settled = intent.done();
        merged?;
        settled?;
        return Ok(format!(
            "Pulled {} {} from {up}.",
            d.behind,
            if d.behind == 1 { "commit" } else { "commits" }
        ));
    }
    let args: &[&str] = match mode {
        "merge" => &["merge", "--no-edit", "@{upstream}"],
        "rebase" => &["-c", KEEP_OTHER_REFS, "rebase", "@{upstream}"],
        _ => {
            return Err(format!(
                "{branch} and {up} have diverged ({} and {} commits). Choose merge or rebase.",
                d.ahead, d.behind
            ));
        }
    };
    ensure_clean(ctx)?;
    track_onto(ctx, &label, &branch, &before, rebased_onto(ctx, mode, &d, "@{upstream}"))?;
    let state = finish_start(ctx, ctx.run_env(args, &[("GIT_EDITOR", "true")]))?;
    Ok(if state.conflicted.is_empty() {
        format!("Pulled {up} into {branch} ({mode}).")
    } else {
        String::new()
    })
}

/// The ref for `base` (`main` or `origin/main`).
fn base_ref(ctx: &RepoCtx, base: &str) -> Result<String, String> {
    for r in [format!("refs/remotes/{base}"), format!("refs/heads/{base}")] {
        if ctx.rev(&r).is_some() {
            return Ok(r);
        }
    }
    Err(format!("{base} is not a branch."))
}

/// Compare the checked-out branch with `base` (Update from).
pub fn update_check(ctx: &RepoCtx, base: &str) -> Result<Divergence, String> {
    let branch = current_branch(ctx)?;
    let r = base_ref(ctx, base)?;
    divergence(ctx, &branch, base, &r)
}

/// The commits only the checked-out branch has and only `base` has.
pub fn story(ctx: &RepoCtx, base: &str) -> Result<story::Story, String> {
    story::between(ctx, &base_ref(ctx, base)?)
}

/// What rebasing the checked-out branch onto `base` (`origin/main`, or its upstream) would rewrite.
pub fn rebase_receipt(ctx: &RepoCtx, base: &str) -> Result<Receipt, String> {
    receipt::rebase(ctx, &base_ref(ctx, base)?)
}

/// The first commit rebasing onto `base` would stop on, if any. One merge per commit.
pub fn check_rebase(ctx: &RepoCtx, base: &str) -> Result<Option<StepConflict>, String> {
    precheck::rebase(ctx, &base_ref(ctx, base)?)
}

/// Brings `base` into the checked-out branch: a merge commit, or a rebase onto it.
pub fn update_from(ctx: &RepoCtx, base: &str, mode: &str) -> Result<String, String> {
    let _lane = ctx.write_lane();
    ensure_idle(ctx)?;
    let branch = current_branch(ctx)?;
    let r = base_ref(ctx, base)?;
    let d = divergence(ctx, &branch, base, &r)?;
    if d.behind == 0 {
        return Ok(format!("{branch} already has everything from {base}."));
    }
    ensure_clean(ctx)?;
    let before = ctx.rev("HEAD").ok_or("No commits yet.")?;
    let label = format!("Update {branch} from {base}");
    track_onto(ctx, &label, &branch, &before, rebased_onto(ctx, mode, &d, &r))?;
    let message = format!("Merge {base} into {branch}");
    let args: Vec<&str> = match mode {
        "merge" => vec!["merge", "--no-ff", "--no-edit", "-m", &message, &r],
        "rebase" => vec!["-c", KEEP_OTHER_REFS, "rebase", &r],
        _ => return Err("Choose merge or rebase.".into()),
    };
    let state = finish_start(ctx, ctx.run_env(&args, &[("GIT_EDITOR", "true")]))?;
    Ok(if state.conflicted.is_empty() {
        format!("Updated {branch} from {base} ({mode}).")
    } else {
        String::new()
    })
}

// ----- stash -----

/// One entry of the stash list.
#[derive(Serialize, Deserialize, Debug, Clone, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct Stash {
    /// Commit id; stable while the list shifts, so every action names a stash by it.
    pub hash: String,
    /// `stash@{n}` right now.
    pub name: String,
    /// The message it was saved with.
    pub message: String,
    /// Branch it was made on.
    pub branch: Option<String>,
    /// When it was made, unix seconds.
    pub time: i64,
}

/// The stash list for the window (see [`stash_list`]).
pub const STASHES: Read<Vec<Stash>> = Read {
    domain: "stashes",
    basis: refs::fingerprint,
    ask: |ctx, same| same.map_or_else(|| stash_list(ctx), Ok),
};

/// The stash list, newest first; empty when there are no stashes.
pub fn stash_list(ctx: &RepoCtx) -> Result<Vec<Stash>, String> {
    let out = ctx.try_run(&["stash", "list", "--format=%H%x1f%gd%x1f%gs%x1f%ct"])
        .unwrap_or_default();
    Ok(out
        .lines()
        .filter_map(|line| {
            let f: Vec<&str> = line.split('\x1f').collect();
            if f.len() < 4 {
                return None;
            }
            // "On main: message" or "WIP on main: abc1234 subject"
            let subject = f[2];
            let (branch, message) = match subject.split_once(": ") {
                Some((head, rest)) => {
                    let b = head
                        .strip_prefix("WIP on ")
                        .or_else(|| head.strip_prefix("On "));
                    (b.map(str::to_string), rest.to_string())
                }
                None => (None, subject.to_string()),
            };
            Some(Stash {
                hash: f[0].to_string(),
                name: f[1].to_string(),
                message,
                branch,
                time: f[3].parse().unwrap_or(0),
            })
        })
        .collect())
}

/// The stash with this commit id, or an error asking to reload.
fn find(ctx: &RepoCtx, hash: &str) -> Result<Stash, String> {
    stash_list(ctx)?
        .into_iter()
        .find(|s| s.hash == hash)
        .ok_or_else(|| "That stash is gone; reload.".to_string())
}

/// Stashes the uncommitted changes (and untracked files if asked). Returns the new stash.
pub fn stash_save(ctx: &RepoCtx, message: &str, untracked: bool) -> Result<Stash, String> {
    let _lane = ctx.write_lane();
    ensure_idle(ctx)?;
    let status = ctx.run(
        &[
            "status",
            "--porcelain",
            if untracked {
                "--untracked-files=all"
            } else {
                "--untracked-files=no"
            },
        ],
    )?;
    if status.trim().is_empty() {
        return Err(if untracked {
            "There are no changes to stash.".into()
        } else {
            "There are no changes to tracked files to stash.".into()
        });
    }
    let mut args = vec!["stash", "push"];
    if untracked {
        args.push("--include-untracked");
    }
    let message = message.trim();
    if !message.is_empty() {
        args.extend(["-m", message]);
    }
    timeline::operation(ctx, "Stash changes", || ctx.run(&args))?;
    stash_list(ctx)?
        .into_iter()
        .next()
        .ok_or_else(|| "The stash was not created.".into())
}

/// Files with unresolved conflicts.
fn conflicted(ctx: &RepoCtx) -> Vec<String> {
    ctx.try_run(&["diff", "--name-only", "--diff-filter=U"])
        .map(|s| s.lines().map(str::to_string).collect())
        .unwrap_or_default()
}

/// Applies a stash; `pop` also drops it when it applied cleanly (git keeps it on conflicts).
pub fn stash_apply(ctx: &RepoCtx, hash: &str, pop: bool) -> Result<String, String> {
    let _lane = ctx.write_lane();
    ensure_idle(ctx)?;
    let s = find(ctx, hash)?;
    let verb = if pop { "pop" } else { "apply" };
    // A pop drops the stash: it goes to the Archive first, and leaves it if git keeps the stash.
    if pop {
        crate::services::undo::archive::keep_stash(ctx, &s.hash)?;
    }
    let label = format!("{} the stash \"{}\"", if pop { "Pop" } else { "Apply" }, s.message);
    let applied = timeline::operation(ctx, &label, || ctx.run(&["stash", verb, &s.name]));
    if pop && applied.is_err() {
        crate::services::undo::archive::unkeep_stash(ctx, &s.hash);
    }
    match applied {
        Ok(_) => Ok(if pop {
            format!("Restored \"{}\" and removed the stash.", s.message)
        } else {
            format!("Applied \"{}\"; the stash is kept.", s.message)
        }),
        Err(e) => {
            let files = conflicted(ctx);
            if files.is_empty() {
                return Err(e);
            }
            Ok(format!(
                "Applied \"{}\" with conflicts in {} {}. Resolve them in your IDE; the stash is kept.",
                s.message,
                files.len(),
                if files.len() == 1 { "file" } else { "files" }
            ))
        }
    }
}

/// Drop a stash; returns it so that it can be restored with [`stash_restore`].
pub fn stash_drop(ctx: &RepoCtx, hash: &str) -> Result<Stash, String> {
    let _lane = ctx.write_lane();
    let s = find(ctx, hash)?;
    // Kept in the Archive first, so the dropped stash can come back later too.
    crate::services::undo::archive::keep_stash(ctx, &s.hash)?;
    if let Err(e) = ctx.run(&["stash", "drop", "-q", &s.name]) {
        crate::services::undo::archive::unkeep_stash(ctx, &s.hash);
        return Err(e);
    }
    Ok(s)
}

/// Puts a dropped stash back on the list (its commit is still in the object store).
pub fn stash_restore(
    ctx: &RepoCtx,
    hash: &str,
    message: &str,
    branch: Option<&str>,
) -> Result<String, String> {
    let _lane = ctx.write_lane();
    let subject = match branch {
        Some(b) => format!("On {b}: {message}"),
        None => message.to_string(),
    };
    ctx.run(&["stash", "store", "-m", &subject, hash])?;
    crate::services::undo::forget_discard(ctx, hash);
    Ok(format!("Restored the stash \"{message}\"."))
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::checks::test_git::sh;
    use std::path::PathBuf;


    /// A remote with `main` and `feat`, and a clone that tracks both and has `main` checked out.
    fn setup(name: &str) -> (PathBuf, PathBuf) {
        let root =
            std::env::temp_dir().join(format!("git-manager-pull-{}-{name}", std::process::id()));
        let _ = std::fs::remove_dir_all(&root);
        let origin = root.join("origin");
        std::fs::create_dir_all(&origin).unwrap();
        sh(&origin, &["init", "-q", "-b", "main"]);
        sh(&origin, &["config", "user.name", "T"]);
        sh(&origin, &["config", "user.email", "t@example.com"]);
        sh(&origin, &["commit", "-q", "--allow-empty", "-m", "first"]);
        sh(&origin, &["branch", "feat"]);
        let app = root.join("app");
        sh(&root, &["clone", "-q", origin.to_str().unwrap(), "app"]);
        sh(&app, &["config", "user.name", "T"]);
        sh(&app, &["config", "user.email", "t@example.com"]);
        sh(&app, &["branch", "--track", "feat", "origin/feat"]);
        sh(&origin, &["switch", "-q", "feat"]);
        sh(&origin, &["commit", "-q", "--allow-empty", "-m", "two"]);
        sh(&origin, &["commit", "-q", "--allow-empty", "-m", "three"]);
        (origin, app)
    }

    #[test]
    fn pulls_a_branch_that_is_not_checked_out() {
        let (origin, app) = setup("ff");
        let ctx = RepoCtx::open(&app);
        let head = sh(&app, &["rev-parse", "HEAD"]);
        let msg = pull_branch(&ctx, "feat").unwrap();
        assert!(msg.contains("2 commits"), "{msg}");
        assert_eq!(
            sh(&app, &["rev-parse", "feat"]),
            sh(&origin, &["rev-parse", "feat"])
        );
        assert_eq!(sh(&app, &["rev-parse", "HEAD"]), head);
        assert_eq!(sh(&app, &["branch", "--show-current"]), "main");
        assert!(pull_branch(&ctx, "feat").unwrap().contains("up to date"));
        undo::undo_last(&ctx).unwrap();
        assert_eq!(sh(&app, &["rev-parse", "feat"]), head);
    }

    #[test]
    fn refuses_diverged_and_checked_out_branches() {
        let (_origin, app) = setup("refuse");
        let ctx = RepoCtx::open(&app);
        assert!(pull_branch(&ctx, "main").unwrap_err().contains("Use Pull"));
        sh(&app, &["switch", "-q", "feat"]);
        sh(&app, &["commit", "-q", "--allow-empty", "-m", "mine"]);
        sh(&app, &["switch", "-q", "main"]);
        let before = sh(&app, &["rev-parse", "feat"]);
        assert!(pull_branch(&ctx, "feat").unwrap_err().contains("diverged"));
        assert_eq!(sh(&app, &["rev-parse", "feat"]), before);
        sh(&app, &["branch", "solo"]);
        assert!(
            pull_branch(&ctx, "solo")
                .unwrap_err()
                .contains("no upstream")
        );
    }
}
