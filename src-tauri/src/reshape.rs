//! Reshape: rewrite the commits of the current branch (reorder, reword, squash, split, drop)
//! with `git rebase -i`, the state of an operation in progress, and the undo log.
//!
//! The rebase todo is written by the app and handed to git through `GIT_SEQUENCE_EDITOR`.
//! Rewording and squash messages are applied with `exec git commit --amend -F <file>` lines, so
//! git never opens an editor. Splitting uses `edit`: when the rebase stops there the commit is
//! reset (mixed) and the user commits its changes in parts from the Changes view.
//!
//! State lives in `<git dir>/git-manager/`: `pending.json` while an operation runs, and
//! `undo.json` with the branch tip before each finished operation. Each undo entry also keeps
//! a ref under `refs/git-manager/undo/` so the old commits are not garbage-collected.

use std::collections::HashSet;
use std::fs;
use std::path::{Path, PathBuf};

use serde::{Deserialize, Serialize};

use crate::{branches, git};

const MAX_UNDO: usize = 20;

#[derive(Serialize, Debug, Clone)]
#[serde(rename_all = "camelCase")]
pub struct PlanCommit {
    pub hash: String,
    pub subject: String,
    pub message: String,
    pub author: String,
    pub time: i64,
}

#[derive(Serialize, Debug)]
#[serde(rename_all = "camelCase")]
pub struct Plan {
    pub branch: String,
    /// Commit the reshaped commits sit on; it is not changed.
    pub base: String,
    pub base_subject: String,
    /// Oldest first, like a rebase todo.
    pub commits: Vec<PlanCommit>,
}

#[derive(Deserialize, Debug, Clone)]
#[serde(rename_all = "camelCase")]
pub struct Step {
    pub hash: String,
    /// `pick`, `reword`, `squash` (into the previous kept commit), `split` or `drop`.
    pub action: String,
    /// New message for `pick`/`reword`, or the combined message of a squash group's first commit.
    pub message: Option<String>,
}

#[derive(Serialize, Deserialize, Debug, Clone)]
#[serde(rename_all = "camelCase")]
pub struct SplitInfo {
    pub hash: String,
    pub subject: String,
    pub message: String,
}

#[derive(Serialize, Deserialize, Debug, Clone, Default)]
#[serde(rename_all = "camelCase")]
struct Pending {
    label: String,
    branch: String,
    before: String,
    /// Number of `done` entries when the last `edit` stop was handled.
    handled_stops: usize,
    split: Option<SplitInfo>,
}

#[derive(Serialize, Deserialize, Debug, Clone)]
#[serde(rename_all = "camelCase")]
struct UndoEntry {
    label: String,
    branch: String,
    before: String,
    after: String,
    time: i64,
    backup_ref: String,
}

#[derive(Serialize, Debug, Default)]
#[serde(rename_all = "camelCase")]
pub struct OperationState {
    /// `none`, `rebase`, `merge`, `cherry-pick` or `revert`.
    pub kind: String,
    /// Branch the operation runs on (HEAD is detached during a rebase).
    pub branch: Option<String>,
    pub conflicted: Vec<String>,
    /// Set while the user is committing a split commit in parts.
    pub split: Option<SplitInfo>,
    pub done: usize,
    pub total: usize,
    pub tracked_changes: usize,
    pub untracked: usize,
    /// Label of the operation "Undo" would revert on the current branch.
    pub undo: Option<String>,
}

fn now() -> i64 {
    std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map(|d| d.as_secs() as i64)
        .unwrap_or(0)
}

fn git_path(repo: &Path, name: &str) -> Result<PathBuf, String> {
    let p = PathBuf::from(git::run(repo, &["rev-parse", "--git-path", name])?.trim());
    Ok(if p.is_absolute() { p } else { repo.join(p) })
}

fn state_dir(repo: &Path) -> Result<PathBuf, String> {
    let dir = git_path(repo, "git-manager")?;
    fs::create_dir_all(&dir).map_err(|e| e.to_string())?;
    Ok(dir)
}

fn read_json<T: for<'de> Deserialize<'de>>(path: &Path) -> Option<T> {
    serde_json::from_str(&fs::read_to_string(path).ok()?).ok()
}

fn write_json<T: Serialize>(path: &Path, value: &T) -> Result<(), String> {
    let text = serde_json::to_string_pretty(value).map_err(|e| e.to_string())?;
    fs::write(path, text).map_err(|e| e.to_string())
}

fn load_pending(repo: &Path) -> Option<Pending> {
    read_json(&state_dir(repo).ok()?.join("pending.json"))
}

