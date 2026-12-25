//! The executor: the only code that writes the planned commits, and the one place ([`land`]) that
//! puts commits written in memory on their branches: the plan's, now or from the queue, and the
//! resplit board's.
//!
//! Every commit is first written as a draft from a temporary index, chained on HEAD in plan
//! order, so nothing in the repository changes until all of it is known to work. Then:
//! - when every commit stays on the checked-out branch, it moves to the last draft;
//! - otherwise each other branch gets copies of its commits (cut from where it starts, or on
//!   top of an existing branch), the checked-out branch gets its own commits and, if asked, a
//!   merge commit per new branch; all refs are created in one transaction and recorded as one
//!   undoable step. When all the work went to one other branch, that branch is checked out
//!   (uncommitted changes come along); otherwise the changes of branches that are not merged
//!   back leave the work tree.
//!
//! For Commit later the drafts are written when the plan is queued ([`draft_for`]) and placed when
//! it is due ([`apply_drafted`]), when newer work may be staged or in the files: that stays, and a
//! plan that would have to touch it is refused.

use std::collections::{BTreeSet, HashMap, HashSet};

use serde::{Deserialize, Serialize};

use crate::core::repo_ctx::RepoCtx;
use super::units::{self, Changes};
use super::{message_of, messages};
use crate::core::repo_state::{current_branch, ensure_idle};
use crate::core::telling::{Step, Told};
use crate::services::rewrite::in_memory::{Dates, commit_tree, copy_onto, merge_onto, reparent};
use crate::services::changes::literal;
use crate::services::changes::reading::{EMPTY_TREE, Status};
use crate::services::undo::{self, RefChange, Rewrite};
use crate::services::queue;
use crate::services::branches::{names, nesting};
use crate::services::rewrite::redate;

/// One commit of the reviewed plan. `units` holds block ids (the whole block) and line ids.
#[derive(Deserialize, Debug, Clone, Default)]
#[serde(rename_all = "camelCase")]
pub struct PlannedCommit {
    /// The full commit message. Its summary (the first line) may be empty: it is written then.
    pub message: String,
    /// Block and line ids.
    pub units: Vec<String>,
    /// Index into the lanes; 0 is the checked-out branch.
    #[serde(default)]
    pub lane: usize,
    /// Author and commit date in Unix seconds, to stagger the commits; None is now.
    #[serde(default)]
    pub time: Option<i64>,
    /// Minutes east of UTC for `time`.
    #[serde(default)]
    pub offset: i32,
}

/// A branch of the reviewed plan, as the review sheet left it.
#[derive(Serialize, Deserialize, Debug, Clone, Default, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct LaneChoice {
    /// The branch name.
    pub branch: String,
    /// `current`, `existing` or `new`.
    pub kind: String,
    /// A new branch: the branch it starts from.
    #[serde(default)]
    pub start: Option<String>,
    /// A new branch: the parent branch it goes under.
    #[serde(default)]
    pub parent: Option<String>,
}

/// What one commit takes: whole blocks and single lines.
#[derive(Default)]
struct Selection {
    /// Block indices taken as a whole.
    whole: Vec<usize>,
    /// Single changed lines (atoms) taken on their own.
    atoms: Vec<usize>,
}

impl Selection {
    /// The files the selection touches.
    fn files(&self, ch: &Changes) -> BTreeSet<usize> {
        self.whole
            .iter()
            .map(|&b| ch.blocks[b].file)
            .chain(self.atoms.iter().map(|&a| ch.atoms[a].file))
            .collect()
    }
}

/// The undo label for a plan committed in `n` parts.
fn parts_label(n: usize) -> String {
    format!("Commit changes in {n} {}", if n == 1 { "part" } else { "parts" })
}

/// `commit` or `commits`.
fn commits_word(n: usize) -> &'static str {
    if n == 1 { "commit" } else { "commits" }
}

/// A note on how many changes stay uncommitted; empty when none do.
fn left_note(left: usize) -> String {
    match left {
        0 => String::new(),
        1 => " 1 change left uncommitted.".into(),
        n => format!(" {n} changes left uncommitted."),
    }
}

/// Staggered dates: all commits have one or none does, in commit order, none after `latest`.
fn check_dates(commits: &[&PlannedCommit], latest: i64) -> Result<(), String> {
    let times: Vec<i64> = commits.iter().filter_map(|c| c.time).collect();
    if times.is_empty() {
        return Ok(());
    }
    if times.len() < commits.len() {
        return Err("Give every commit a date, or none.".into());
    }
    if times.windows(2).any(|w| w[1] < w[0]) {
        return Err("The dates must follow the order of the commits.".into());
    }
    if times.iter().any(|&t| t > latest) {
        return Err("A commit date is in the future.".into());
    }
    Ok(())
}

/// What each commit takes. Refuses ids that no longer exist and changes put in two commits.
fn select(ch: &Changes, commits: &[&PlannedCommit]) -> Result<Vec<Selection>, String> {
    let block_ids: HashMap<&str, usize> = ch.blocks.iter().enumerate().map(|(i, b)| (b.id.as_str(), i)).collect();
    let atom_ids: HashMap<&str, usize> = ch.atoms.iter().enumerate().map(|(i, a)| (a.id.as_str(), i)).collect();
    let twice = || "A change is in two commits.".to_string();
    let mut used_atoms: HashSet<usize> = HashSet::new();
    let mut used_whole: HashSet<usize> = HashSet::new();
    let mut out = Vec::new();
    for c in commits {
        let mut sel = Selection::default();
        for id in &c.units {
            if let Some(&b) = block_ids.get(id.as_str()) {
                if ch.blocks[b].whole {
                    if !used_whole.insert(b) {
                        return Err(twice());
                    }
                    sel.whole.push(b);
                } else {
                    for &a in &ch.blocks[b].atoms {
                        if !used_atoms.insert(a) {
                            return Err(twice());
                        }
                        sel.atoms.push(a);
                    }
                }
            } else if let Some(&a) = atom_ids.get(id.as_str()) {
                if !used_atoms.insert(a) {
                    return Err(twice());
                }
                sel.atoms.push(a);
            } else {
                return Err("The changes changed since the plan was made. Close it and click Commit again.".into());
            }
        }
        out.push(sel);
    }
    Ok(out)
}

