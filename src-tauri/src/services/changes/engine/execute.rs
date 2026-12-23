//! The executor: the only code that writes the planned commits and moves refs.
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

use std::collections::{BTreeSet, HashMap, HashSet};

use serde::Deserialize;

use crate::core::repo_ctx::RepoCtx;
use super::units::{self, Changes};
use super::{message_of, messages};
use crate::core::repo_state::{current_branch, ensure_idle};
use crate::services::rewrite::resplit::{commit_tree, merge_trees, pick_dated};
use crate::services::changes::reading::{EMPTY_TREE, Status};
use crate::services::undo::{self, RefChange};
use crate::services::queue;
use crate::services::branches::{names, nesting};
use crate::services::rewrite::{merge, redate};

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
#[derive(Deserialize, Debug, Clone, Default)]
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

/// Staggered dates: all commits have one or none does, in commit order, none in the future.
fn check_dates(commits: &[&PlannedCommit]) -> Result<(), String> {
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
    if times.iter().any(|&t| t > queue::now_secs() + 300) {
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
    commits: &[&PlannedCommit],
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
        for (c, sel) in commits.iter().zip(sels) {
            stage(ctx, ch, sel, &done, &env)?;
            done.extend(sel.atoms.iter().copied());
            let tree = ctx.run_env(&["write-tree"], &env)?.trim().to_string();
            // What `git commit --cleanup=strip` does to the message.
            let message = ctx.run_with_input(&["stripspace", "--strip-comments"], c.message.trim().as_bytes())?;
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
        }
        Ok(out)
    })();
    let _ = std::fs::remove_file(&index);
    result
}

/// A commit's subject line; empty if it cannot be read.
fn subject_of(ctx: &RepoCtx, hash: &str) -> String {
    ctx.try_run(&["log", "-1", "--format=%s", hash]).unwrap_or_default().trim().to_string()
}

/// The commit with its summary written when it has none.
fn with_summary(ctx: &RepoCtx, ch: &Changes, commit: &PlannedCommit) -> PlannedCommit {
    let mut commit = commit.clone();
    if messages::lacks_summary(&commit.message) {
        commit.message = messages::complete(&commit.message, message_of(ctx, ch, &commit.units)).text();
    }
    commit
}

/// Commit the reviewed plan. Lines no commit takes stay uncommitted.
pub fn apply(
    ctx: &RepoCtx,
    ch: &Changes,
    commits: &[PlannedCommit],
    lanes: &[LaneChoice],
    merge_back: bool,
) -> Result<String, String> {
    let commits: Vec<&PlannedCommit> = commits.iter().filter(|c| !c.units.is_empty()).collect();
    if commits.is_empty() {
        return Err("Put some changes into a commit first.".into());
    }
    if commits.iter().any(|c| c.lane >= lanes.len().max(1)) {
        return Err("A commit goes to a branch that is not in the plan.".into());
    }
    check_dates(&commits)?;
    if !ctx.run(&["ls-files", "-u"])?.trim().is_empty() {
        return Err("Resolve the conflicts first.".into());
    }
    let sels = select(ch, &commits)?;
    let commits: Vec<PlannedCommit> = commits.into_iter().map(|c| with_summary(ctx, ch, c)).collect();
    let commits: Vec<&PlannedCommit> = commits.iter().collect();
    let head = crate::services::changes::reading::head_rev(ctx);
    let branch = current_branch(ctx).ok();
    let elsewhere = commits.iter().any(|c| c.lane != 0);
    if !elsewhere {
        return commit_here(ctx, ch, &head, branch.as_deref(), &commits, &sels);
    }
    commit_to_branches(ctx, ch, &head, branch.as_deref(), &commits, &sels, lanes, merge_back)
}

