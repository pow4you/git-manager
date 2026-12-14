//! Acting on single commits and branches from the graph and the sidebar: new, renamed and
//! deleted branches, moving or copying a commit to another branch, revert, reset and
//! checking out a commit. Everything that moves a branch goes through the undo log.

use std::path::Path;

use serde::Serialize;

use crate::branches;
use crate::git;
use crate::reshape::{
    OperationState, current_branch, ensure_clean, ensure_idle, finish_step, rev, state, track,
};
use crate::resplit::pick;
use crate::undo::{self, RefChange};

/// `refs/heads/<name>`.
fn head_ref(name: &str) -> String {
    format!("refs/heads/{name}")
}

/// Whether commit `a` is an ancestor of (or equal to) `b`.
fn is_ancestor(repo: &Path, a: &str, b: &str) -> Result<bool, String> {
    let (code, _) = git::run_status(repo, &["merge-base", "--is-ancestor", a, b])?;
    Ok(code == 0)
}

/// A commit's subject line; empty if it cannot be read.
fn subject(repo: &Path, hash: &str) -> String {
    git::try_run(repo, &["log", "-1", "--format=%s", hash])
        .map(|s| s.trim().to_string())
        .unwrap_or_default()
}

/// A commit's parent hashes.
fn parents(repo: &Path, hash: &str) -> Result<Vec<String>, String> {
    let line = git::run(repo, &["rev-list", "--parents", "-n", "1", hash, "--"])?;
    Ok(line
        .split_whitespace()
        .skip(1)
        .map(str::to_string)
        .collect())
}

/// The full hash of the commit `what` names, or an error naming it.
fn commit_id(repo: &Path, what: &str) -> Result<String, String> {
    rev(repo, &format!("{what}^{{commit}}")).ok_or_else(|| format!("{what} is not a commit."))
}

// ----- branches -----

