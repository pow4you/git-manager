//! The commit plan (M18): what one click on Commit does with the uncommitted changes.
//!
//! The changes (what is staged, or everything when nothing is) are cut into blocks (`units`),
//! linked by evidence (`evidence`), grouped into commits that each build on the ones before
//! (`split`), given messages (`messages`) and a branch each (`placement`). The review sheet shows
//! the plan; `execute` writes it as one undoable step.

pub mod absorb;
mod evidence;
mod execute;
mod messages;
mod placement;
mod renames;
mod split;
mod together;
pub(crate) mod trial;
mod units;

use std::collections::HashSet;

use serde::{Deserialize, Serialize};

pub use execute::{Drafted, LaneChoice, PlannedCommit, apply_drafted};
pub(crate) use execute::{Landing, TakeBack, land};
pub use messages::Suggestion;
pub use placement::{BranchSuggestion, Lane, telling};
pub use units::Kind;
pub(crate) use units::hash_id as id_of;

use crate::core::repo_ctx::RepoCtx;
use crate::services::changes::{DiffLine, Hunk};
use crate::services::changes::reading::{self, EMPTY_TREE, FileChange, Status};
use crate::services::history::missing;
use crate::services::runs::coverage;
use units::Changes;

/// A changed line of a block. `id` is empty for lines of whole-file blocks, which cannot be
/// moved on their own.
#[derive(Serialize, Debug, Clone)]
#[serde(rename_all = "camelCase")]
pub struct BlockLine {
    /// The line id, for moving the line to another commit.
    pub id: String,
    /// `+` for an added line, `-` for a removed one.
    pub kind: char,
    /// The line's text.
    pub text: String,
    /// Line number in the old file (removed lines).
    pub old_no: Option<u32>,
    /// Line number in the new file (added lines).
    pub new_no: Option<u32>,
}

/// A name a block uses and the blocks that define it in a file it can reach.
#[derive(Serialize, Debug, Clone, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct NameUse {
    /// The name.
    pub name: String,
    /// Block ids.
    pub by: Vec<String>,
}

/// One block of the changes.
#[derive(Serialize, Debug, Clone)]
#[serde(rename_all = "camelCase")]
pub struct Unit {
    /// The block id.
    pub id: String,
    /// The file's path.
    pub path: String,
    /// `added`, `deleted` or `modified`.
    pub status: &'static str,
    /// Only movable as a whole (binary, mode change, lock file, very large).
    pub whole: bool,
    /// Header: "highlightMatch", "imports", "top level", "new file".
    pub symbol: String,
    /// What happened: "highlightMatch (new)", "lines 12-18".
    pub label: String,
    /// Code, test, dependency, formatting, comment or docs.
    pub kind: Kind,
    /// The changed lines shown in the review.
    pub lines: Vec<BlockLine>,
    /// Lines left out of `lines` (whole blocks only).
    pub more_lines: usize,
    /// Lines added.
    pub added: usize,
    /// Lines removed.
    pub removed: usize,
    /// Names it defines.
    pub defines: Vec<String>,
    /// Names this block uses that other blocks define.
    pub uses: Vec<NameUse>,
    /// Why it is in its commit, or why it was left uncommitted.
    pub reason: String,
}

/// A commit the plan proposes.
#[derive(Serialize, Debug, Clone)]
#[serde(rename_all = "camelCase")]
pub struct ProposedCommit {
    /// The suggested summary line.
    pub summary: String,
    /// The suggested description; may be empty.
    pub description: String,
    /// Block and line ids it takes.
    pub units: Vec<String>,
    /// Index into the plan's lanes.
    pub lane: usize,
}

/// What clicking Commit would do.
#[derive(Serialize, Debug)]
#[serde(rename_all = "camelCase")]
pub struct Plan {
    /// Made from what is staged (otherwise from all uncommitted changes).
    pub staged: bool,
    /// Every block of the changes.
    pub units: Vec<Unit>,
    /// The proposed commits, in order.
    pub commits: Vec<ProposedCommit>,
    /// The checked-out branch first.
    pub lanes: Vec<Lane>,
    /// One commit on the checked-out branch with nothing left out: no review needed.
    pub direct: bool,
    /// Commit time of HEAD, the earliest a staggered date may be; None before the first commit.
    pub head_time: Option<i64>,
}

