//! Acting on single commits and branches from the graph and the sidebar: new, renamed and
//! deleted branches, moving or copying a commit to another branch, revert, reset and
//! checking out a commit. Everything that moves a branch goes through the undo log.


use serde::Serialize;

use crate::core::repo_ctx::RepoCtx;
use crate::services::branches;
use crate::services::rewrite::reshape::{OperationState, finish_step, state, track};
use crate::core::repo_state::{current_branch, ensure_clean, ensure_idle};
use crate::services::rewrite::resplit::pick;
use crate::services::undo::{self, RefChange};

/// `refs/heads/<name>`.
fn head_ref(name: &str) -> String {
    format!("refs/heads/{name}")
}

/// A commit's parent hashes.
fn parents(ctx: &RepoCtx, hash: &str) -> Result<Vec<String>, String> {
    let line = ctx.run(&["rev-list", "--parents", "-n", "1", hash, "--"])?;
    Ok(line
        .split_whitespace()
        .skip(1)
        .map(str::to_string)
        .collect())
}

/// The full hash of the commit `what` names, or an error naming it.
fn commit_id(ctx: &RepoCtx, what: &str) -> Result<String, String> {
    ctx.rev(&format!("{what}^{{commit}}")).ok_or_else(|| format!("{what} is not a commit."))
}

// ----- branches -----

/// Why `name` cannot be used for a new branch, if it cannot. `except` is the branch being
/// renamed, which may keep its name.
pub fn branch_name_problem(ctx: &RepoCtx, name: &str, except: Option<&str>) -> Option<String> {
    if name.is_empty() {
        return Some("Enter a name.".into());
    }
    if name != name.trim() || name.starts_with('-') {
        return Some("A branch name cannot start with \"-\" or a space.".into());
    }
    if ctx.try_run(&["check-ref-format", &head_ref(name)]).is_none() || name == "HEAD" {
        return Some(
            "Not a valid branch name: no spaces, \"..\", \"~\", \"^\", \":\", \"?\", \"*\", \"[\", \"\\\", or a trailing \".\" or \".lock\"."
                .into(),
        );
    }
    if except == Some(name) {
        return None;
    }
    let existing = ctx.try_run(
        &["for-each-ref", "--format=%(refname:short)", "refs/heads"],
    )
    .unwrap_or_default();
    let lower = name.to_lowercase();
    for b in existing.lines().filter(|b| Some(*b) != except) {
        let other = b.to_lowercase();
        if b == name {
            return Some(format!("A branch named {name} already exists."));
        }
        if other == lower {
            // Loose refs are files; on Windows and macOS these would collide.
            return Some(format!("{b} already exists and differs only in case."));
        }
        if lower.starts_with(&format!("{other}/")) || other.starts_with(&format!("{lower}/")) {
            return Some(format!(
                "{b} exists; a branch cannot be both a name and a folder of names."
            ));
        }
    }
    None
}

/// [`branch_name_problem`] as a `Result`.
fn check_name(ctx: &RepoCtx, name: &str, except: Option<&str>) -> Result<(), String> {
    match branch_name_problem(ctx, name, except) {
        Some(p) => Err(p),
        None => Ok(()),
    }
}

/// `git branch <name> <start>`, or `git switch -c` when `switch` is set (uncommitted changes
/// come along, or git refuses if they would be overwritten).
pub fn create_branch(ctx: &RepoCtx, name: &str, start: &str, switch: bool) -> Result<String, String> {
    let _lane = ctx.write_lane();
    ensure_idle(ctx)?;
    check_name(ctx, name, None)?;
    let tip = commit_id(ctx, start)?;
    let intent = undo::intend(ctx, &format!("Create branch {name}"), &[RefChange::branch(name, None, Some(tip.clone()))])?;
    let made = if switch {
        ctx.run(&["switch", "-c", name, &tip])
    } else {
        ctx.run(&["branch", name, &tip])
    };
    let settled = intent.done();
    made?;
    settled?;
    Ok(if switch {
        format!("Created {name} and switched to it.")
    } else {
        format!("Created {name}.")
    })
}