/// Why `name` cannot be used for a new branch, if it cannot. `except` is the branch being
/// renamed, which may keep its name.
pub fn branch_name_problem(repo: &Path, name: &str, except: Option<&str>) -> Option<String> {
    if name.is_empty() {
        return Some("Enter a name.".into());
    }
    if name != name.trim() || name.starts_with('-') {
        return Some("A branch name cannot start with \"-\" or a space.".into());
    }
    if git::try_run(repo, &["check-ref-format", &head_ref(name)]).is_none() || name == "HEAD" {
        return Some(
            "Not a valid branch name: no spaces, \"..\", \"~\", \"^\", \":\", \"?\", \"*\", \"[\", \"\\\", or a trailing \".\" or \".lock\"."
                .into(),
        );
    }
    if except == Some(name) {
        return None;
    }
    let existing = git::try_run(
        repo,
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
fn check_name(repo: &Path, name: &str, except: Option<&str>) -> Result<(), String> {
    match branch_name_problem(repo, name, except) {
        Some(p) => Err(p),
        None => Ok(()),
    }
}

/// `git branch <name> <start>`, or `git switch -c` when `switch` is set (uncommitted changes
/// come along, or git refuses if they would be overwritten).
pub fn create_branch(repo: &Path, name: &str, start: &str, switch: bool) -> Result<String, String> {
    ensure_idle(repo)?;
    check_name(repo, name, None)?;
    let tip = commit_id(repo, start)?;
    if switch {
        git::run(repo, &["switch", "-c", name, &tip])?;
    } else {
        git::run(repo, &["branch", name, &tip])?;
    }
    undo::record(
        repo,
        &format!("Create branch {name}"),
        vec![RefChange::branch(name, None, Some(tip))],
    )?;
    Ok(if switch {
        format!("Created {name} and switched to it.")
    } else {
        format!("Created {name}.")
    })
}

/// Rename a local branch, recorded in the undo log; refuses during a rebase or merge.
pub fn rename_branch(repo: &Path, old: &str, new: &str) -> Result<String, String> {
    ensure_idle(repo)?;
    check_name(repo, new, Some(old))?;
    if old == new {
        return Ok(format!("{old} keeps its name."));
    }
    let tip = rev(repo, &head_ref(old)).ok_or_else(|| format!("{old} is not a local branch."))?;
    git::run(repo, &["branch", "-m", old, new])?;
    undo::record(
        repo,
        &format!("Rename {old} to {new}"),
        vec![
            RefChange::branch(old, Some(tip.clone()), None),
            RefChange::branch(new, None, Some(tip)),
        ],
    )?;
    Ok(format!("Renamed {old} to {new}."))
}

/// Deletes a local branch, merged or not; the undo log keeps its commits reachable.
pub fn delete_branch(repo: &Path, name: &str) -> Result<String, String> {
    ensure_idle(repo)?;
    if current_branch(repo).ok().as_deref() == Some(name) {
        return Err(format!(
            "{name} is checked out. Switch to another branch first."
        ));
    }
    let tip = rev(repo, &head_ref(name)).ok_or_else(|| format!("{name} is not a local branch."))?;
    git::run(repo, &["branch", "-D", name])?;
    undo::record(
        repo,
        &format!("Delete branch {name}"),
        vec![RefChange::branch(name, Some(tip), None)],
    )?;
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
fn default_refs(repo: &Path) -> Vec<String> {
    let Ok(info) = branches::list(repo) else {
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
pub fn commit_context(repo: &Path, hash: &str) -> Result<CommitContext, String> {
    let ps = parents(repo, hash)?;
    let head = rev(repo, "HEAD");
    let on_head = match &head {
        Some(h) => is_ancestor(repo, hash, h)?,
        None => false,
    };
    let mut on_default = false;
    for r in default_refs(repo) {
        if is_ancestor(repo, hash, &r)? {
            on_default = true;
            break;
        }
    }
    Ok(CommitContext {
        branch: current_branch(repo).ok(),
        on_head,
        is_head: head.as_deref() == Some(hash),
        on_default,
        merge: ps.len() > 1,
        root: ps.is_empty(),
    })
}

/// The tip of a local branch, or an error naming it.
fn branch_tip(repo: &Path, name: &str) -> Result<String, String> {
    rev(repo, &head_ref(name)).ok_or_else(|| format!("{name} is not a local branch."))
}

/// Copy `hash` onto `onto` (see `resplit::pick`); conflicts become an error that names
/// `target`.
fn copy_onto(repo: &Path, hash: &str, onto: &str, target: &str) -> Result<String, String> {
    match pick(repo, hash, onto)? {
        Ok(c) => Ok(c),
        Err(files) => Err(format!(
            "\"{}\" does not apply cleanly on {target} (conflicts in {}). Switch to {target} and copy it there to resolve them in your IDE.",
            subject(repo, hash),
            files.join(", ")
        )),
    }
}

/// Copies the commit onto `target` and drops it from the checked-out branch, as one undoable
/// operation. Everything happens in memory first; refs only move once both sides worked.
pub fn move_commit(repo: &Path, hash: &str, target: &str) -> Result<String, String> {
    ensure_idle(repo)?;
    let branch = current_branch(repo)?;
    if target == branch {
        return Err(format!("The commit is already on {branch}."));
    }
    let hash = commit_id(repo, hash)?;
    let ctx = commit_context(repo, &hash)?;
    if !ctx.on_head {
        return Err(format!("Only commits of {branch} can be moved from it."));
    }
    if ctx.on_default {
        return Err("The commit is already on the default branch; copy it instead.".into());
    }
    if ctx.merge || ctx.root {
        return Err("Merge commits and the first commit cannot be moved.".into());
    }
    let target_tip = branch_tip(repo, target)?;
    if is_ancestor(repo, &hash, &target_tip)? {
        return Err(format!("{target} already has this commit."));
    }
    let head_before = rev(repo, "HEAD").ok_or("No commits yet.")?;
    let later = git::run(
        repo,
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

    let new_target = copy_onto(repo, &hash, &target_tip, target)?;
    let mut tip = parents(repo, &hash)?.remove(0);
    for c in &replay {
        tip = match pick(repo, c, &tip)? {
            Ok(n) => n,
            Err(files) => {
                return Err(format!(
                    "\"{}\" depends on the commit being moved (conflicts in {}). Move both, or use Reshape.",
                    subject(repo, c),
                    files.join(", ")
                ));
            }
        };
    }

    let label = format!("Move \"{}\" to {target}", subject(repo, &hash));
    // `reset --keep` refuses rather than overwrite uncommitted changes; nothing has moved yet.
    git::run(repo, &["reset", "--keep", &tip])?;
    git::run(
        repo,
        &[
            "update-ref",
            "-m",
            &format!("git-manager: {label}"),
            &head_ref(target),
            &new_target,
            &target_tip,
        ],
    )?;
    undo::record(
        repo,
        &label,
        vec![
            RefChange::branch(target, Some(target_tip), Some(new_target)),
            RefChange::branch(&branch, Some(head_before), Some(tip)),
        ],
    )?;
    Ok(format!("Moved the commit to {target}."))
}

/// Copies the commit onto `target`: in memory for another branch, with `git cherry-pick` (which
/// may stop for conflicts) when `target` is checked out.
pub fn copy_commit(repo: &Path, hash: &str, target: &str) -> Result<OperationState, String> {
    ensure_idle(repo)?;
    let hash = commit_id(repo, hash)?;
    if parents(repo, &hash)?.len() > 1 {
        return Err("Merge commits cannot be copied; merge the branch instead.".into());
    }
    let target_tip = branch_tip(repo, target)?;
    if is_ancestor(repo, &hash, &target_tip)? {
        return Err(format!("{target} already has this commit."));
    }
    let label = format!("Copy \"{}\" to {target}", subject(repo, &hash));
    if current_branch(repo).ok().as_deref() == Some(target) {
        track(repo, &label, target, &target_tip)?;
        let result = git::run_env(repo, &["cherry-pick", &hash], &[("GIT_EDITOR", "true")]);
        return finish_step(repo, result);
    }
    let new = copy_onto(repo, &hash, &target_tip, target)?;
    git::run(
        repo,
        &[
            "update-ref",
            "-m",
            &format!("git-manager: {label}"),
            &head_ref(target),
            &new,
            &target_tip,
        ],
    )?;
    undo::record(
        repo,
        &label,
        vec![RefChange::branch(target, Some(target_tip), Some(new))],
    )?;
    state(repo)
}

/// A new commit on the checked-out branch that undoes `hash` (merge commits against their
/// first parent). Conflicts stop like a merge and go to the operation bar.
pub fn revert_commit(repo: &Path, hash: &str) -> Result<OperationState, String> {
    ensure_idle(repo)?;
    ensure_clean(repo)?;
    let branch = current_branch(repo)?;
    let hash = commit_id(repo, hash)?;
    let before = rev(repo, "HEAD").ok_or("No commits yet.")?;
    track(
        repo,
        &format!("Revert \"{}\"", subject(repo, &hash)),
        &branch,
        &before,
    )?;
    let mut args = vec!["revert", "--no-edit"];
    if parents(repo, &hash)?.len() > 1 {
        args.extend(["-m", "1"]);
    }
    args.push(&hash);
    let result = git::run_env(repo, &args, &[("GIT_EDITOR", "true")]);
    finish_step(repo, result)
}

/// `git reset --soft|--mixed|--hard` of the checked-out branch to one of its own commits. Soft
/// keeps the commits' changes staged, mixed as uncommitted changes; hard drops them, and refuses
/// while tracked files have uncommitted changes, so Undo can bring everything back.
pub fn reset_to(repo: &Path, hash: &str, mode: &str) -> Result<String, String> {
    ensure_idle(repo)?;
    let flag = match mode {
        "soft" => "--soft",
        "mixed" => "--mixed",
        "hard" => "--hard",
        _ => return Err(format!("Unknown reset mode: {mode}")),
    };
    let branch = current_branch(repo)?;
    let hash = commit_id(repo, hash)?;
    let before = rev(repo, "HEAD").ok_or("No commits yet.")?;
    if before == hash {
        return Err(format!("{branch} is already at this commit."));
    }
    if !is_ancestor(repo, &hash, &before)? {
        return Err(format!("The commit is not part of {branch}."));
    }
    if mode == "hard"
        && !git::run(repo, &["status", "--porcelain", "--untracked-files=no"])?
            .trim()
            .is_empty()
    {
        return Err(
            "Commit or stash the uncommitted changes first: a hard reset would throw them away."
                .into(),
        );
    }
    let count = git::run(repo, &["rev-list", "--count", &format!("{hash}..{before}")])?
        .trim()
        .parse::<usize>()
        .unwrap_or(0);
    git::run(repo, &["reset", flag, "-q", &hash])?;
    let label = format!("Reset {branch} to {}", &hash[..7]);
    let change = RefChange::branch(&branch, Some(before), Some(hash));
    if mode == "hard" {
        undo::record(repo, &label, vec![change])?;
    } else {
        undo::record_reset(repo, &label, change)?;
    }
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
pub fn checkout_commit(repo: &Path, hash: &str) -> Result<String, String> {
    ensure_idle(repo)?;
    let hash = commit_id(repo, hash)?;
    git::run(repo, &["switch", "--detach", &hash])?;
    Ok(format!(
        "Checked out {} (detached HEAD). Create a branch to keep new commits.",
        &hash[..7]
    ))
}