fn save_pending(repo: &Path, p: &Pending) -> Result<(), String> {
    write_json(&state_dir(repo)?.join("pending.json"), p)
}

fn clear_pending(repo: &Path) {
    if let Ok(dir) = state_dir(repo) {
        let _ = fs::remove_file(dir.join("pending.json"));
    }
}

fn load_undo(repo: &Path) -> Vec<UndoEntry> {
    state_dir(repo)
        .ok()
        .and_then(|d| read_json(&d.join("undo.json")))
        .unwrap_or_default()
}

fn save_undo(repo: &Path, entries: &[UndoEntry]) -> Result<(), String> {
    write_json(&state_dir(repo)?.join("undo.json"), &entries)
}

fn rev(repo: &Path, what: &str) -> Option<String> {
    git::try_run(repo, &["rev-parse", "--verify", "--quiet", what]).map(|s| s.trim().to_string())
}

pub fn current_branch(repo: &Path) -> Result<String, String> {
    git::try_run(repo, &["symbolic-ref", "--quiet", "--short", "HEAD"])
        .map(|s| s.trim().to_string())
        .ok_or_else(|| "HEAD is detached. Check out a branch first.".to_string())
}

fn kind_in_progress(repo: &Path) -> Result<&'static str, String> {
    let exists = |name: &str| git_path(repo, name).map(|p| p.exists());
    Ok(if exists("rebase-merge")? || exists("rebase-apply")? {
        "rebase"
    } else if exists("MERGE_HEAD")? {
        "merge"
    } else if exists("CHERRY_PICK_HEAD")? {
        "cherry-pick"
    } else if exists("REVERT_HEAD")? {
        "revert"
    } else {
        "none"
    })
}

fn ensure_idle(repo: &Path) -> Result<(), String> {
    match kind_in_progress(repo)? {
        "none" => Ok(()),
        k => Err(format!("A {k} is in progress. Continue or abort it first.")),
    }
}

fn ensure_clean(repo: &Path) -> Result<(), String> {
    let out = git::run(repo, &["status", "--porcelain", "--untracked-files=no"])?;
    if out.trim().is_empty() {
        Ok(())
    } else {
        Err("You have uncommitted changes. Commit them first (or stash them in WebStorm).".into())
    }
}

pub fn load_plan(repo: &Path, base: Option<&str>) -> Result<Plan, String> {
    ensure_idle(repo)?;
    let branch = current_branch(repo)?;
    let base = match base {
        Some(b) => b.to_string(),
        None => {
            let info = branches::list(repo)?;
            if info.default_branch.as_deref() == Some(branch.as_str()) {
                return Err(format!(
                    "You are on {branch}. Select the oldest commit to change in History and use \"Reshape from here\"."
                ));
            }
            let target = info
                .default_remote_branch
                .map(|b| format!("refs/remotes/{b}"))
                .or(info.default_branch.map(|b| format!("refs/heads/{b}")))
                .ok_or(
                    "No default branch to compare with. Use \"Reshape from here\" on a commit.",
                )?;
            git::run(repo, &["merge-base", "HEAD", &target])
                .map_err(|_| format!("{branch} has no common history with {target}"))?
                .trim()
                .to_string()
        }
    };
    let base = rev(repo, &format!("{base}^{{commit}}"))
        .ok_or("That is the first commit of the repository; it cannot be reshaped.")?;
    if git::run(repo, &["merge-base", "--is-ancestor", &base, "HEAD"]).is_err() {
        return Err(format!("The selected commit is not part of {branch}."));
    }
    let range = format!("{base}..HEAD");
    if !git::run(repo, &["rev-list", "--merges", &range])?
        .trim()
        .is_empty()
    {
        return Err(
            "These commits include merge commits. Reshaping across merges is not supported.".into(),
        );
    }
    let out = git::run(
        repo,
        &[
            "log",
            "--reverse",
            "--format=%H%x1f%an%x1f%at%x1f%B%x1e",
            &range,
        ],
    )?;
    let commits: Vec<PlanCommit> = git::records(&out, '\x1e')
        .filter_map(|rec| {
            let f: Vec<&str> = rec.splitn(4, '\x1f').collect();
            (f.len() == 4).then(|| {
                let message = f[3].trim_end().to_string();
                PlanCommit {
                    hash: f[0].to_string(),
                    subject: message.lines().next().unwrap_or("").to_string(),
                    message,
                    author: f[1].to_string(),
                    time: f[2].parse().unwrap_or(0),
                }
            })
        })
        .collect();
    if commits.is_empty() {
        return Err(format!("{branch} has no commits of its own to reshape."));
    }
    let base_subject = git::run(repo, &["log", "-1", "--format=%s", &base])?
        .trim()
        .to_string();
    Ok(Plan {
        branch,
        base,
        base_subject,
        commits,
    })
}