/// How to plan.
#[derive(Deserialize, Debug, Clone, Default)]
#[serde(rename_all = "camelCase")]
pub struct Options {
    /// The summary typed in the commit box; it goes to the largest commit.
    #[serde(default)]
    pub message: String,
    /// The layout protects the checked-out branch.
    #[serde(default)]
    pub protected: bool,
    /// Where the layout starts new branches.
    #[serde(default)]
    pub start_from: Option<String>,
    /// Keep everything on the checked-out branch (while splitting a commit, or turned off on the
    /// review sheet).
    #[serde(default)]
    pub no_branching: bool,
    /// Everything staged as one commit, as the user selected it: no split, only the branch is
    /// picked. Nothing staged is an error then.
    #[serde(default)]
    pub one_commit: bool,
}

// ---------------------------------------------------------------------------------------------
// Reading the changes

/// A synthetic hunk adding every line of a new file.
fn whole_add_hunk(text: &str) -> Hunk {
    let lines: Vec<DiffLine> = text
        .lines()
        .enumerate()
        .map(|(i, t)| DiffLine {
            kind: '+',
            text: t.to_string(),
            old_no: None,
            new_no: Some(i as u32 + 1),
            no_newline: false,
            cut: 0,
        })
        .collect();
    let n = lines.len() as u32;
    Hunk {
        id: String::new(),
        header: format!("@@ -0,0 +1,{n} @@"),
        old_start: 0,
        old_count: 0,
        new_start: 1,
        new_count: n,
        lines,
    }
}

/// Whether anything is staged (`git diff --cached --quiet` exits 1).
fn staged_anything(ctx: &RepoCtx) -> bool {
    ctx.run_status(&["diff", "--cached", "--quiet"]).is_ok_and(|(code, _)| code == 1)
}

/// The changes against HEAD: what is staged when anything is, otherwise everything uncommitted,
/// untracked files included.
fn read_changes(ctx: &RepoCtx, everything: bool) -> Result<(String, bool, Vec<FileChange>), String> {
    let head = reading::head_rev(ctx);
    let staged = !everything && staged_anything(ctx);
    let mut args = vec!["-c", "core.quotepath=off", "diff"];
    if staged {
        args.push("--cached");
    }
    missing::ensure(ctx, missing::Of::Changes(staged))?;
    args.extend([head.as_str(), "-U0", "--no-renames", "--no-color", "--no-ext-diff"]);
    let patch = ctx.run(&args)?;
    let mut files = reading::read_patch(ctx, &patch, &head)?;
    if !staged {
        let untracked = ctx.run(
            &["-c", "core.quotepath=off", "ls-files", "--others", "--exclude-standard", "-z"],
        )?;
        for path in untracked.split('\0').filter(|p| !p.is_empty()) {
            let bytes = std::fs::read(ctx.path().join(path)).unwrap_or_default();
            let (whole, text) = match String::from_utf8(bytes) {
                Ok(t) if !t.contains('\0') => (false, t),
                _ => (true, String::new()),
            };
            let mut hunk = whole_add_hunk(&text);
            if let Some(l) = hunk.lines.last_mut() {
                l.no_newline = !text.ends_with('\n');
            }
            files.push(FileChange {
                path: path.to_string(),
                old_path: None,
                status: Status::Added,
                whole,
                hunks: if whole || text.is_empty() { Vec::new() } else { vec![hunk] },
                old_text: String::new(),
                new_text: text,
            });
        }
    }
    // Mode changes and empty new files have no lines.
    for f in &mut files {
        if f.hunks.is_empty() {
            f.whole = true;
        }
    }
    files.sort_by(|a, b| a.path.cmp(&b.path));
    Ok((head, staged, files))
}

/// The changes cut into blocks: what is staged, or everything when nothing is (or `everything`).
fn read(ctx: &RepoCtx, everything: bool) -> Result<(String, Changes), String> {
    let (head, staged, files) = read_changes(ctx, everything)?;
    let renames = renames::find(ctx, &files, &head, staged);
    let mut ch = units::read(ctx, files);
    ch.staged = staged;
    ch.renames = renames;
    let tests: Vec<&str> = ch.files.iter().map(|f| f.path.as_str()).filter(|p| reading::is_test(p)).collect();
    ch.covered = coverage::known(ctx, &tests);
    Ok((head, ch))
}

/// The changes to plan: what is staged, or everything when nothing is.
fn load(ctx: &RepoCtx) -> Result<(String, Changes), String> {
    load_from(ctx, false)
}

