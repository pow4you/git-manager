//! Reshape: rewrite the commits of the current branch (reorder, reword, squash, split, drop)
//! with `git rebase -i`, the state of an operation in progress, and the undo log.
//!
//! The rebase todo is written by the app and handed to git through `GIT_SEQUENCE_EDITOR`.
//! Rewording and squash messages are applied with `exec git commit --amend -F <file>` lines, so
//! git never opens an editor. Splitting uses `edit`: when the rebase stops there the commit is
//! reset (mixed) and the user commits its changes in parts from the Changes view.
//!
//! State lives in `<git dir>/git-manager/`: `pending.json` while an operation runs (a reshape,
//! or a merge started from the app). When it finishes, the branch change goes to the undo log
//! (see `undo.rs`).

use std::collections::HashSet;
use std::fs;
use std::path::Path;

use serde::{Deserialize, Serialize};

use crate::core::repo_ctx::RepoCtx;
use crate::core::repo_state::{
    current_branch, ensure_clean, ensure_idle, git_path, kind_in_progress, read_json, write_json,
};
use crate::services::undo::{self, NewTip, RefChange, Rewrite, timeline};
use crate::core::git;
use crate::core::saved::{self, Read};
use crate::services::branches;
use crate::services::rewrite::recordings::{self, Resolved};

/// A commit on the Reshape board.
#[derive(Serialize, Debug, Clone)]
#[serde(rename_all = "camelCase")]
pub struct PlanCommit {
    /// The full hash.
    pub hash: String,
    /// The subject line.
    pub subject: String,
    /// The full message.
    pub message: String,
    /// The author's name.
    pub author: String,
    /// Author date, unix seconds.
    pub time: i64,
}

/// Another branch to reshape on.
#[derive(Serialize, Debug, Clone, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct Elsewhere {
    /// The local branch.
    pub name: String,
    /// Whether the checked-out branch has all of it already.
    pub merged: bool,
}

/// What the Reshape board shows: the branch's commits since a base.
#[derive(Serialize, Debug)]
#[serde(rename_all = "camelCase")]
pub struct Plan {
    /// The checked-out branch.
    pub branch: String,
    /// Commit the reshaped commits sit on; it is not changed.
    pub base: String,
    /// The subject of the base commit.
    pub base_subject: String,
    /// Oldest first, like a rebase todo. Empty when nothing after the base can be changed.
    pub commits: Vec<PlanCommit>,
    /// The hashes of those that are on a remote.
    pub pushed: Vec<String>,
    /// Why there are no earlier commits to show: the base is a `merge` or the `first` commit.
    pub stops: Option<&'static str>,
    /// Why the commit asked for is not here: it is before a `merge`, the `first` one, or on an
    /// `otherBranch`.
    pub missing: Option<&'static str>,
    /// Where to go instead, when it is not here or there is nothing to change.
    pub branches: Vec<Elsewhere>,
}

/// What to do with one commit, as the Reshape board left it.
#[derive(Deserialize, Debug, Clone)]
#[serde(rename_all = "camelCase")]
pub struct Step {
    /// The commit.
    pub hash: String,
    /// `pick`, `reword`, `squash` (into the previous kept commit), `split` or `drop`.
    pub action: String,
    /// New message for `pick`/`reword`, or the combined message of a squash group's first commit.
    pub message: Option<String>,
}

/// The commit being committed again in parts during a split.
#[derive(Serialize, Deserialize, Debug, Clone)]
#[serde(rename_all = "camelCase")]
pub struct SplitInfo {
    /// Its hash.
    pub hash: String,
    /// Its subject line.
    pub subject: String,
    /// Its full message, offered for the parts.
    pub message: String,
}