fn quote(path: &Path) -> Result<String, String> {
    let s = path.to_string_lossy().replace('\\', "/");
    if s.contains('\'') {
        return Err(
            "The repository path contains a quote character, which reshaping does not support."
                .into(),
        );
    }
    Ok(format!("'{s}'"))
}

/// Turn the steps into a rebase todo; message files are written into `dir`.
pub fn build_todo(steps: &[Step], dir: &Path) -> Result<String, String> {
    let mut lines = Vec::new();
    let mut leader: Option<&str> = None; // action of the last kept commit
    let mut group_message: Option<String> = None;
    let mut files = 0;
    let mut flush = |lines: &mut Vec<String>, msg: &mut Option<String>| -> Result<(), String> {
        if let Some(m) = msg.take() {
            files += 1;
            let path = dir.join(format!("msg-{files}.txt"));
            fs::write(&path, m).map_err(|e| e.to_string())?;
            lines.push(format!(
                "exec git commit --amend --allow-empty --quiet --cleanup=strip -F {}",
                quote(&path)?
            ));
        }
        Ok(())
    };
    for step in steps {
        match step.action.as_str() {
            "drop" => lines.push(format!("drop {}", step.hash)),
            "squash" => match leader {
                None => {
                    return Err(
                        "The first commit cannot be squashed; there is nothing before it.".into(),
                    );
                }
                Some("split") => {
                    return Err(
                        "A commit cannot be squashed into a commit that is being split.".into(),
                    );
                }
                Some(_) => lines.push(format!("fixup {}", step.hash)),
            },
            action @ ("pick" | "reword" | "split") => {
                flush(&mut lines, &mut group_message)?;
                if action == "split" {
                    lines.push(format!("edit {}", step.hash));
                } else {
                    lines.push(format!("pick {}", step.hash));
                    group_message = step.message.clone().filter(|m| !m.trim().is_empty());
                }
                leader = Some(action);
            }
            other => return Err(format!("Unknown action {other}")),
        }
    }
    flush(&mut lines, &mut group_message)?;
    Ok(lines.join("\n") + "\n")
}

pub fn apply(
    repo: &Path,
    branch: &str,
    base: &str,
    steps: &[Step],
    label: &str,
) -> Result<OperationState, String> {
    ensure_idle(repo)?;
    if current_branch(repo)? != branch {
        return Err(format!("{branch} is no longer checked out."));
    }
    ensure_clean(repo)?;
    let range = format!("{base}..HEAD");
    let actual: Vec<String> = git::run(repo, &["rev-list", "--reverse", &range])?
        .lines()
        .map(str::to_string)
        .collect();
    let given: Vec<&str> = steps.iter().map(|s| s.hash.as_str()).collect();
    let unique: HashSet<&str> = given.iter().copied().collect();
    if unique.len() != given.len()
        || given.len() != actual.len()
        || !actual.iter().all(|h| unique.contains(h.as_str()))
    {
        return Err("The branch changed since the plan was loaded. Reload and try again.".into());
    }
    let unchanged = steps.iter().zip(&actual).all(|(s, h)| {
        &s.hash == h
            && s.action == "pick"
            && s.message.as_deref().is_none_or(|m| m.trim().is_empty())
    });
    if unchanged {
        return Err("Nothing to change.".into());
    }

    let dir = state_dir(repo)?.join("reshape");
    let _ = fs::remove_dir_all(&dir);
    fs::create_dir_all(&dir).map_err(|e| e.to_string())?;
    let todo = build_todo(steps, &dir)?;
    let todo_path = dir.join("todo.txt");
    fs::write(&todo_path, todo).map_err(|e| e.to_string())?;

    let before = rev(repo, "HEAD").ok_or("No HEAD commit")?;
    save_pending(
        repo,
        &Pending {
            label: label.to_string(),
            branch: branch.to_string(),
            before,
            handled_stops: 0,
            split: None,
        },
    )?;
    let editor = format!("cp {}", quote(&todo_path)?);
    let result = git::run_env(
        repo,
        &[
            "-c",
            "rebase.autoStash=false",
            "-c",
            "rebase.updateRefs=false",
            "-c",
            "rebase.missingCommitsCheck=ignore",
            "-c",
            "rebase.abbreviateCommands=false",
            "rebase",
            "-i",
            "--no-autosquash",
            base,
        ],
        &[
            ("GIT_SEQUENCE_EDITOR", editor.as_str()),
            ("GIT_EDITOR", "true"),
        ],
    );
    finish_step(repo, result)
}