/// [`read`], with the index as it is now, to write commits from it.
fn load_from(ctx: &RepoCtx, everything: bool) -> Result<(String, Changes), String> {
    let (head, mut ch) = read(ctx, everything)?;
    if ch.staged {
        let listed = ctx.run(&["-c", "core.quotepath=off", "ls-files", "-s", "-z"])?;
        for rec in listed.split('\0') {
            if let Some((meta, path)) = rec.split_once('\t') {
                let mut parts = meta.split_whitespace();
                if let (Some(mode), Some(blob)) = (parts.next(), parts.next()) {
                    ch.index.insert(path.to_string(), format!("{mode},{blob},{path}"));
                }
            }
        }
    }
    Ok((head, ch))
}

/// `added`, `deleted` or `modified`, for a block's file.
fn status_word(b: &units::Block, files: &[FileChange]) -> &'static str {
    if !b.file_block {
        return "modified";
    }
    match files[b.file].status {
        Status::Added => "added",
        Status::Deleted => "deleted",
        _ => "modified",
    }
}

/// The review's view of block `i`: its lines, the names it uses and why it is where it is.
fn unit(ch: &Changes, i: usize, uses: Vec<NameUse>, reason: String) -> Unit {
    let b = &ch.blocks[i];
    let lines = if b.whole {
        b.preview
            .iter()
            .map(|l| BlockLine {
                id: String::new(),
                kind: l.kind,
                text: l.text.clone(),
                old_no: l.old_no,
                new_no: l.new_no,
            })
            .collect()
    } else {
        b.atoms
            .iter()
            .map(|&a| {
                let a = &ch.atoms[a];
                BlockLine {
                    id: a.id.clone(),
                    kind: if a.removal { '-' } else { '+' },
                    text: a.text.clone(),
                    old_no: a.old_no,
                    new_no: a.new_no,
                }
            })
            .collect()
    };
    Unit {
        id: b.id.clone(),
        path: b.path.clone(),
        status: status_word(b, &ch.files),
        whole: b.whole,
        symbol: b.symbol.clone(),
        label: b.label.clone(),
        kind: b.kind,
        lines,
        more_lines: b.more_lines,
        added: b.added,
        removed: b.removed,
        defines: b.defines.clone(),
        uses,
        reason,
    }
}

// ---------------------------------------------------------------------------------------------
// The API

/// What clicking Commit would do with the changes.
pub fn propose(ctx: &RepoCtx, opts: &Options) -> Result<Plan, String> {
    let (head, ch) = load(ctx)?;
    if ch.files.is_empty() {
        return Err("There is nothing to commit.".into());
    }
    let edges = evidence::edges(&ch);
    let split = if opts.one_commit {
        if !ch.staged {
            return Err("Nothing is staged. Stage the changes to commit, or split all changes into commits.".into());
        }
        let n = ch.blocks.len();
        split::Split {
            commits: vec![(0..n).collect()],
            place: vec![Some(0); n],
            reasons: vec!["Staged.".to_string(); n],
        }
    } else {
        split::split(&ch, &edges, &together::weak(&ch, &together::load(ctx, &head)))
    };
    let mut messages: Vec<Suggestion> = split.commits.iter().map(|set| messages::message(ctx, &ch, set)).collect();
    // The typed message goes to the commit with the most changed lines.
    if !opts.message.trim().is_empty()
        && let Some(big) = (0..split.commits.len()).max_by_key(|&c| {
            let lines: usize = split.commits[c].iter().map(|&b| ch.blocks[b].added + ch.blocks[b].removed).sum();
            (lines, std::cmp::Reverse(c))
        })
    {
        messages[big] = messages::complete(&opts.message, messages[big].clone());
    }
    let feet: Vec<evidence::Footprint> = split.commits.iter().map(|set| evidence::of_blocks(&ch, set)).collect();
    let subjects: Vec<String> = messages.iter().map(|m| m.summary.clone()).collect();
    let needs = split::commit_needs(&split, &edges);
    let (lanes, lane_of) = if opts.no_branching {
        let around = placement::context(ctx, false, None)?;
        let lane = Lane {
            branch: around.head.clone().unwrap_or_else(|| "HEAD".into()),
            kind: "current",
            start: None,
            parent: None,
            reason: String::new(),
        };
        (vec![lane], vec![0; split.commits.len()])
    } else {
        let around = placement::context(ctx, opts.protected, opts.start_from.clone())?;
        placement::place(ctx, &around, &feet, &subjects, &needs)
    };
    let uses = split::name_uses(&ch);
    let units: Vec<Unit> = (0..ch.blocks.len())
        .map(|i| {
            let named = uses[i]
                .iter()
                .map(|(name, by)| NameUse {
                    name: name.clone(),
                    by: by.iter().map(|&j| ch.blocks[j].id.clone()).collect(),
                })
                .collect();
            unit(&ch, i, named, split.reasons[i].clone())
        })
        .collect();
    let commits: Vec<ProposedCommit> = split
        .commits
        .iter()
        .zip(messages)
        .zip(&lane_of)
        .map(|((set, m), &lane)| ProposedCommit {
            summary: m.summary,
            description: m.description,
            units: set.iter().map(|&i| ch.blocks[i].id.clone()).collect(),
            lane,
        })
        .collect();
    let everything_placed = split.place.iter().all(Option::is_some);
    let direct = commits.len() == 1 && everything_placed && lane_of.iter().all(|&l| l == 0);
    let head_time = (head != EMPTY_TREE)
        .then(|| ctx.try_run(&["show", "-s", "--format=%ct", &head]))
        .flatten()
        .and_then(|t| t.trim().parse().ok());
    Ok(Plan {
        staged: ch.staged,
        units,
        commits,
        lanes,
        direct,
        head_time,
    })
}