/// Blocks with something no commit takes.
fn count_left(ch: &Changes, sels: &[Selection]) -> usize {
    let atoms: HashSet<usize> = sels.iter().flat_map(|s| s.atoms.iter().copied()).collect();
    let whole: HashSet<usize> = sels.iter().flat_map(|s| s.whole.iter().copied()).collect();
    ch.blocks
        .iter()
        .enumerate()
        .filter(|(i, b)| {
            if b.whole {
                !whole.contains(i)
            } else {
                b.atoms.iter().any(|a| !atoms.contains(a))
            }
        })
        .count()
}

/// Files with lines that no commit takes.
fn files_with_leftovers(ch: &Changes, sels: &[Selection]) -> BTreeSet<usize> {
    let atoms: HashSet<usize> = sels.iter().flat_map(|s| s.atoms.iter().copied()).collect();
    let whole: HashSet<usize> = sels.iter().flat_map(|s| s.whole.iter().copied()).collect();
    ch.blocks
        .iter()
        .enumerate()
        .filter(|(i, b)| {
            if b.whole {
                !whole.contains(i)
            } else {
                b.atoms.iter().any(|a| !atoms.contains(a))
            }
        })
        .map(|(_, b)| b.file)
        .collect()
}

// ---------------------------------------------------------------------------------------------
// Staging into a temporary index

/// What staging one commit writes into a temporary index, gathered so that it costs a few git
/// calls in all rather than a few per file: on Windows each git call takes some 60 ms, and a
/// commit of 40 files took seconds.
#[derive(Default)]
struct Staging<'a> {
    /// `<mode> <blob>\t<path>` for `update-index --index-info`; mode 0 takes the path out.
    entries: Vec<String>,
    /// Work-tree files to add as they are.
    add: Vec<&'a str>,
    /// Files that get some of their lines: the path, the text, and whether git's filters (line
    /// endings) apply, as for a new file read from disk; other texts come from git normalized.
    texts: Vec<(&'a str, String, bool)>,
}

const NO_BLOB: &str = "0000000000000000000000000000000000000000";

impl<'a> Staging<'a> {
    /// A whole file as it is in the changes: from the real index when the plan works from what
    /// is staged, from the work tree otherwise.
    fn whole(&mut self, ch: &'a Changes, f: usize) -> Result<(), String> {
        let file = &ch.files[f];
        if file.status == Status::Deleted {
            self.entries.push(format!("0 {NO_BLOB}\t{}", file.path));
        } else if ch.staged {
            let entry = ch.index.get(&file.path).ok_or(format!("{} is no longer staged.", file.path))?;
            let mut parts = entry.splitn(3, ',');
            let (Some(mode), Some(blob), Some(path)) = (parts.next(), parts.next(), parts.next()) else {
                return Err(format!("{} has an index entry Git Manager cannot read.", file.path));
            };
            self.entries.push(format!("{mode} {blob}\t{path}"));
        } else {
            self.add.push(&file.path);
        }
        Ok(())
    }

    /// A file with the given lines (everything committed so far plus the current commit)
    /// applied to its HEAD version.
    fn lines(&mut self, ch: &'a Changes, f: usize, lines: &[usize]) -> Result<(), String> {
        let file = &ch.files[f];
        let all = ch.atoms.iter().filter(|a| a.file == f).count();
        if lines.len() == all && matches!(file.status, Status::Deleted | Status::Added) {
            return self.whole(ch, f);
        }
        let atoms: Vec<&units::Atom> = lines.iter().map(|&a| &ch.atoms[a]).collect();
        let filtered = file.status == Status::Added && !ch.staged;
        self.texts.push((&file.path, units::apply(&file.old_text, &atoms), filtered));
        Ok(())
    }

    /// Write it all into the index `env` names.
    fn write(mut self, ctx: &RepoCtx, env: &[(&str, &str)]) -> Result<(), String> {
        if !self.texts.is_empty() {
            let blobs = blobs(ctx, &self.texts)?;
            // A file keeps its mode (an executable stays executable); a new one is a plain file.
            let listed = ctx.run_env(&["ls-files", "-s", "-z"], env)?;
            let modes: HashMap<&str, &str> = listed
                .split('\0')
                .filter_map(|l| {
                    let (meta, path) = l.split_once('\t')?;
                    Some((path, meta.split(' ').next()?))
                })
                .collect();
            for ((path, _, _), blob) in self.texts.iter().zip(&blobs) {
                let mode = modes.get(path).copied().unwrap_or("100644");
                self.entries.push(format!("{mode} {blob}\t{path}"));
            }
        }
        if !self.entries.is_empty() {
            let input: String = self.entries.iter().map(|e| format!("{e}\0")).collect();
            ctx.run_with_input_env(&["update-index", "-z", "--index-info"], input.as_bytes(), env)?;
        }
        if !self.add.is_empty() {
            let input: String = self.add.iter().map(|p| format!("{p}\0")).collect();
            let mut env = env.to_vec();
            env.push(("GIT_LITERAL_PATHSPECS", "1"));
            ctx.run_with_input_env(
                &["add", "-f", "--pathspec-from-file=-", "--pathspec-file-nul"],
                input.as_bytes(),
                &env,
            )?;
        }
        Ok(())
    }
}