/// An operation git runs in the work tree that may stop, saved in `pending.json` until it
/// finishes so that it can be recorded for Undo.
#[derive(Serialize, Deserialize, Debug, Clone, Default)]
#[serde(rename_all = "camelCase")]
struct Pending {
    /// The undo label.
    label: String,
    /// The branch it runs on.
    branch: String,
    /// The branch tip before.
    before: String,
    /// For a rebase: the commit the branch's own commits go on top of.
    #[serde(default)]
    onto: Option<String>,
    /// Number of `done` entries when the last `edit` stop was handled.
    handled_stops: usize,
    /// Set while a split commit is being committed in parts.
    split: Option<SplitInfo>,
}

/// The operation in progress, for the operation bar.
#[derive(Serialize, Deserialize, Debug, Default)]
#[serde(rename_all = "camelCase")]
pub struct OperationState {
    /// `none`, `rebase`, `merge`, `cherry-pick` or `revert`.
    pub kind: String,
    /// Branch the operation runs on (HEAD is detached during a rebase).
    pub branch: Option<String>,
    /// Files with unresolved conflicts.
    pub conflicted: Vec<String>,
    /// Files of this step that git resolved as it was done before (see
    /// [`crate::services::rewrite::recordings`]). They stay here once they are ticked.
    #[serde(default)]
    pub recorded: Vec<Resolved>,
    /// Set while the user is committing a split commit in parts.
    pub split: Option<SplitInfo>,
    /// Rebase steps done.
    pub done: usize,
    /// Rebase steps in all.
    pub total: usize,
    /// Tracked files with uncommitted changes.
    pub tracked_changes: usize,
    /// Untracked files.
    pub untracked: usize,
    /// Label of the operation "Undo" would revert on the current branch.
    pub undo: Option<String>,
    /// Label of the undone operation "Redo" would apply again.
    #[serde(default)]
    pub redo: Option<String>,
    /// The id of the newest operation when it rewrote commits, so there are patches to compare
    /// (see [`crate::services::rewrite::patches`]).
    #[serde(default)]
    pub rewrote: Option<String>,
}

/// The operation in progress for the window (see [`state`]).
pub const OPERATION: Read<OperationState> = Read {
    domain: "operation",
    basis: saved::no_basis,
    ask: |ctx, _| state(ctx),
};

/// The pending operation, if one is saved.
fn load_pending(ctx: &RepoCtx) -> Option<Pending> {
    read_json(&ctx.state_dir().ok()?.join("pending.json"))
}

/// Save the pending operation.
fn save_pending(ctx: &RepoCtx, p: &Pending) -> Result<(), String> {
    write_json(&ctx.state_dir()?.join("pending.json"), p)
}

/// Forget the pending operation.
fn clear_pending(ctx: &RepoCtx) {
    if let Ok(dir) = ctx.state_dir() {
        let _ = fs::remove_file(dir.join("pending.json"));
    }
}

/// Track an operation on `branch` that git runs in the work tree (it may stop for conflicts);
/// once it finishes, the branch change is recorded for Undo.
pub(crate) fn track(ctx: &RepoCtx, label: &str, branch: &str, before: &str) -> Result<(), String> {
    track_onto(ctx, label, branch, before, None)
}

/// [`track`] for a rebase that puts the branch's own commits on top of `onto`: once it finishes,
/// the old and the new ones can be compared.
pub(crate) fn track_onto(
    ctx: &RepoCtx,
    label: &str,
    branch: &str,
    before: &str,
    onto: Option<String>,
) -> Result<(), String> {
    timeline::before(ctx);
    save_pending(
        ctx,
        &Pending {
            label: label.to_string(),
            branch: branch.to_string(),
            before: before.to_string(),
            onto,
            ..Default::default()
        },
    )
}

/// How many commits the board shows of a default branch with nothing new on it.
const RECENT: usize = 5;
/// The most branches offered instead.
const BRANCHES: usize = 5;

/// The commit that commits up to `tip` can be reshaped on, at most: the nearest merge, else the
/// first commit. After it history is one line.
fn floor(ctx: &RepoCtx, tip: &str) -> Result<String, String> {
    let merge = ctx.run(&["rev-list", "--first-parent", "--min-parents=2", "-n", "1", tip])?;
    if !merge.trim().is_empty() {
        return Ok(merge.trim().to_string());
    }
    let first = ctx.run(&["rev-list", "--first-parent", "--max-parents=0", tip])?;
    Ok(first.lines().last().unwrap_or(tip).trim().to_string())
}