/// Rename a local branch, recorded in the undo log; refuses during a rebase or merge.
pub fn rename_branch(ctx: &RepoCtx, old: &str, new: &str) -> Result<String, String> {
    let _lane = ctx.write_lane();
    ensure_idle(ctx)?;
    check_name(ctx, new, Some(old))?;
    if old == new {
        return Ok(format!("{old} keeps its name."));
    }
    let tip = ctx.rev(&head_ref(old)).ok_or_else(|| format!("{old} is not a local branch."))?;
    let intent = undo::intend(
        ctx,
        &format!("Rename {old} to {new}"),
        &[RefChange::branch(old, Some(tip.clone()), None), RefChange::branch(new, None, Some(tip))],
    )?;
    let renamed = ctx.run(&["branch", "-m", old, new]);
    let settled = intent.done();
    renamed?;
    settled?;
    Ok(format!("Renamed {old} to {new}."))
}

/// Deletes a local branch, merged or not; the undo log keeps its commits reachable.
pub fn delete_branch(ctx: &RepoCtx, name: &str) -> Result<String, String> {
    let _lane = ctx.write_lane();
    ensure_idle(ctx)?;
    if current_branch(ctx).ok().as_deref() == Some(name) {
        return Err(format!(
            "{name} is checked out. Switch to another branch first."
        ));
    }
    let tip = ctx.rev(&head_ref(name)).ok_or_else(|| format!("{name} is not a local branch."))?;
    // The backup ref that keeps its commits exists before the branch goes.
    let intent = undo::intend(ctx, &format!("Delete branch {name}"), &[RefChange::branch(name, Some(tip.clone()), None)])?;
    let deleted = ctx.run(&["branch", "-D", name]);
    let settled = intent.done();
    deleted?;
    settled?;
    // Listed in the Archive section until it is restored or ages out.
    let _ = crate::services::undo::archive::keep_branch(ctx, name, &tip, None);
    Ok(format!("Deleted {name}."))
}

// ----- commits -----

/// What the commit menu needs to know about a commit.
#[derive(Serialize, Debug)]
#[serde(rename_all = "camelCase")]
pub struct CommitContext {
    /// The checked-out branch, if any.
    pub branch: Option<String>,
    /// The commit is part of the checked-out branch's history.
    pub on_head: bool,
    /// The commit is HEAD.
    pub is_head: bool,
    /// The commit is already on the default branch (local or remote).
    pub on_default: bool,
    /// The commit has more than one parent.
    pub merge: bool,
    /// The commit has no parent.
    pub root: bool,
}

/// The default branch's local and remote-tracking refs, those that exist.
fn default_refs(ctx: &RepoCtx) -> Vec<String> {
    let Ok(info) = branches::list(ctx) else {
        return Vec::new();
    };
    let mut out = Vec::new();
    if let Some(b) = info.default_branch {
        out.push(head_ref(&b));
    }
    if let Some(r) = info.default_remote_branch {
        out.push(format!("refs/remotes/{r}"));
    }
    out
}

/// Where a commit sits relative to HEAD and the default branch, for the commit menu.
pub fn commit_context(ctx: &RepoCtx, hash: &str) -> Result<CommitContext, String> {
    let ps = parents(ctx, hash)?;
    let head = ctx.rev("HEAD");
    let on_head = match &head {
        Some(h) => ctx.is_ancestor(hash, h)?,
        None => false,
    };
    let mut on_default = false;
    for r in default_refs(ctx) {
        if ctx.is_ancestor(hash, &r)? {
            on_default = true;
            break;
        }
    }
    Ok(CommitContext {
        branch: current_branch(ctx).ok(),
        on_head,
        is_head: head.as_deref() == Some(hash),
        on_default,
        merge: ps.len() > 1,
        root: ps.is_empty(),
    })
}

/// Copy `hash` onto `onto` (see `resplit::pick`); conflicts become an error that names
/// `target`.
fn copy_onto(ctx: &RepoCtx, hash: &str, onto: &str, target: &str) -> Result<String, String> {
    match pick(ctx, hash, onto)? {
        Ok(c) => Ok(c),
        Err(files) => Err(format!(
            "\"{}\" conflicts on {target} in {}. Switch to {target} and copy it there to resolve them.",
            ctx.subject(hash),
            files.join(", ")
        )),
    }
}