/// Store the texts as blobs: those without filters in one `hash-object --stdin-paths` over
/// files in `.git/git-manager`, the few that need a path's filters one by one.
fn blobs(ctx: &RepoCtx, texts: &[(&str, String, bool)]) -> Result<Vec<String>, String> {
    let mut out = vec![String::new(); texts.len()];
    let plain: Vec<usize> = (0..texts.len()).filter(|&i| !texts[i].2).collect();
    if !plain.is_empty() {
        let dir = ctx.git_dir()?
            .join("git-manager")
            .join(format!("stage-{}", std::process::id()));
        let stored = (|| {
            std::fs::create_dir_all(&dir).map_err(|e| format!("Could not stage: {e}"))?;
            let mut paths = String::new();
            for (n, &i) in plain.iter().enumerate() {
                let file = dir.join(n.to_string());
                std::fs::write(&file, texts[i].1.as_bytes()).map_err(|e| format!("Could not stage: {e}"))?;
                paths.push_str(&file.to_string_lossy());
                paths.push('\n');
            }
            ctx.run_with_input(&["hash-object", "-w", "--no-filters", "--stdin-paths"], paths.as_bytes())
        })();
        let _ = std::fs::remove_dir_all(&dir);
        let stored = stored?;
        let ids: Vec<&str> = stored.lines().collect();
        if ids.len() != plain.len() {
            return Err("git stored fewer files than it was given.".into());
        }
        for (&i, id) in plain.iter().zip(ids) {
            out[i] = id.trim().to_string();
        }
    }
    for i in (0..texts.len()).filter(|&i| texts[i].2) {
        let path_arg = format!("--path={}", texts[i].0);
        out[i] = ctx.run_with_input(&["hash-object", "-w", &path_arg, "--stdin"], texts[i].1.as_bytes())?
            .trim()
            .to_string();
    }
    Ok(out)
}

/// Stage one commit on top of the lines the commits before it took (`done`).
fn stage(ctx: &RepoCtx, ch: &Changes, sel: &Selection, done: &HashSet<usize>, env: &[(&str, &str)]) -> Result<(), String> {
    let mut staging = Staging::default();
    for &b in &sel.whole {
        staging.whole(ch, ch.blocks[b].file)?;
    }
    let files: BTreeSet<usize> = sel.atoms.iter().map(|&a| ch.atoms[a].file).collect();
    for f in files {
        let cumulative: Vec<usize> = (0..ch.atoms.len())
            .filter(|&a| ch.atoms[a].file == f && (done.contains(&a) || sel.atoms.contains(&a)))
            .collect();
        staging.lines(ch, f, &cumulative)?;
    }
    staging.write(ctx, env)
}

/// Make the real index hold `base` plus what `stage_into` stages, changing it only once.
///
/// The staging is built file by file in a private index of Git Manager's own, then read into
/// the real index in one step. Staging file by file in the real index rewrote it once per file:
/// every rewrite set off the IDE's and other tools' `git status`, and one of those holding
/// `index.lock` between two files stopped a commit of 40 files halfway.
fn stage_privately(
    ctx: &RepoCtx,
    base: &str,
    stage_into: impl FnOnce(&[(&str, &str)]) -> Result<(), String>,
) -> Result<(), String> {
    let private = ctx.git_dir()?.join("git-manager-stage-index");
    let private_arg = private.to_string_lossy().into_owned();
    let env = [("GIT_INDEX_FILE", private_arg.as_str())];
    let tree = (|| {
        if base == EMPTY_TREE {
            ctx.run_env(&["read-tree", "--empty"], &env)?;
        } else {
            ctx.run_env(&["read-tree", base], &env)?;
        }
        stage_into(&env)?;
        Ok::<_, String>(ctx.run_env(&["write-tree"], &env)?.trim().to_string())
    })();
    let _ = std::fs::remove_file(&private);
    ctx.run(&["read-tree", &tree?])?;
    Ok(())
}

/// Make the real index hold HEAD plus exactly these blocks and lines, for the user to commit.
/// `ch` must be read from every change (not only what was staged).
pub fn stage_only(ctx: &RepoCtx, ch: &Changes, head: &str, units: &[String]) -> Result<(), String> {
    if !ctx.run(&["ls-files", "-u"])?.trim().is_empty() {
        return Err("Resolve the conflicts first.".into());
    }
    let commit = PlannedCommit { message: "-".into(), units: units.to_vec(), ..Default::default() };
    let sels = select(ch, &[&commit])?;
    stage_privately(ctx, head, |env| stage(ctx, ch, &sels[0], &HashSet::new(), env))
}

/// Write the commits one after another on `head` without moving a ref or touching the index or
/// the work tree. Returns the commits, oldest first.
fn drafts(
    ctx: &RepoCtx,
    head: &str,
    ch: &Changes,
    commits: &[PlannedCommit],
    sels: &[Selection],
) -> Result<Vec<String>, String> {
    let index = ctx.git_dir()?.join("git-manager-plan-index");
    let index_arg = index.to_string_lossy().into_owned();
    let env = [("GIT_INDEX_FILE", index_arg.as_str())];
    let result = (|| {
        if head == EMPTY_TREE {
            ctx.run_env(&["read-tree", "--empty"], &env)?;
        } else {
            ctx.run_env(&["read-tree", head], &env)?;
        }
        let mut parent = (head != EMPTY_TREE).then(|| head.to_string());
        let mut done: HashSet<usize> = HashSet::new();
        let mut out = Vec::new();
        tell_commits(ctx, commits, sels);
        for (c, sel) in commits.iter().zip(sels) {
            stage(ctx, ch, sel, &done, &env)?;
            done.extend(sel.atoms.iter().copied());
            let tree = ctx.run_env(&["write-tree"], &env)?.trim().to_string();
            // What `git commit --cleanup=whitespace` does to the message.
            let message = ctx.run_with_input(&["stripspace"], c.message.trim().as_bytes())?;
            let mut args = vec!["commit-tree", tree.as_str()];
            if let Some(p) = &parent {
                args.extend(["-p", p.as_str()]);
            }
            args.extend(["-F", "-"]);
            let date = c.time.map(|t| redate::git_date(t, c.offset));
            let date_env: Vec<(&str, &str)> = match &date {
                Some(d) => vec![("GIT_AUTHOR_DATE", d), ("GIT_COMMITTER_DATE", d)],
                None => Vec::new(),
            };
            let commit = ctx.run_with_input_env(&args, message.as_bytes(), &date_env)?.trim().to_string();
            parent = Some(commit.clone());
            out.push(commit);
            ctx.tell(Told::Step { done: out.len(), of: commits.len() });
        }
        Ok(out)
    })();
    let _ = std::fs::remove_file(&index);
    result
}