/// The commit `n` before `at`, not going past `floor`.
fn before(ctx: &RepoCtx, at: &str, n: usize, floor: &str) -> Result<String, String> {
    let line = ctx.run(&["rev-list", "--first-parent", "-n", &(n + 1).to_string(), at, "--not", floor])?;
    // Without the floor itself: fewer than asked for means it was reached.
    Ok(line.lines().nth(n).unwrap_or(floor).to_string())
}

/// Where the branch's own commits start: where it left the default branch, or what is not on the
/// upstream of the default branch yet, else its last few.
fn own_base(ctx: &RepoCtx, branch: &str, floor: &str) -> Result<String, String> {
    let info = branches::list(ctx)?;
    let on_default = info.default_branch.as_deref() == Some(branch);
    let target = if on_default {
        Some("@{upstream}".to_string())
    } else {
        (info.default_remote_branch.map(|b| format!("refs/remotes/{b}")))
            .or(info.default_branch.map(|b| format!("refs/heads/{b}")))
    };
    let left = target
        .and_then(|t| ctx.try_run(&["merge-base", "HEAD", &t]))
        .map(|b| b.trim().to_string());
    match left {
        Some(b) if !on_default || ctx.rev("HEAD").as_deref() != Some(b.as_str()) => {
            Ok(if ctx.is_ancestor(floor, &b)? { b } else { floor.to_string() })
        }
        _ => before(ctx, "HEAD", RECENT, floor),
    }
}

/// Other local branches to reshape on: those that can change `from`, else those with commits that
/// are not on this one. Not one that is checked out in another worktree.
fn elsewhere(ctx: &RepoCtx, branch: &str, from: Option<&str>) -> Result<Vec<Elsewhere>, String> {
    let (which, of) = from.map_or(("--no-merged", "HEAD"), |f| ("--contains", f));
    let list = ctx.run(&[
        "for-each-ref",
        "--sort=-committerdate",
        "--format=%(refname:lstrip=2)%1f%(worktreepath)",
        which,
        of,
        "refs/heads",
    ])?;
    let mut found = Vec::new();
    for name in list.lines().filter_map(|l| l.strip_suffix('\x1f')).filter(|n| *n != branch) {
        let tip = format!("refs/heads/{name}");
        let floor = floor(ctx, &tip)?;
        let from = from.map(str::to_string).or_else(|| ctx.rev(&tip)).unwrap_or_default();
        if from != floor && ctx.is_ancestor(&floor, &from)? {
            let merged = ctx.is_ancestor(&tip, "HEAD")?;
            found.push(Elsewhere { name: name.to_string(), merged });
        }
        if found.len() == BRANCHES {
            break;
        }
    }
    Ok(found)
}