/// Copies the commit onto `target` and drops it from the checked-out branch, as one undoable
/// operation. Everything happens in memory first; refs only move once both sides worked.
pub fn move_commit(ctx: &RepoCtx, hash: &str, target: &str) -> Result<String, String> {
    let _lane = ctx.write_lane();
    ensure_idle(ctx)?;
    let branch = current_branch(ctx)?;
    if target == branch {
        return Err(format!("The commit is already on {branch}."));
    }
    let hash = commit_id(ctx, hash)?;
    let about = commit_context(ctx, &hash)?;
    if !about.on_head {
        return Err(format!("Only commits of {branch} can be moved from it."));
    }
    if about.on_default {
        return Err("The commit is already on the default branch; copy it instead.".into());
    }
    if about.merge || about.root {
        return Err("Merge commits and the first commit cannot be moved.".into());
    }
    let target_tip = ctx.branch_tip(target)?;
    if ctx.is_ancestor(&hash, &target_tip)? {
        return Err(format!("{target} already has this commit."));
    }
    let head_before = ctx.rev("HEAD").ok_or("No commits yet.")?;
    let later = ctx.run(
        &[
            "rev-list",
            "--reverse",
            "--topo-order",
            "--parents",
            &format!("{hash}..HEAD"),
        ],
    )?;
    let mut replay = Vec::new();
    for line in later.lines() {
        let ids: Vec<&str> = line.split_whitespace().collect();
        if ids.len() > 2 {
            return Err("A merge commit follows it on this branch; use Reshape instead.".into());
        }
        if let Some(id) = ids.first() {
            replay.push(id.to_string());
        }
    }

    let new_target = copy_onto(ctx, &hash, &target_tip, target)?;
    let mut tip = parents(ctx, &hash)?.remove(0);
    for c in &replay {
        tip = match pick(ctx, c, &tip)? {
            Ok(n) => n,
            Err(files) => {
                return Err(format!(
                    "\"{}\" depends on the commit being moved (conflicts in {}). Move both, or use Reshape.",
                    ctx.subject(c),
                    files.join(", ")
                ));
            }
        };
    }

    let label = format!("Move \"{}\" to {target}", ctx.subject(&hash));
    // `reset --keep` refuses rather than overwrite uncommitted changes; nothing has moved yet.
    let moved = RefChange::branch(target, Some(target_tip), Some(new_target));
    let intent = undo::intend(ctx, &label, &[moved.clone(), RefChange::branch(&branch, Some(head_before), Some(tip.clone()))])?;
    let done = ctx.run(&["reset", "--keep", &tip]).and_then(|_| undo::apply(ctx, &label, std::slice::from_ref(&moved)));
    let settled = intent.done();
    done?;
    settled?;
    Ok(format!("Moved the commit to {target}."))
}

/// Copies the commit onto `target`: in memory for another branch, with `git cherry-pick` (which
/// may stop for conflicts) when `target` is checked out.
pub fn copy_commit(ctx: &RepoCtx, hash: &str, target: &str) -> Result<OperationState, String> {
    let _lane = ctx.write_lane();
    ensure_idle(ctx)?;
    let hash = commit_id(ctx, hash)?;
    if parents(ctx, &hash)?.len() > 1 {
        return Err("Merge commits cannot be copied; merge the branch instead.".into());
    }
    let target_tip = ctx.branch_tip(target)?;
    if ctx.is_ancestor(&hash, &target_tip)? {
        return Err(format!("{target} already has this commit."));
    }
    let label = format!("Copy \"{}\" to {target}", ctx.subject(&hash));
    if current_branch(ctx).ok().as_deref() == Some(target) {
        track(ctx, &label, target, &target_tip)?;
        let result = ctx.run_env(&["cherry-pick", &hash], &[("GIT_EDITOR", "true")]);
        return finish_step(ctx, result);
    }
    let new = copy_onto(ctx, &hash, &target_tip, target)?;
    undo::move_refs(ctx, &label, vec![RefChange::branch(target, Some(target_tip), Some(new))])?;
    state(ctx)
}