/// The message for everything that is staged: what Suggest fills in, and what Commit writes when
/// the summary is empty.
pub fn message_for_staged(ctx: &RepoCtx) -> Result<Suggestion, String> {
    const NOTHING: &str = "Stage some changes first.";
    if !staged_anything(ctx) {
        return Err(NOTHING.into());
    }
    let (_, ch) = read(ctx, false)?;
    if !ch.staged || ch.blocks.is_empty() {
        return Err(NOTHING.into());
    }
    let all: Vec<usize> = (0..ch.blocks.len()).collect();
    Ok(messages::message(ctx, &ch, &all))
}

/// The message suggested for some blocks and lines, for a commit edited by hand. Line ids count
/// for the block they belong to.
pub fn message_for(ctx: &RepoCtx, ids: &[String]) -> Result<Suggestion, String> {
    let (_, ch) = read(ctx, false)?;
    Ok(message_of(ctx, &ch, ids))
}

/// The message for some blocks and lines of changes already read.
fn message_of(ctx: &RepoCtx, ch: &Changes, ids: &[String]) -> Suggestion {
    let wanted: HashSet<&str> = ids.iter().map(String::as_str).collect();
    let mut members: Vec<usize> = Vec::new();
    for (i, b) in ch.blocks.iter().enumerate() {
        let hit = wanted.contains(b.id.as_str()) || b.atoms.iter().any(|&a| wanted.contains(ch.atoms[a].id.as_str()));
        if hit {
            members.push(i);
        }
    }
    messages::message(ctx, ch, &members)
}

/// Stage the first commit the split would make, from every uncommitted change, replacing what is
/// staged. A change with no link to any other is a commit on its own. It writes no message: that is
/// what Suggest is for.
pub fn suggest_stage(ctx: &RepoCtx) -> Result<(), String> {
    let _lane = ctx.write_lane();
    let (head, ch) = load_from(ctx, true)?;
    if ch.files.is_empty() {
        return Err("There is nothing to stage.".into());
    }
    let edges = evidence::edges(&ch);
    let split = split::split(&ch, &edges, &together::weak(&ch, &together::load(ctx, &head)));
    let first: Vec<usize> = match split.commits.first() {
        Some(set) => set.clone(),
        None => vec![0],
    };
    let ids: Vec<String> = first.iter().map(|&b| ch.blocks[b].id.clone()).collect();
    execute::stage_only(ctx, &ch, &head, &ids)
}

/// Commit the reviewed plan as one undoable step.
pub fn apply(
    ctx: &RepoCtx,
    commits: &[PlannedCommit],
    lanes: &[LaneChoice],
    merge_back: bool,
) -> Result<String, String> {
    let _lane = ctx.write_lane();
    let (_, ch) = load(ctx)?;
    execute::apply(ctx, &ch, commits, lanes, merge_back)
}

/// Write the reviewed plan's commits for the queue, to place them at `due` with [`apply_drafted`].
/// No branch moves.
pub fn draft(
    ctx: &RepoCtx,
    commits: &[PlannedCommit],
    lanes: &[LaneChoice],
    merge_back: bool,
    due: i64,
) -> Result<Drafted, String> {
    let (_, ch) = load(ctx)?;
    execute::draft_for(ctx, &ch, commits, lanes, merge_back, due)
}

/// Branches for existing commits (oldest first), by evidence: for the resplit board and the
/// sidebar hint.
pub fn suggest_branches(ctx: &RepoCtx, commits: &[String]) -> Result<Vec<BranchSuggestion>, String> {
    placement::suggest_branches(ctx, commits)
}