/// The Reshape board for the checked-out branch: its commits since `from`, that one included (else
/// its own), and `earlier` more before them. It goes back to the nearest merge at most; when that
/// leaves out `from`, it says why and which branches can change it.
pub fn load_plan(ctx: &RepoCtx, from: Option<&str>, earlier: usize) -> Result<Plan, String> {
    ensure_idle(ctx)?;
    let branch = current_branch(ctx)?;
    let head = ctx.rev("HEAD").ok_or("There are no commits yet.")?;
    let floor = floor(ctx, "HEAD")?;
    let floor_is_merge = ctx.rev(&format!("{floor}^2")).is_some();
    let from = match from {
        Some(f) => Some(ctx.commit_of(f).ok_or_else(|| format!("{f} is not a commit."))?),
        None => None,
    };
    let mut missing = None;
    let start = match &from {
        None => own_base(ctx, &branch, &floor)?,
        Some(f) if !ctx.is_ancestor(f, "HEAD")? => {
            missing = Some("otherBranch");
            head
        }
        Some(f) if *f != floor && ctx.is_ancestor(&floor, f)? => before(ctx, f, 1, &floor)?,
        Some(_) => {
            missing = Some(if floor_is_merge { "merge" } else { "first" });
            floor.clone()
        }
    };
    let base = if earlier > 0 { before(ctx, &start, earlier, &floor)? } else { start };
    let range = format!("{base}..HEAD");
    let local = ctx.run(&["rev-list", &range, "--not", "--remotes"])?;
    let local: HashSet<&str> = local.lines().collect();
    let out = ctx.run(
        &[
            "log",
            "--reverse",
            "--format=%H%x00%an%x00%at%x00%B%x00",
            &range,
        ],
    )?;
    let commits: Vec<PlanCommit> = git::records::<4>(&out)
        .map(|f| {
            let message = f[3].trim_end().to_string();
            PlanCommit {
                hash: f[0].to_string(),
                subject: message.lines().next().unwrap_or("").to_string(),
                message,
                author: f[1].to_string(),
                time: f[2].parse().unwrap_or(0),
            }
        })
        .collect();
    let base_subject = ctx.run(&["log", "-1", "--format=%s", &base])?
        .trim()
        .to_string();
    let branches = if missing.is_some() || commits.is_empty() {
        elsewhere(ctx, &branch, from.as_deref())?
    } else {
        Vec::new()
    };
    Ok(Plan {
        branch,
        stops: (base == floor).then_some(if floor_is_merge { "merge" } else { "first" }),
        base,
        base_subject,
        pushed: commits.iter().map(|c| c.hash.clone()).filter(|h| !local.contains(h.as_str())).collect(),
        commits,
        missing,
        branches,
    })
}