/// The commits written on top of `head`, for a caller that puts them elsewhere, and how many blocks
/// have something that none of them takes.
pub(super) fn drafts_of(
    ctx: &RepoCtx,
    head: &str,
    ch: &Changes,
    commits: &[PlannedCommit],
) -> Result<(Vec<String>, usize), String> {
    let sels = select(ch, &commits.iter().collect::<Vec<_>>())?;
    Ok((drafts(ctx, head, ch, commits, &sels)?, count_left(ch, &sels)))
}

/// The commit with its summary written when it has none.
fn with_summary(ctx: &RepoCtx, ch: &Changes, commit: &PlannedCommit) -> PlannedCommit {
    let mut commit = commit.clone();
    if messages::lacks_summary(&commit.message) {
        commit.message = messages::complete(&commit.message, message_of(ctx, ch, &commit.units)).text();
    }
    commit
}

/// The plan's commits that take something, with their summaries, and what each takes.
fn checked(
    ctx: &RepoCtx,
    ch: &Changes,
    commits: &[PlannedCommit],
    lanes: &[LaneChoice],
    latest: i64,
) -> Result<(Vec<PlannedCommit>, Vec<Selection>), String> {
    let commits: Vec<&PlannedCommit> = commits.iter().filter(|c| !c.units.is_empty()).collect();
    if commits.is_empty() {
        return Err("Put some changes into a commit first.".into());
    }
    if commits.iter().any(|c| c.lane >= lanes.len().max(1)) {
        return Err("A commit goes to a branch that is not in the plan.".into());
    }
    check_dates(&commits, latest)?;
    if !ctx.run(&["ls-files", "-u"])?.trim().is_empty() {
        return Err("Resolve the conflicts first.".into());
    }
    let sels = select(ch, &commits)?;
    Ok((commits.into_iter().map(|c| with_summary(ctx, ch, c)).collect(), sels))
}

/// What someone who waits for the commits is told first: every commit, the ones with more in them
/// taking longer.
fn tell_commits(ctx: &RepoCtx, commits: &[PlannedCommit], sels: &[Selection]) {
    let steps = commits.iter().zip(sels).map(|(c, sel)| Step {
        name: c.message.lines().next().unwrap_or_default().to_string(),
        size: sel.whole.len() + sel.atoms.len(),
    });
    ctx.tell(Told::Steps { steps: steps.collect() });
}

/// Commit the reviewed plan. Lines no commit takes stay uncommitted.
pub fn apply(
    ctx: &RepoCtx,
    ch: &Changes,
    commits: &[PlannedCommit],
    lanes: &[LaneChoice],
    merge_back: bool,
) -> Result<String, String> {
    let (commits, sels) = checked(ctx, ch, commits, lanes, queue::now_secs() + 300)?;
    if commits.iter().all(|c| c.lane == 0) {
        let head = crate::services::changes::reading::head_rev(ctx);
        let branch = current_branch(ctx).ok();
        return commit_here(ctx, ch, &head, branch.as_deref(), &commits, &sels);
    }
    let drafted = draft(ctx, ch, &commits, &sels, lanes, merge_back)?;
    place(ctx, &drafted, false)
}

/// Write the reviewed plan's commits without placing them, to do that at `due` with
/// [`apply_drafted`]. Fails when they could not be placed now.
pub fn draft_for(
    ctx: &RepoCtx,
    ch: &Changes,
    commits: &[PlannedCommit],
    lanes: &[LaneChoice],
    merge_back: bool,
    due: i64,
) -> Result<Drafted, String> {
    let (commits, sels) = checked(ctx, ch, commits, lanes, due.max(queue::now_secs()) + 300)?;
    let drafted = draft(ctx, ch, &commits, &sels, lanes, merge_back)?;
    settle(ctx, &drafted)?;
    Ok(drafted)
}

/// Place the commits drafted earlier, as Confirm would have. Refuses when a branch they go on
/// moved, or when files whose changes leave the work tree were edited since.
pub fn apply_drafted(ctx: &RepoCtx, drafted: &Drafted) -> Result<String, String> {
    place(ctx, &dated_now(ctx, drafted)?, true)
}

/// Every commit on the checked-out branch (or a detached HEAD, as while splitting a commit).
/// These go through `git commit` in the real index, so hooks run as for any commit.
fn commit_here(
    ctx: &RepoCtx,
    ch: &Changes,
    head: &str,
    branch: Option<&str>,
    commits: &[PlannedCommit],
    sels: &[Selection],
) -> Result<String, String> {
    undo::timeline::before(ctx);
    let before = (head != EMPTY_TREE).then(|| head.to_string());
    // What was staged before is replaced by the commits. A copy of the index puts the staging
    // back if not even the first commit can be made.
    let index = ctx.git_dir()?.join("index");
    let saved = index.with_file_name("git-manager-index-before-commit");
    std::fs::copy(&index, &saved).map_err(|e| format!("Could not keep a copy of the index: {e}"))?;
    let mut done: HashSet<usize> = HashSet::new();
    let mut made = 0usize;
    let mut failure: Option<String> = None;
    tell_commits(ctx, commits, sels);
    for (c, sel) in commits.iter().zip(sels) {
        let result = (|| {
            // Each commit starts from HEAD: the one before it, or what was there at the start.
            let base = if before.is_some() || made > 0 { "HEAD" } else { EMPTY_TREE };
            stage_privately(ctx, base, |env| stage(ctx, ch, sel, &done, env))?;
            let date = c.time.map(|t| redate::git_date(t, c.offset));
            let env: Vec<(&str, &str)> = match &date {
                Some(d) => vec![("GIT_AUTHOR_DATE", d), ("GIT_COMMITTER_DATE", d)],
                None => Vec::new(),
            };
            ctx.run_with_input_env(&["commit", "-q", "--cleanup=whitespace", "-F", "-"], c.message.trim().as_bytes(), &env)
        })();
        match result {
            Ok(_) => {
                made += 1;
                done.extend(sel.atoms.iter().copied());
                ctx.tell(Told::Step { done: made, of: commits.len() });
            }
            Err(e) => {
                failure = Some(e);
                break;
            }
        }
    }
    if made == 0 && failure.is_some() {
        let _ = std::fs::copy(&saved, &index);
    }
    let _ = std::fs::remove_file(&saved);
    if made > 0
        && let Some(b) = branch
    {
        let after = crate::services::changes::reading::head_rev(ctx);
        undo::record_reset(ctx, &parts_label(made), RefChange::branch(b, before, Some(after)))?;
    }
    match failure {
        Some(e) if made == 0 => Err(format!("The commit failed; what was staged is as before. {}", e.trim())),
        None => Ok(format!(
            "Created {made} {}.{}",
            commits_word(made),
            left_note(count_left(ch, sels))
        )),
        Some(e) => Err(format!(
            "Committed {made} of {} commits; the next one failed: {}",
            commits.len(),
            e.trim()
        )),
    }
}