/// Every commit on the checked-out branch (or a detached HEAD, as while splitting a commit).
/// These go through `git commit` in the real index, so hooks run as for any commit.
fn commit_here(
    ctx: &RepoCtx,
    ch: &Changes,
    head: &str,
    branch: Option<&str>,
    commits: &[&PlannedCommit],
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
            ctx.run_with_input_env(&["commit", "-q", "--cleanup=strip", "-F", "-"], c.message.trim().as_bytes(), &env)
        })();
        match result {
            Ok(_) => {
                made += 1;
                done.extend(sel.atoms.iter().copied());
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

/// Commit the plan's commits that go on other branches, in memory, then move the branch
/// refs (and merge back into the checked-out branch when asked).
#[allow(clippy::too_many_arguments)]
fn commit_to_branches(
    ctx: &RepoCtx,
    ch: &Changes,
    head: &str,
    branch: Option<&str>,
    commits: &[&PlannedCommit],
    sels: &[Selection],
    lanes: &[LaneChoice],
    merge_back: bool,
) -> Result<String, String> {
    let branch = branch.ok_or("Switch to a branch first: other branches are planned from the checked-out one.")?;
    if head == EMPTY_TREE {
        return Err("Make a first commit before putting commits on other branches.".into());
    }
    ensure_idle(ctx)?;
    // The lanes that get commits, in order of their first commit.
    let mut used: Vec<usize> = Vec::new();
    for c in commits.iter().filter(|c| c.lane != 0) {
        if !used.contains(&c.lane) {
            used.push(c.lane);
        }
    }
    let mut seen: HashSet<String> = HashSet::new();
    for &l in &used {
        let lane = &lanes[l];
        if lane.branch == branch {
            return Err(format!("{branch} is the checked-out branch; put those commits in its lane."));
        }
        if lane.kind == "existing" {
            if ctx.rev(&format!("refs/heads/{}", lane.branch)).is_none() {
                return Err(format!("{} is not a local branch.", lane.branch));
            }
            if !seen.insert(lane.branch.clone()) {
                return Err(format!("{} is used twice.", lane.branch));
            }
        }
    }
    let new: Vec<&str> = used.iter().map(|&l| &lanes[l]).filter(|l| l.kind != "existing").map(|l| l.branch.as_str()).collect();
    if let Some(p) = names::problems(ctx, &new).into_iter().flatten().next() {
        return Err(p);
    }
    let here_count = commits.iter().filter(|c| c.lane == 0).count();
    // All the work goes to one other branch, which is then checked out.
    let switch_to = (here_count == 0 && used.len() == 1 && !merge_back).then(|| used[0]);
    // Changes that end up on neither the checked-out branch nor merged into it leave the work
    // tree; a file they touch must not keep uncommitted lines.
    let leaving: BTreeSet<usize> = commits
        .iter()
        .zip(sels)
        .filter(|(c, _)| c.lane != 0 && (switch_to.is_some() || !merge_back || lanes[c.lane].kind == "existing"))
        .flat_map(|(_, s)| s.files(ch))
        .collect();
    let leftovers = files_with_leftovers(ch, sels);
    let both: Vec<&str> = leaving.intersection(&leftovers).map(|&f| ch.files[f].path.as_str()).collect();
    if !both.is_empty() {
        return Err(format!(
            "{} {} lines left uncommitted, so the changes going to other branches cannot be taken out of {}. Commit those lines too, or keep the commits on {branch}.",
            both.iter().take(5).copied().collect::<Vec<_>>().join(", "),
            if both.len() == 1 { "has" } else { "have" },
            if both.len() == 1 { "it" } else { "them" }
        ));
    }

    // Everything in memory first.
    let made = drafts(ctx, head, ch, commits, sels)?;
    let all = made.last().cloned().unwrap_or_default();
    let mut tips: Vec<(usize, Option<String>, String)> = Vec::new();
    for &l in &used {
        let lane = &lanes[l];
        let before = if lane.kind == "existing" {
            ctx.rev(&format!("refs/heads/{}", lane.branch))
        } else {
            None
        };
        let base = match &before {
            Some(b) => b.clone(),
            None => {
                let start = lane.start.clone().unwrap_or_else(|| branch.to_string());
                ctx.rev(&format!("refs/heads/{start}^{{commit}}"))
                    .or_else(|| ctx.rev(&format!("{start}^{{commit}}")))
                    .ok_or(format!("{start} not found."))?
            }
        };
        let mut tip = base;
        for (c, _) in made.iter().zip(commits).filter(|(_, c)| c.lane == l) {
            tip = pick_dated(ctx, c, &tip)?.map_err(|files| {
                format!(
                    "On {}, \"{}\" does not apply without commits that go elsewhere ({}). Put them on the same branch.",
                    lane.branch,
                    subject_of(ctx, c),
                    files.join(", ")
                )
            })?;
        }
        tips.push((l, before, tip));
    }
    let mut tip = head.to_string();
    for (c, _) in made.iter().zip(commits).filter(|(_, c)| c.lane == 0) {
        tip = pick_dated(ctx, c, &tip)?.map_err(|files| {
            format!(
                "On {branch}, \"{}\" does not apply without commits that go to other branches ({}). Put it on one of them.",
                subject_of(ctx, c),
                files.join(", ")
            )
        })?;
    }
    let mut merged: Vec<String> = Vec::new();
    if merge_back {
        for (l, _, t) in tips.iter().filter(|(l, _, _)| lanes[*l].kind != "existing") {
            let n = &lanes[*l].branch;
            let tree = merge_trees(ctx, &tip, t, None)?.map_err(|files| {
                format!(
                    "Merging {n} back into {branch} conflicts in {}. Put the commits that touch them on one branch, or do not merge back.",
                    files.join(", ")
                )
            })?;
            let message = merge::default_message(ctx, &format!("refs/heads/{n}"), n, branch);
            tip = commit_tree(ctx, &tree, &[&tip, t], &format!("{message}\n"), None)?;
            merged.push(n.clone());
        }
    }

    // Then the refs, in one transaction.
    let label = parts_label(made.len());
    let changes: Vec<RefChange> = tips
        .iter()
        .map(|(l, before, t)| RefChange::branch(&lanes[*l].branch, before.clone(), Some(t.clone())))
        .collect();
    let names: Vec<String> = tips.iter().map(|(l, _, _)| lanes[*l].branch.clone()).collect();
    let on = format!("{label} on {}", names.join(", "));
    // The undo entry is written before any ref moves, with how Undo takes it back: like a reset of
    // the branch checked out at the end, or through `all` when some changes leave the work tree.
    // Everything stays in the work tree when the checked-out branch ends up with all of it.
    let everything = ctx.rev(&format!("{tip}^{{tree}}")) == ctx.rev(&format!("{all}^{{tree}}"));
    let intent = if switch_to.is_some() {
        undo::intend_mixed(ctx, &label, &changes)?
    } else {
        let mut planned = changes.clone();
        planned.insert(0, RefChange::branch(branch, Some(head.to_string()), Some(tip.clone())));
        if everything {
            undo::intend_mixed(ctx, &label, &planned)?
        } else {
            undo::intend_via(ctx, &label, &planned, &all)?
        }
    };
    if let Err(e) = undo::apply(ctx, &on, &changes) {
        let _ = intent.done();
        return Err(e);
    }
    let undo_refs = || {
        let back: Vec<RefChange> = changes.iter().map(RefChange::reversed).collect();
        let _ = undo::apply(ctx, &format!("take back {on}"), &back);
    };

    let left = left_note(count_left(ch, sels));
    let message = if let Some(l) = switch_to {
        let target = lanes[l].branch.clone();
        if let Err(e) = switch_with(ctx, ch, sels, &target, &all) {
            undo_refs();
            let _ = intent.done();
            return Err(e);
        }
        // Undone like a reset of the branch now checked out: its commits become changes again.
        intent.done()?;
        let n = made.len();
        if lanes[l].kind == "existing" {
            format!("Committed {n} {} on {target} and switched to it.{left}", commits_word(n))
        } else {
            let start = lanes[l].start.clone().unwrap_or_else(|| branch.to_string());
            format!("Created {target} from {start} with {n} {} and switched to it.{left}", commits_word(n))
        }
    } else {
        let moved = if everything {
            ctx.run(&["reset", "-q", &tip])
        } else {
            ctx.run(&["reset", "-q", &all]).and_then(|_| {
                ctx.run(&["reset", "--keep", "-q", &tip]).inspect_err(|_| {
                    let _ = ctx.run(&["reset", "-q", head]);
                })
            })
        };
        if let Err(e) = moved {
            undo_refs();
            let _ = intent.done();
            return Err(e);
        }
        intent.done()?;
        let total = made.len();
        let spread = if here_count > 0 {
            format!(": {here_count} on {branch}, {} on {}", total - here_count, names.join(", "))
        } else {
            format!(" on {}", names.join(", "))
        };
        let mut msg = format!("Created {total} {}{spread}", commits_word(total));
        if !merged.is_empty() {
            msg.push_str(&format!(", and merged {} into {branch}", if merged.len() == names.len() { "them".to_string() } else { merged.join(", ") }));
        }
        msg.push('.');
        let gone: Vec<&String> = names.iter().filter(|n| !merged.contains(n)).collect();
        if !gone.is_empty() {
            msg.push_str(&format!(
                " The changes on {} left the work tree; switch to {} to see them.",
                gone.iter().map(|s| s.as_str()).collect::<Vec<_>>().join(", "),
                if gone.len() == 1 { "it" } else { "one" }
            ));
        }
        msg.push_str(&left);
        msg
    };
    for &l in &used {
        let lane = &lanes[l];
        if lane.kind == "new"
            && let Some(p) = &lane.parent
        {
            nesting::set_parent(ctx, &lane.branch, Some(p))?;
        }
    }
    Ok(message)
}

/// Take the committed changes out of the work tree and check out `target`, whose tip holds
/// them; uncommitted changes elsewhere come along, as with any switch. On failure the files are
/// put back from `all` (every committed change).
fn switch_with(ctx: &RepoCtx, ch: &Changes, sels: &[Selection], target: &str, all: &str) -> Result<(), String> {
    let files: BTreeSet<usize> = sels.iter().flat_map(|s| s.files(ch)).collect();
    let (added, other): (Vec<usize>, Vec<usize>) = files.into_iter().partition(|&f| ch.files[f].status == Status::Added);
    let paths = |list: &[usize]| list.iter().map(|&f| ch.files[f].path.clone()).collect::<Vec<_>>();
    let other_paths = paths(&other);
    let added_paths = paths(&added);
    let every: Vec<String> = other_paths.iter().chain(&added_paths).cloned().collect();
    if ch.staged {
        // Unstaged edits in these files are not part of the plan and would be lost.
        let mut args = vec!["-c", "core.quotepath=off", "diff", "--name-only", "--no-renames", "--"];
        args.extend(every.iter().map(String::as_str));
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
        if !other_paths.is_empty() {
            let mut args = vec!["restore", "--source=HEAD", "--staged", "--worktree", "--"];
            args.extend(other_paths.iter().map(String::as_str));
            ctx.run(&args)?;
        }
        for p in &added_paths {
            ctx.run(&["rm", "--cached", "-q", "--ignore-unmatch", "--", p])?;
            let _ = std::fs::remove_file(ctx.path().join(p));
        }
        ctx.run(&["switch", "-q", target]).map(|_| ())
    })();
    if let Err(e) = result {
        let mut back = vec!["restore", "--source", all, "--worktree", "--"];
        back.extend(every.iter().map(String::as_str));
        let _ = ctx.run(&back);
        if ch.staged {
            let mut staged = vec!["restore", "--source", all, "--staged", "--"];
            staged.extend(every.iter().map(String::as_str));
            let _ = ctx.run(&staged);
        }
        return Err(format!("Could not switch to {target}: {}", e.trim()));
    }
    Ok(())
}