/// After git returns from a rebase step: handle a split stop, or report the failure.
fn finish_step(repo: &Path, result: Result<String, String>) -> Result<OperationState, String> {
    let in_progress = kind_in_progress(repo)? != "none";
    if let Err(e) = &result
        && !in_progress
    {
        // Drops the pending record (the branch did not move) before reporting.
        state(repo)?;
        return Err(e.clone());
    }
    if in_progress {
        handle_edit_stop(repo)?;
    }
    state(repo)
}

fn todo_lines(path: &Path) -> Vec<String> {
    fs::read_to_string(path)
        .unwrap_or_default()
        .lines()
        .map(str::trim)
        .filter(|l| !l.is_empty() && !l.starts_with('#'))
        .map(str::to_string)
        .collect()
}

fn conflicted(repo: &Path) -> Vec<String> {
    git::try_run(repo, &["diff", "--name-only", "--diff-filter=U"])
        .map(|s| s.lines().map(str::to_string).collect())
        .unwrap_or_default()
}

/// When the rebase has just stopped at one of our `edit` lines, undo that commit (keeping its
/// changes in the work tree) so it can be committed again in parts.
fn handle_edit_stop(repo: &Path) -> Result<(), String> {
    let Some(mut pending) = load_pending(repo) else {
        return Ok(());
    };
    if !conflicted(repo).is_empty() {
        return Ok(());
    }
    let done = todo_lines(&git_path(repo, "rebase-merge/done")?);
    let Some(last) = done.last() else {
        return Ok(());
    };
    if done.len() == pending.handled_stops || !last.starts_with("edit ") {
        return Ok(());
    }
    let hash = last.split_whitespace().nth(1).unwrap_or_default();
    let full = rev(repo, hash).unwrap_or_else(|| hash.to_string());
    let message = git::run(repo, &["log", "-1", "--format=%B", &full])?
        .trim_end()
        .to_string();
    git::run(repo, &["reset", "-q", "--mixed", "HEAD~1"])?;
    pending.split = Some(SplitInfo {
        hash: full,
        subject: message.lines().next().unwrap_or("").to_string(),
        message,
    });
    pending.handled_stops = done.len();
    save_pending(repo, &pending)
}

/// Record a finished operation in the undo log, or drop the pending record if it was aborted.
fn finalize_pending(repo: &Path) -> Result<(), String> {
    let Some(p) = load_pending(repo) else {
        return Ok(());
    };
    let tip = rev(repo, &format!("refs/heads/{}", p.branch));
    clear_pending(repo);
    let Some(after) = tip.filter(|t| t != &p.before) else {
        return Ok(());
    };
    let time = now();
    let backup_ref = format!(
        "refs/git-manager/undo/{time}-{}",
        &p.before[..p.before.len().min(12)]
    );
    git::run(repo, &["update-ref", &backup_ref, &p.before])?;
    let mut log = load_undo(repo);
    log.push(UndoEntry {
        label: p.label,
        branch: p.branch,
        before: p.before,
        after,
        time,
        backup_ref,
    });
    while log.len() > MAX_UNDO {
        let old = log.remove(0);
        let _ = git::run(repo, &["update-ref", "-d", &old.backup_ref]);
    }
    save_undo(repo, &log)
}

pub fn state(repo: &Path) -> Result<OperationState, String> {
    let kind = kind_in_progress(repo)?;
    if kind == "none" {
        finalize_pending(repo)?;
    }
    let mut s = OperationState {
        kind: kind.into(),
        conflicted: conflicted(repo),
        ..Default::default()
    };
    let status = git::run(repo, &["status", "--porcelain"])?;
    for line in status.lines() {
        if line.starts_with("??") {
            s.untracked += 1;
        } else if !line.trim().is_empty() {
            s.tracked_changes += 1;
        }
    }
    if kind == "rebase" {
        let done = todo_lines(&git_path(repo, "rebase-merge/done")?);
        let todo = todo_lines(&git_path(repo, "rebase-merge/git-rebase-todo")?);
        let is_commit = |l: &&String| !l.starts_with("exec ");
        s.done = done.iter().filter(is_commit).count();
        s.total = s.done + todo.iter().filter(is_commit).count();
        s.branch = fs::read_to_string(git_path(repo, "rebase-merge/head-name")?)
            .ok()
            .map(|h| h.trim().trim_start_matches("refs/heads/").to_string());
        s.split = load_pending(repo).and_then(|p| p.split);
    } else {
        s.branch = current_branch(repo).ok();
    }
    if kind == "none"
        && let Some(branch) = &s.branch
    {
        let tip = rev(repo, "HEAD");
        s.undo = load_undo(repo)
            .into_iter()
            .rev()
            .find(|e| &e.branch == branch)
            .filter(|e| Some(&e.after) == tip.as_ref())
            .map(|e| e.label);
    }
    Ok(s)
}