// ---------------------------------------------------------------------------------------------
// Commits drafted, and placed on their branches

/// A drafted commit.
#[derive(Serialize, Deserialize, Debug, Clone, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct Draft {
    /// The commit, on top of the draft before it.
    pub hash: String,
    /// Index into the lanes; 0 is the branch the plan was made on.
    pub lane: usize,
    /// It has a staggered date, which it keeps.
    pub dated: bool,
}

/// A file the drafted commits change.
#[derive(Serialize, Deserialize, Debug, Clone, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct Touched {
    /// Its path.
    pub path: String,
    /// It is not in HEAD.
    pub added: bool,
    /// Its changes leave the work tree when the commits are placed.
    pub leaves: bool,
}

/// A reviewed plan with its commits written: all it takes to place them on their branches, now or
/// from the queue.
#[derive(Serialize, Deserialize, Debug, Clone, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct Drafted {
    /// The branch it was made on; None on a detached HEAD.
    pub branch: Option<String>,
    /// The commit the drafts are on top of; None before the first commit.
    pub head: Option<String>,
    /// The commits, oldest first, each on top of the one before.
    pub commits: Vec<Draft>,
    /// The branches of the plan; the first is `branch`.
    pub lanes: Vec<LaneChoice>,
    /// Where the existing branches among the lanes were.
    pub tips: Vec<Option<String>>,
    /// Merge the new branches back into `branch`.
    pub merge_back: bool,
    /// The files the commits change.
    pub files: Vec<Touched>,
    /// Made from what was staged.
    pub staged: bool,
    /// The tree of the index it was made with.
    pub index: String,
    /// Blocks no commit took.
    pub left: usize,
}

impl Drafted {
    /// The last draft, which holds every change of the plan.
    pub fn all(&self) -> &str {
        self.commits.last().map(|c| c.hash.as_str()).unwrap_or_default()
    }

    /// The lanes other than the first that get commits, in order of their first commit.
    fn used(&self) -> Vec<usize> {
        let mut used = Vec::new();
        for c in self.commits.iter().filter(|c| c.lane != 0) {
            if !used.contains(&c.lane) {
                used.push(c.lane);
            }
        }
        used
    }

    /// The branches that get commits, the checked-out one first.
    pub fn branches(&self) -> Vec<String> {
        let here = self.commits.iter().any(|c| c.lane == 0).then(|| self.branch.clone()).flatten();
        here.into_iter().chain(self.used().into_iter().map(|l| self.lanes[l].branch.clone())).collect()
    }

    /// The commits of one lane.
    fn on(&self, lane: usize) -> impl Iterator<Item = &str> {
        self.commits.iter().filter(move |c| c.lane == lane).map(|c| c.hash.as_str())
    }

    /// The other lane that all the work goes to, which is then checked out.
    fn switch_to(&self) -> Option<usize> {
        match self.used()[..] {
            [only] if !self.merge_back && self.on(0).next().is_none() => Some(only),
            _ => None,
        }
    }

    /// The commits of a queued item from before plans were queued: `tree` as one commit.
    pub fn from_tree(
        ctx: &RepoCtx,
        branch: &str,
        parent: Option<&str>,
        tree: &str,
        message: &str,
    ) -> Result<Self, String> {
        let hash = commit_tree(ctx, tree, parent.as_slice(), message)?;
        Ok(Self {
            branch: Some(branch.to_string()),
            head: parent.map(str::to_string),
            commits: vec![Draft { hash, lane: 0, dated: false }],
            lanes: Vec::new(),
            tips: Vec::new(),
            merge_back: false,
            files: Vec::new(),
            staged: true,
            index: tree.to_string(),
            left: 0,
        })
    }
}

/// Check the lanes and write the commits, on top of each other. No ref moves.
fn draft(
    ctx: &RepoCtx,
    ch: &Changes,
    commits: &[PlannedCommit],
    sels: &[Selection],
    lanes: &[LaneChoice],
    merge_back: bool,
) -> Result<Drafted, String> {
    let head = crate::services::changes::reading::head_rev(ctx);
    let mut drafted = Drafted {
        branch: current_branch(ctx).ok(),
        head: (head != EMPTY_TREE).then(|| head.clone()),
        commits: commits
            .iter()
            .map(|c| Draft { hash: String::new(), lane: c.lane, dated: c.time.is_some() })
            .collect(),
        lanes: lanes.to_vec(),
        tips: lanes
            .iter()
            .map(|l| (l.kind == "existing").then(|| ctx.rev(&format!("refs/heads/{}", l.branch))).flatten())
            .collect(),
        merge_back,
        files: Vec::new(),
        staged: ch.staged,
        index: ctx.run(&["write-tree"])?.trim().to_string(),
        left: count_left(ch, sels),
    };
    let used = drafted.used();
    if !used.is_empty() {
        let branch = drafted
            .branch
            .as_deref()
            .ok_or("Switch to a branch first: other branches are planned from the checked-out one.")?;
        if drafted.head.is_none() {
            return Err("Make a first commit before putting commits on other branches.".into());
        }
        let mut seen: HashSet<&str> = HashSet::new();
        for &l in &used {
            let lane = &lanes[l];
            if lane.branch == branch {
                return Err(format!("{branch} is the checked-out branch; put those commits in its lane."));
            }
            if lane.kind == "existing" {
                if drafted.tips[l].is_none() {
                    return Err(format!("{} is not a local branch.", lane.branch));
                }
                if !seen.insert(&lane.branch) {
                    return Err(format!("{} is used twice.", lane.branch));
                }
            }
        }
    }
    // Changes that end up on neither the checked-out branch nor merged into it leave the work
    // tree; a file they touch must not keep uncommitted lines.
    let switches = drafted.switch_to().is_some();
    let leaving: BTreeSet<usize> = commits
        .iter()
        .zip(sels)
        .filter(|(c, _)| c.lane != 0 && (switches || !merge_back || lanes[c.lane].kind == "existing"))
        .flat_map(|(_, s)| s.files(ch))
        .collect();
    let leftovers = files_with_leftovers(ch, sels);
    let both: Vec<&str> = leaving.intersection(&leftovers).map(|&f| ch.files[f].path.as_str()).collect();
    if !both.is_empty() {
        return Err(format!(
            "{} {} lines left uncommitted, so the changes going to other branches cannot be taken out of {}. Commit those lines too, or keep the commits on {}.",
            both.iter().take(5).copied().collect::<Vec<_>>().join(", "),
            if both.len() == 1 { "has" } else { "have" },
            if both.len() == 1 { "it" } else { "them" },
            drafted.branch.as_deref().unwrap_or("HEAD"),
        ));
    }
    let files: BTreeSet<usize> = sels.iter().flat_map(|s| s.files(ch)).collect();
    drafted.files = files
        .into_iter()
        .map(|f| Touched {
            path: ch.files[f].path.clone(),
            added: ch.files[f].status == Status::Added,
            leaves: leaving.contains(&f),
        })
        .collect();
    for (d, hash) in drafted.commits.iter_mut().zip(drafts(ctx, &head, ch, commits, sels)?) {
        d.hash = hash;
    }
    Ok(drafted)
}