/// A new commit on the checked-out branch that undoes `hash` (merge commits against their
/// first parent). Conflicts stop like a merge and go to the operation bar.
pub fn revert_commit(ctx: &RepoCtx, hash: &str) -> Result<OperationState, String> {
    let _lane = ctx.write_lane();
    ensure_idle(ctx)?;
    ensure_clean(ctx)?;
    let branch = current_branch(ctx)?;
    let hash = commit_id(ctx, hash)?;
    let before = ctx.rev("HEAD").ok_or("No commits yet.")?;
    track(
        ctx,
        &format!("Revert \"{}\"", ctx.subject(&hash)),
        &branch,
        &before,
    )?;
    let mut args = vec!["revert", "--no-edit"];
    if parents(ctx, &hash)?.len() > 1 {
        args.extend(["-m", "1"]);
    }
    args.push(&hash);
    let result = ctx.run_env(&args, &[("GIT_EDITOR", "true")]);
    finish_step(ctx, result)
}

/// `git reset --soft|--mixed|--hard` of the checked-out branch to one of its own commits. Soft
/// keeps the commits' changes staged, mixed as uncommitted changes; hard drops them, and refuses
/// while tracked files have uncommitted changes, so Undo can bring everything back.
pub fn reset_to(ctx: &RepoCtx, hash: &str, mode: &str) -> Result<String, String> {
    let _lane = ctx.write_lane();
    ensure_idle(ctx)?;
    let flag = match mode {
        "soft" => "--soft",
        "mixed" => "--mixed",
        "hard" => "--hard",
        _ => return Err(format!("Unknown reset mode: {mode}")),
    };
    let branch = current_branch(ctx)?;
    let hash = commit_id(ctx, hash)?;
    let before = ctx.rev("HEAD").ok_or("No commits yet.")?;
    if before == hash {
        return Err(format!("{branch} is already at this commit."));
    }
    if !ctx.is_ancestor(&hash, &before)? {
        return Err(format!("The commit is not part of {branch}."));
    }
    if mode == "hard"
        && !ctx.run(&["status", "--porcelain", "--untracked-files=no"])?
            .trim()
            .is_empty()
    {
        return Err(
            "Commit or stash the uncommitted changes first: a hard reset would throw them away."
                .into(),
        );
    }
    let count = ctx.run(&["rev-list", "--count", &format!("{hash}..{before}")])?
        .trim()
        .parse::<usize>()
        .unwrap_or(0);
    let label = format!("Reset {branch} to {}", &hash[..7]);
    let change = [RefChange::branch(&branch, Some(before), Some(hash.clone()))];
    let intent = if mode == "hard" {
        undo::intend(ctx, &label, &change)?
    } else {
        undo::intend_mixed(ctx, &label, &change)?
    };
    let reset = ctx.run(&["reset", flag, "-q", &hash]);
    let settled = intent.done();
    reset?;
    settled?;
    let commits = if count == 1 { "commit" } else { "commits" };
    Ok(match mode {
        "soft" => format!("Reset {branch}: the changes of {count} {commits} are staged."),
        "hard" => format!("Reset {branch}: {count} {commits} removed (Undo brings them back)."),
        _ => format!(
            "Reset {branch}: {count} {} back as uncommitted changes.",
            if count == 1 {
                "commit is"
            } else {
                "commits are"
            }
        ),
    })
}

/// `git switch --detach`; git refuses if uncommitted changes would be overwritten.
pub fn checkout_commit(ctx: &RepoCtx, hash: &str) -> Result<String, String> {
    let _lane = ctx.write_lane();
    ensure_idle(ctx)?;
    let hash = commit_id(ctx, hash)?;
    ctx.run(&["switch", "--detach", &hash])?;
    Ok(format!(
        "Checked out {} (detached HEAD). Create a branch to keep new commits.",
        &hash[..7]
    ))
}