pub fn continue_op(repo: &Path) -> Result<OperationState, String> {
    let kind = kind_in_progress(repo)?;
    let args: &[&str] = match kind {
        "rebase" => {
            if let Some(p) = load_pending(repo).filter(|p| p.split.is_some()) {
                let s = state(repo)?;
                if s.tracked_changes > 0 {
                    return Err(format!(
                        "Commit the remaining changes of \"{}\" before continuing.",
                        p.split.map(|x| x.subject).unwrap_or_default()
                    ));
                }
            }
            &["rebase", "--continue"]
        }
        "merge" => &["commit", "--no-edit"],
        "cherry-pick" => &["cherry-pick", "--continue"],
        "revert" => &["revert", "--continue"],
        _ => return state(repo),
    };
    if !conflicted(repo).is_empty() {
        return Err("Some files still have conflicts. Resolve them in WebStorm and tick them in Changes first.".into());
    }
    if let Some(mut p) = load_pending(repo) {
        p.split = None;
        save_pending(repo, &p)?;
    }
    let result = git::run_env(repo, args, &[("GIT_EDITOR", "true")]);
    finish_step(repo, result)
}

pub fn abort_op(repo: &Path) -> Result<OperationState, String> {
    let args: &[&str] = match kind_in_progress(repo)? {
        "rebase" => &["rebase", "--abort"],
        "merge" => &["merge", "--abort"],
        "cherry-pick" => &["cherry-pick", "--abort"],
        "revert" => &["revert", "--abort"],
        _ => return state(repo),
    };
    git::run(repo, args)?;
    state(repo)
}

/// Put the current branch back where it was before the last finished operation.
pub fn undo_last(repo: &Path) -> Result<String, String> {
    ensure_idle(repo)?;
    let branch = current_branch(repo)?;
    let mut log = load_undo(repo);
    let idx = log
        .iter()
        .rposition(|e| e.branch == branch)
        .ok_or("Nothing to undo on this branch.")?;
    let entry = log[idx].clone();
    if rev(repo, "HEAD").as_deref() != Some(entry.after.as_str()) {
        return Err(format!(
            "{branch} has changed since \"{}\"; undoing now would lose those changes.",
            entry.label
        ));
    }
    // --keep refuses instead of overwriting uncommitted changes.
    git::run(repo, &["reset", "--keep", &entry.before])?;
    log.remove(idx);
    let _ = git::run(repo, &["update-ref", "-d", &entry.backup_ref]);
    save_undo(repo, &log)?;
    Ok(format!("Undid \"{}\"", entry.label))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn step(hash: &str, action: &str, message: Option<&str>) -> Step {
        Step {
            hash: hash.into(),
            action: action.into(),
            message: message.map(str::to_string),
        }
    }

    #[test]
    fn todo_for_reorder_squash_reword_split_drop() {
        let dir = std::env::temp_dir().join(format!("git-manager-todo-{}", std::process::id()));
        fs::create_dir_all(&dir).unwrap();
        let todo = build_todo(
            &[
                step("c", "pick", None),
                step("a", "reword", Some("A better")),
                step("d", "squash", None),
                step("b", "split", None),
                step("e", "drop", None),
            ],
            &dir,
        )
        .unwrap();
        let lines: Vec<&str> = todo.lines().collect();
        assert_eq!(lines[0], "pick c");
        assert_eq!(lines[1], "pick a");
        assert_eq!(lines[2], "fixup d");
        assert!(
            lines[3].starts_with("exec git commit --amend") && lines[3].ends_with("msg-1.txt'")
        );
        assert_eq!(lines[4], "edit b");
        assert_eq!(lines[5], "drop e");
        assert_eq!(
            fs::read_to_string(dir.join("msg-1.txt")).unwrap(),
            "A better"
        );
        let _ = fs::remove_dir_all(&dir);
    }

    #[test]
    fn invalid_squashes_are_refused() {
        let dir = std::env::temp_dir();
        assert!(build_todo(&[step("a", "squash", None)], &dir).is_err());
        assert!(build_todo(&[step("a", "split", None), step("b", "squash", None)], &dir).is_err());
        assert!(build_todo(&[step("a", "drop", None), step("b", "squash", None)], &dir).is_err());
    }
}