/// The drafts written again with the time it is now, but for staggered dates.
fn dated_now(ctx: &RepoCtx, drafted: &Drafted) -> Result<Drafted, String> {
    let mut out = drafted.clone();
    let mut parent = drafted.head.clone();
    for c in &mut out.commits {
        let dates = if c.dated { Dates::Kept } else { Dates::Now };
        c.hash = reparent(ctx, &c.hash, parent.as_deref(), dates)?;
        parent = Some(c.hash.clone());
    }
    Ok(out)
}

/// Where the branches end up, worked out in memory.
struct Settled {
    /// The other branches: lane, and how the branch changes.
    others: Vec<(usize, RefChange)>,
    /// The new tip of the branch the plan was made on.
    tip: String,
    /// The new branches merged back.
    merged: Vec<String>,
}

/// Copy the drafts onto their branches and merge the new ones back, in memory. Refuses when the
/// branch the plan was made on, or an existing branch it adds to, is not where it was.
fn settle(ctx: &RepoCtx, d: &Drafted) -> Result<Settled, String> {
    let branch = d.branch.as_deref().unwrap_or("HEAD");
    let at = |name: &str| ctx.rev(&format!("refs/heads/{name}"));
    let moved = |name: &str| format!("{name} has moved since these commits were planned. Plan them again.");
    if let Some(b) = &d.branch
        && at(b) != d.head
    {
        return Err(moved(b));
    }
    let used = d.used();
    if used.is_empty() {
        return Ok(Settled { others: Vec::new(), tip: d.all().to_string(), merged: Vec::new() });
    }
    let new: Vec<&str> =
        used.iter().map(|&l| &d.lanes[l]).filter(|l| l.kind != "existing").map(|l| l.branch.as_str()).collect();
    if let Some(p) = names::problems(ctx, &new).into_iter().flatten().next() {
        return Err(p);
    }
    let mut others = Vec::new();
    for l in used {
        let lane = &d.lanes[l];
        let before = d.tips[l].clone();
        if before.is_some() && at(&lane.branch) != before {
            return Err(moved(&lane.branch));
        }
        let base = match &before {
            Some(b) => b.clone(),
            None => {
                let start = lane.start.as_deref().unwrap_or(branch);
                ctx.rev(&format!("refs/heads/{start}^{{commit}}"))
                    .or_else(|| ctx.rev(&format!("{start}^{{commit}}")))
                    .ok_or(format!("{start} not found."))?
            }
        };
        let tip = copy_onto(ctx, d.on(l), &base, Dates::Kept)?.map_err(|s| {
            format!(
                "On {}, \"{}\" does not apply without commits that go elsewhere ({}). Put them on the same branch.",
                lane.branch,
                ctx.subject(&s.at),
                s.files.join(", ")
            )
        })?;
        others.push((l, RefChange::branch(&lane.branch, before, Some(tip))));
    }
    let head = d.head.as_deref().unwrap_or_default();
    let mut tip = copy_onto(ctx, d.on(0), head, Dates::Kept)?.map_err(|s| {
        format!(
            "On {branch}, \"{}\" does not apply without commits that go to other branches ({}). Put it on one of them.",
            ctx.subject(&s.at),
            s.files.join(", ")
        )
    })?;
    let mut merged = Vec::new();
    if d.merge_back {
        let back: Vec<(&str, &str)> = others
            .iter()
            .filter(|(l, _)| d.lanes[*l].kind != "existing")
            .filter_map(|(l, c)| Some((d.lanes[*l].branch.as_str(), c.after.as_deref()?)))
            .collect();
        let m = merge_onto(ctx, &tip, &back, branch)?;
        if let Some(s) = m.stopped {
            return Err(format!(
                "Merging {} back into {branch} conflicts in {}. Put the commits that touch them on one branch, or do not merge back.",
                s.at,
                s.files.join(", ")
            ));
        }
        tip = m.tip;
        merged = m.names;
    }
    Ok(Settled { others, tip, merged })
}