/// A path as one word for the shell git runs `GIT_SEQUENCE_EDITOR` and `exec` lines with: in single
/// quotes, where nothing but a single quote means anything. A todo line cannot hold a line break.
fn quote(path: &Path) -> Result<String, String> {
    let s = path.to_string_lossy();
    if s.contains(['\n', '\r']) {
        return Err("Reshape does not work in a folder with a line break in its name.".into());
    }
    let s = if cfg!(windows) { s.replace('\\', "/") } else { s.into_owned() };
    Ok(format!("'{}'", s.replace('\'', r"'\''")))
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
                "exec git commit --amend --allow-empty --quiet --cleanup=whitespace -F {}",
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

/// Rewrite the branch with `git rebase -i` following the steps, as one undoable operation.
/// May stop for conflicts or a split; the operation bar takes it from there.
pub fn apply(
    ctx: &RepoCtx,
    branch: &str,
    base: &str,
    steps: &[Step],
    label: &str,
) -> Result<OperationState, String> {
    let _lane = ctx.write_lane();
    ensure_idle(ctx)?;
    if current_branch(ctx)? != branch {
        return Err(format!("{branch} is no longer checked out."));
    }
    ensure_clean(ctx)?;
    let range = format!("{base}..HEAD");
    let actual: Vec<String> = ctx.run(&["rev-list", "--reverse", &range])?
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

    let dir = ctx.state_dir()?.join("reshape");
    let _ = fs::remove_dir_all(&dir);
    fs::create_dir_all(&dir).map_err(|e| e.to_string())?;
    let todo = build_todo(steps, &dir)?;
    let todo_path = dir.join("todo.txt");
    fs::write(&todo_path, todo).map_err(|e| e.to_string())?;

    let before = ctx.rev("HEAD").ok_or("No HEAD commit")?;
    let onto = ctx.commit_of(base).ok_or_else(|| format!("{base} is not a commit."))?;
    track_onto(ctx, label, branch, &before, Some(onto))?;
    let editor = format!("cp {}", quote(&todo_path)?);
    let result = ctx.run_env(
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
    finish_start(ctx, result)
}

/// The line that ends an error after everything was put back; the frontend says it in its own words.
pub const PUT_BACK: &str = "put-back";

/// After git returns from starting a rebase, merge, cherry-pick or revert. One that stopped without
/// conflicts failed (a hook said no, a commit could not be signed): it is aborted, so everything is
/// as it was before, and the failure is reported. For going on with one, see [`finish_step`]: that
/// never aborts, as conflicts were resolved in between.
pub(crate) fn finish_start(ctx: &RepoCtx, result: Result<String, String>) -> Result<OperationState, String> {
    if let Err(e) = &result {
        let kind = kind_in_progress(ctx)?;
        if kind != "none" && conflicted(ctx).is_empty() {
            let put_back = ctx.run(&[kind, "--abort"]);
            // Drops the pending record.
            state(ctx)?;
            return Err(match put_back {
                Ok(_) => format!("{}\n{PUT_BACK}", e.trim_end()),
                Err(_) => e.clone(),
            });
        }
    }
    finish_step(ctx, result)
}

/// After git returns from a rebase step: handle a split stop, or report the failure.
pub(crate) fn finish_step(
    ctx: &RepoCtx,
    result: Result<String, String>,
) -> Result<OperationState, String> {
    let in_progress = kind_in_progress(ctx)? != "none";
    if let Err(e) = &result
        && !in_progress
    {
        // Drops the pending record (the branch did not move) before reporting.
        state(ctx)?;
        return Err(e.clone());
    }
    if in_progress {
        handle_edit_stop(ctx)?;
    }
    state(ctx)
}

/// The lines of a rebase todo file, without comments and blank lines.
fn todo_lines(path: &Path) -> Vec<String> {
    fs::read_to_string(path)
        .unwrap_or_default()
        .lines()
        .map(str::trim)
        .filter(|l| !l.is_empty() && !l.starts_with('#'))
        .map(str::to_string)
        .collect()
}

/// Files with unresolved conflicts.
fn conflicted(ctx: &RepoCtx) -> Vec<String> {
    ctx.try_run(&["diff", "--name-only", "--diff-filter=U"])
        .map(|s| s.lines().map(str::to_string).collect())
        .unwrap_or_default()
}

/// When the rebase has just stopped at one of our `edit` lines, undo that commit (keeping its
/// changes in the work tree) so it can be committed again in parts.
fn handle_edit_stop(ctx: &RepoCtx) -> Result<(), String> {
    let Some(mut pending) = load_pending(ctx) else {
        return Ok(());
    };
    if !conflicted(ctx).is_empty() {
        return Ok(());
    }
    let done = todo_lines(&git_path(ctx, "rebase-merge/done")?);
    let Some(last) = done.last() else {
        return Ok(());
    };
    if done.len() == pending.handled_stops || !last.starts_with("edit ") {
        return Ok(());
    }
    let hash = last.split_whitespace().nth(1).unwrap_or_default();
    let full = ctx.rev(hash).unwrap_or_else(|| hash.to_string());
    let message = ctx.run(&["log", "-1", "--format=%B", &full])?
        .trim_end()
        .to_string();
    ctx.run(&["reset", "-q", "--mixed", "HEAD~1"])?;
    pending.split = Some(SplitInfo {
        hash: full,
        subject: message.lines().next().unwrap_or("").to_string(),
        message,
    });
    pending.handled_stops = done.len();
    save_pending(ctx, &pending)
}

/// Record a finished operation in the undo log, or drop the pending record if it was aborted.
/// Not while another action is changing the repository: it may have written the record and not
/// started git yet.
fn finalize_pending(ctx: &RepoCtx) -> Result<(), String> {
    let Some(_lane) = ctx.try_write_lane() else {
        return Ok(());
    };
    let Some(p) = load_pending(ctx) else {
        return Ok(());
    };
    // That action may have ended, and stopped for conflicts, since the caller looked.
    if kind_in_progress(ctx)? != "none" {
        return Ok(());
    }
    let tip = ctx.rev(&format!("refs/heads/{}", p.branch));
    clear_pending(ctx);
    undo::record(
        ctx,
        &p.label,
        vec![RefChange::branch(&p.branch, Some(p.before.clone()), tip.clone())],
    )?;
    // An aborted rebase left the branch where it was, and recorded nothing.
    match (p.onto, tip) {
        (Some(onto), Some(tip)) if tip != p.before => undo::note_rewrite(
            ctx,
            Rewrite { onto, old: p.before, new: vec![NewTip { branch: p.branch, tip }] },
        ),
        _ => Ok(()),
    }
}

/// The operation in progress; when none is, records a finished pending operation for Undo.
pub fn state(ctx: &RepoCtx) -> Result<OperationState, String> {
    let kind = kind_in_progress(ctx)?;
    if kind == "none" {
        finalize_pending(ctx)?;
    }
    let mut s = OperationState {
        kind: kind.into(),
        conflicted: conflicted(ctx),
        ..Default::default()
    };
    let status = ctx.run(&["status", "--porcelain"])?;
    for line in status.lines() {
        if line.starts_with("??") {
            s.untracked += 1;
        } else if !line.trim().is_empty() {
            s.tracked_changes += 1;
        }
    }
    if kind == "rebase" {
        let done = todo_lines(&git_path(ctx, "rebase-merge/done")?);
        let todo = todo_lines(&git_path(ctx, "rebase-merge/git-rebase-todo")?);
        let is_commit = |l: &&String| !l.starts_with("exec ");
        s.done = done.iter().filter(is_commit).count();
        s.total = s.done + todo.iter().filter(is_commit).count();
        s.branch = fs::read_to_string(git_path(ctx, "rebase-merge/head-name")?)
            .ok()
            .map(|h| h.trim().trim_start_matches("refs/heads/").to_string());
        s.split = load_pending(ctx).and_then(|p| p.split);
    } else {
        s.branch = current_branch(ctx).ok();
    }
    if kind != "none" {
        s.recorded = recordings::resolved(ctx);
    } else {
        s.undo = undo::last_label(ctx);
        s.redo = undo::redo_label(ctx);
        s.rewrote = undo::last_rewrite_id(ctx);
    }
    Ok(s)
}

/// Continue the operation in progress (`--continue`); refuses a split that still has
/// uncommitted changes.
pub fn continue_op(ctx: &RepoCtx) -> Result<OperationState, String> {
    let _lane = ctx.write_lane();
    let kind = kind_in_progress(ctx)?;
    let (message, noted) = own_message(&fs::read_to_string(git_path(ctx, "MERGE_MSG")?).unwrap_or_default());
    let args: &[&str] = match kind {
        "rebase" => {
            if let Some(p) = load_pending(ctx).filter(|p| p.split.is_some()) {
                let s = state(ctx)?;
                if s.tracked_changes > 0 {
                    return Err(format!(
                        "Commit the remaining changes of \"{}\" before continuing.",
                        p.split.map(|x| x.subject).unwrap_or_default()
                    ));
                }
            }
            if noted { &["rebase", "--continue"] } else { &["-c", STRIP, "rebase", "--continue"] }
        }
        "merge" => AS_IT_IS,
        // Git would take the lines with `#` out, and stop when nothing is left.
        "cherry-pick" if message.lines().any(|l| l.starts_with('#')) => AS_IT_IS,
        "cherry-pick" => &["-c", STRIP, "cherry-pick", "--continue"],
        "revert" => &["-c", STRIP, "revert", "--continue"],
        _ => return state(ctx),
    };
    if !conflicted(ctx).is_empty() {
        return Err("Some files still have conflicts. Resolve them and tick them in Changes first.".into());
    }
    if let Some(mut p) = load_pending(ctx) {
        p.split = None;
        save_pending(ctx, &p)?;
    }
    let env = [("GIT_EDITOR", "true")];
    let result = if args == AS_IT_IS { ctx.run_with_input_env(args, message.as_bytes(), &env) } else { ctx.run_env(args, &env) };
    finish_step(ctx, result)
}

/// Commits with the message from stdin, every line of it.
const AS_IT_IS: &[&str] = &["commit", "--cleanup=whitespace", "-F", "-"];
/// For what was started by another program: its notes are comments in the message.
const STRIP: &str = "commit.cleanup=strip";

/// The message git keeps for a stopped operation without its notes about conflicts, and whether
/// those are under a scissors line, as in everything started here.
fn own_message(kept: &str) -> (String, bool) {
    const SCISSORS: &str = "# ------------------------ >8 ------------------------";
    let lines: Vec<&str> = kept.lines().collect();
    let cut = lines.iter().position(|l| *l == SCISSORS);
    let end = cut.or_else(|| lines.iter().rposition(|l| *l == "# Conflicts:")).unwrap_or(lines.len());
    (lines[..end].join("\n"), cut.is_some())
}

/// Before aborting a rebase: untracked files that the branch's original tip has (a split commit's
/// new files, left untracked) would block `git rebase --abort`. Those with exactly the content
/// the abort restores are removed; any that differ stop the abort, so no work is lost.
fn clear_untracked_for_abort(ctx: &RepoCtx) -> Result<(), String> {
    let Ok(orig) = fs::read_to_string(git_path(ctx, "rebase-merge/orig-head")?) else {
        return Ok(());
    };
    let orig = orig.trim();
    let untracked = ctx.run(&["-c", "core.quotepath=off", "ls-files", "--others", "--exclude-standard", "-z"])?;
    let mut same = Vec::new();
    let mut differ = Vec::new();
    for path in untracked.split('\0').filter(|p| !p.is_empty()) {
        let Some(committed) = ctx.try_run(&["rev-parse", "--verify", "-q", &format!("{orig}:{path}")]) else {
            continue;
        };
        let here = ctx.run(&["hash-object", "--", path])?;
        if here.trim() == committed.trim() {
            same.push(path.to_string());
        } else {
            differ.push(path.to_string());
        }
    }
    if !differ.is_empty() {
        return Err(format!(
            "Aborting would overwrite {}, which {} untracked and different from the branch's version. Move or commit {} first.",
            differ.join(", "),
            if differ.len() == 1 { "is" } else { "are" },
            if differ.len() == 1 { "it" } else { "them" },
        ));
    }
    for path in same {
        fs::remove_file(ctx.path().join(&path)).map_err(|e| format!("Could not remove {path}: {e}"))?;
    }
    Ok(())
}

/// Abort the operation in progress (`--abort`).
pub fn abort_op(ctx: &RepoCtx) -> Result<OperationState, String> {
    let _lane = ctx.write_lane();
    timeline::before(ctx);
    if kind_in_progress(ctx)? == "rebase" {
        clear_untracked_for_abort(ctx)?;
    }
    let args: &[&str] = match kind_in_progress(ctx)? {
        "rebase" => &["rebase", "--abort"],
        "merge" => &["merge", "--abort"],
        "cherry-pick" => &["cherry-pick", "--abort"],
        "revert" => &["revert", "--abort"],
        _ => return state(ctx),
    };
    ctx.run(args)?;
    state(ctx)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::checks::test_git::sh;

    #[test]
    fn a_look_does_not_end_an_operation_that_is_about_to_start() {
        let dir = std::env::temp_dir().join(format!("git-manager-pending-{}", std::process::id()));
        let _ = fs::remove_dir_all(&dir);
        fs::create_dir_all(&dir).unwrap();
        sh(&dir, &["init", "-q", "-b", "main"]);
        sh(&dir, &["commit", "-q", "--allow-empty", "-m", "first"]);
        let ctx = RepoCtx::open(&dir);
        let head = ctx.rev("HEAD").unwrap();
        let lane = ctx.write_lane();
        track(&ctx, "Pull", "main", &head).unwrap();
        // The window asks for the state before git has started.
        std::thread::scope(|s| s.spawn(|| state(&ctx).unwrap().kind).join().unwrap());
        assert!(load_pending(&ctx).is_some());
        sh(&dir, &["commit", "-q", "--allow-empty", "-m", "second"]);
        drop(lane);
        assert_eq!(state(&ctx).unwrap().undo.as_deref(), Some("Pull"));
        assert!(load_pending(&ctx).is_none());
        let _ = fs::remove_dir_all(&dir);
    }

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