/// Move the branches to the drafted commits and take the work tree along, as one undoable step.
/// `later`: from the queue, when the index and the work tree may hold newer work, which stays.
fn place(ctx: &RepoCtx, d: &Drafted, later: bool) -> Result<String, String> {
    ensure_idle(ctx)?;
    let Settled { others, tip, merged } = settle(ctx, d)?;
    let branch = d.branch.as_deref().ok_or("Switch to a branch first.")?;
    let all = d.all();
    let switch_to = d.switch_to();
    // Everything stays in the work tree when the checked-out branch ends up with all of it.
    let everything = ctx.rev(&format!("{tip}^{{tree}}")) == ctx.rev(&format!("{all}^{{tree}}"));
    let checked_out = current_branch(ctx).ok().as_deref() == Some(branch);
    if later && !everything {
        still_as_planned(ctx, d, checked_out)?;
    }
    let label = parts_label(d.commits.len());
    let here = RefChange::branch(branch, d.head.clone(), Some(tip.clone()));
    let mut refs: Vec<RefChange> = others.iter().map(|(_, c)| c.clone()).collect();
    if switch_to.is_none() {
        refs.insert(0, here);
    }
    land(
        ctx,
        Landing {
            label: &label,
            refs,
            here: (switch_to.is_none() && !(later && everything)).then_some(branch),
            back: if switch_to.is_some() || everything { TakeBack::Changes } else { TakeBack::ChangesVia(all) },
            rewrite: None,
            parents: others
                .iter()
                .map(|(l, _)| &d.lanes[*l])
                .filter(|l| l.kind == "new")
                .filter_map(|l| Some((l.branch.clone(), l.parent.clone()?)))
                .collect(),
        },
        || match switch_to {
            Some(l) => switch_with(ctx, d, &d.lanes[l].branch),
            None if later && everything => {
                if checked_out { follow_index(ctx, d.head.as_deref().unwrap_or(EMPTY_TREE), &tip) } else { Ok(()) }
            }
            None if everything => ctx.run(&["reset", "-q", &tip]).map(|_| ()),
            None => {
                ctx.run(&["reset", "-q", all])?;
                ctx.run(&["reset", "--keep", "-q", &tip]).map(|_| ()).inspect_err(|_| {
                    let _ = ctx.run(&["reset", "-q", d.head.as_deref().unwrap_or(EMPTY_TREE)]);
                    let _ = ctx.run(&["read-tree", &d.index]);
                })
            }
        },
    )?;
    let left = if later { String::new() } else { left_note(d.left) };
    let total = d.commits.len();
    let names: Vec<String> = others.iter().map(|(l, _)| d.lanes[*l].branch.clone()).collect();
    if let Some(l) = switch_to {
        let lane = &d.lanes[l];
        let target = &lane.branch;
        return Ok(if lane.kind == "existing" {
            format!("Committed {total} {} on {target} and switched to it.{left}", commits_word(total))
        } else {
            let start = lane.start.as_deref().unwrap_or(branch);
            format!("Created {target} from {start} with {total} {} and switched to it.{left}", commits_word(total))
        });
    }
    let here_count = d.on(0).count();
    let spread = if names.is_empty() {
        format!(" on {branch}")
    } else if here_count > 0 {
        format!(": {here_count} on {branch}, {} on {}", total - here_count, names.join(", "))
    } else {
        format!(" on {}", names.join(", "))
    };
    let mut msg = format!("Created {total} {}{spread}", commits_word(total));
    if !merged.is_empty() {
        msg.push_str(&format!(", and merged {} into {branch}", if merged.len() == names.len() { "them".to_string() } else { merged.join(", ") }));
    }
    msg.push('.');
    let gone: Vec<&str> = names.iter().filter(|n| !merged.contains(n)).map(String::as_str).collect();
    if !gone.is_empty() {
        msg.push_str(&format!(
            " The changes on {} left the work tree; switch to {} to see them.",
            gone.join(", "),
            if gone.len() == 1 { "it" } else { "one" }
        ));
    }
    msg.push_str(&left);
    Ok(msg)
}

/// Refuse when changes that will leave the work tree are not as they were planned: another branch
/// is checked out, something else is staged, or a file was edited.
fn still_as_planned(ctx: &RepoCtx, d: &Drafted, checked_out: bool) -> Result<(), String> {
    if !checked_out {
        return Err(format!(
            "{} is not checked out any more, so the planned changes cannot be taken out of the files. Switch to it and run this again.",
            d.branch.as_deref().unwrap_or("The branch")
        ));
    }
    if ctx.run(&["write-tree"])?.trim() != d.index {
        return Err("What is staged has changed since these commits were planned. Plan them again.".into());
    }
    let switches = d.switch_to().is_some();
    let edited = edited_since(ctx, d.all(), d.files.iter().filter(|f| switches || f.leaves).map(|f| f.path.as_str()))?;
    if edited.is_empty() {
        return Ok(());
    }
    Err(format!(
        "{} {} edited since these commits were planned. Plan them again.",
        edited.iter().take(5).copied().collect::<Vec<_>>().join(", "),
        if edited.len() == 1 { "was" } else { "were" }
    ))
}

/// The files that are not in the work tree as `commit` has them.
fn edited_since<'a>(ctx: &RepoCtx, commit: &str, paths: impl Iterator<Item = &'a str>) -> Result<Vec<&'a str>, String> {
    let listed = ctx.run(&["ls-tree", "-r", "-z", commit])?;
    let blobs: HashMap<&str, &str> = listed
        .split('\0')
        .filter_map(|l| {
            let (meta, path) = l.split_once('\t')?;
            Some((path, meta.split(' ').nth(2)?))
        })
        .collect();
    let (there, gone): (Vec<&str>, Vec<&str>) = paths.partition(|p| ctx.path().join(p).is_file());
    let list: String = there.iter().map(|p| format!("{p}\n")).collect();
    let now = ctx.run_with_input(&["hash-object", "--stdin-paths"], list.as_bytes())?;
    let edited = there.into_iter().zip(now.lines()).filter(|(p, hash)| blobs.get(p) != Some(hash)).map(|(p, _)| p);
    Ok(edited.chain(gone.into_iter().filter(|p| blobs.contains_key(p))).collect())
}

/// Take the index along from `from` to `to`: only the files that differ between them, and of those
/// only the ones staged as `from` has them. Anything staged since stays staged.
fn follow_index(ctx: &RepoCtx, from: &str, to: &str) -> Result<(), String> {
    let changed = ctx.run(&["diff-tree", "-r", "-z", "--no-renames", from, to])?;
    let listed = ctx.run(&["ls-files", "-s", "-z"])?;
    let staged: HashMap<&str, &str> = listed
        .split('\0')
        .filter_map(|l| {
            let (meta, path) = l.split_once('\t')?;
            Some((path, meta.split(' ').nth(1)?))
        })
        .collect();
    let mut entries = String::new();
    let mut fields = changed.split('\0');
    while let (Some(meta), Some(path)) = (fields.next(), fields.next()) {
        // ":<old mode> <new mode> <old blob> <new blob> <status>"
        let m: Vec<&str> = meta.trim_start_matches(':').split(' ').collect();
        let [_, mode, old, new, _] = m[..] else { continue };
        if staged.get(path).copied().unwrap_or(NO_BLOB) == old {
            entries.push_str(&format!("{} {new}\t{path}\0", if new == NO_BLOB { "0" } else { mode }));
        }
    }
    if !entries.is_empty() {
        ctx.run_with_input(&["update-index", "-z", "--index-info"], entries.as_bytes())?;
    }
    Ok(())
}

/// Take the committed changes out of the work tree and check out `target`, whose tip holds
/// them; uncommitted changes elsewhere come along, as with any switch. On failure the files are
/// put back from the last draft (every committed change).
fn switch_with(ctx: &RepoCtx, d: &Drafted, target: &str) -> Result<(), String> {
    let (added, other): (Vec<&Touched>, Vec<&Touched>) = d.files.iter().partition(|f| f.added);
    let every: Vec<String> = other.iter().chain(&added).map(|f| literal(&f.path)).collect();
    let every: Vec<&str> = every.iter().map(String::as_str).collect();
    if d.staged {
        // Unstaged edits in these files are not part of the plan and would be lost.
        let mut args = vec!["-c", "core.quotepath=off", "diff", "--name-only", "--no-renames", "--"];
        args.extend(&every);
        let mixed: Vec<String> = ctx.run(&args)?.lines().filter(|l| !l.is_empty()).map(str::to_string).collect();
        if !mixed.is_empty() {
            return Err(format!(
                "{} also {} unstaged changes. Stage them too, or keep the commits on the checked-out branch.",
                mixed.iter().take(5).cloned().collect::<Vec<_>>().join(", "),
                if mixed.len() == 1 { "has" } else { "have" }
            ));
        }
    }
    let result = (|| {
        if !other.is_empty() {
            let mut args = vec!["restore", "--source=HEAD", "--staged", "--worktree", "--"];
            // `every` starts with these.
            args.extend(&every[..other.len()]);
            ctx.run(&args)?;
        }
        for f in &added {
            ctx.run(&["rm", "--cached", "-q", "--ignore-unmatch", "--", &literal(&f.path)])?;
            let _ = std::fs::remove_file(ctx.path().join(&f.path));
        }
        ctx.run(&["switch", "-q", target]).map(|_| ())
    })();
    if let Err(e) = result {
        let mut back = vec!["restore", "--source", d.all(), "--worktree", "--"];
        back.extend(&every);
        let _ = ctx.run(&back);
        if d.staged {
            let mut staged = vec!["restore", "--source", d.all(), "--staged", "--"];
            staged.extend(&every);
            let _ = ctx.run(&staged);
        }
        return Err(format!("Could not switch to {target}: {}", e.trim()));
    }
    Ok(())
}

// ---------------------------------------------------------------------------------------------
// Moving the refs

/// How Undo takes a landing back.
pub(crate) enum TakeBack<'a> {
    /// The checked-out branch goes back with its files (`reset --keep`).
    Files,
    /// The commits of the checked-out branch become uncommitted changes again.
    Changes,
    /// The same, and this commit, which holds every change, brings back those that left the work
    /// tree.
    ChangesVia(&'a str),
    /// Only the checked-out branch goes back: the index and the files were never touched.
    Branch,
}

/// Commits written in memory, about to go on their branches.
pub(crate) struct Landing<'a> {
    /// What Undo and the reflog call it.
    pub label: &'a str,
    /// Every branch it creates, moves or deletes.
    pub refs: Vec<RefChange>,
    /// The branch among `refs` that moves with the work tree instead of with the other refs.
    pub here: Option<&'a str>,
    /// How Undo takes it back.
    pub back: TakeBack<'a>,
    /// Which commits it replaced, to compare their patches afterwards.
    pub rewrite: Option<Rewrite>,
    /// New branches and the parent branch each goes under.
    pub parents: Vec<(String, String)>,
}

/// Move the branches as one undoable step: the undo entry first, then all refs in one transaction,
/// then `work_tree`, which moves the index and the files (and the branch in `here`). When that
/// fails the refs go back and nothing has changed.
pub(crate) fn land(
    ctx: &RepoCtx,
    landing: Landing,
    work_tree: impl FnOnce() -> Result<(), String>,
) -> Result<(), String> {
    let Landing { label, refs, here, back, rewrite, parents } = landing;
    let intent = match back {
        TakeBack::Files => undo::intend(ctx, label, &refs)?,
        TakeBack::Changes => undo::intend_mixed(ctx, label, &refs)?,
        TakeBack::ChangesVia(all) => undo::intend_via(ctx, label, &refs, all)?,
        TakeBack::Branch => undo::intend_soft(ctx, label, &refs)?,
    };
    let here = here.map(|b| format!("refs/heads/{b}"));
    let moving: Vec<RefChange> = refs.into_iter().filter(|c| Some(&c.name) != here.as_ref()).collect();
    let moved = undo::apply(ctx, label, &moving).and_then(|_| {
        work_tree().inspect_err(|_| {
            let back: Vec<RefChange> = moving.iter().map(RefChange::reversed).collect();
            let _ = undo::apply(ctx, &format!("take back {label}"), &back);
        })
    });
    if let Err(e) = moved {
        let _ = intent.done();
        return Err(e);
    }
    intent.done()?;
    if let Some(r) = rewrite {
        undo::note_rewrite(ctx, r)?;
    }
    for (branch, parent) in &parents {
        nesting::set_parent(ctx, branch, Some(parent))?;
    }
    Ok(())
}
