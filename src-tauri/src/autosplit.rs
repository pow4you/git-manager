//! Rule-based grouping: splitting uncommitted changes into several commits, and suggesting
//! branches for the resplit board.
//!
//! The changes against HEAD are read with zero context and cut into blocks of single lines
//! (`blocks`), so any set of lines can be committed on its own: a commit's version of a file
//! is HEAD's text with the lines of that commit and the commits before it applied.

use std::collections::{BTreeSet, HashMap, HashSet};
use std::path::{Path, PathBuf};

use serde::{Deserialize, Serialize};

use crate::blocks::{self, Block, Changes, Kind};
use crate::branching;
use crate::changes::{DiffLine, Hunk};
use crate::reshape::current_branch;
use crate::suggest::{self, EMPTY_TREE, FileChange, Groups, Status, Touched};
use crate::undo::{self, RefChange};
use crate::{git, queue, redate, resplit};

/// A changed line of a block. `id` is empty for lines of whole-file blocks, which cannot be
/// moved on their own.
#[derive(Serialize, Debug, Clone)]
#[serde(rename_all = "camelCase")]
pub struct BlockLine {
    pub id: String,
    pub kind: char,
    pub text: String,
    pub old_no: Option<u32>,
    pub new_no: Option<u32>,
}

/// One block of the changes: the lines of one symbol, imports, the rest of a file's top level,
/// or a whole file.
#[derive(Serialize, Debug, Clone)]
#[serde(rename_all = "camelCase")]
pub struct Unit {
    pub id: String,
    pub path: String,
    /// `added`, `deleted` or `modified`.
    pub status: &'static str,
    /// Only movable as a whole (binary, mode change, lock file, very large).
    pub whole: bool,
    /// Header: "highlightMatch", "imports", "top level", "new file".
    pub symbol: String,
    /// What happened: "highlightMatch (new)", "lines 12-18".
    pub label: String,
    pub kind: Kind,
    pub lines: Vec<BlockLine>,
    /// Lines left out of `lines` (whole blocks only).
    pub more_lines: usize,
    pub added: usize,
    pub removed: usize,
    /// Names this block defines.
    pub defines: Vec<String>,
    /// Names this block uses that other blocks define, where it can reach them.
    pub uses: Vec<NameUse>,
    /// Why it is in its group, or why it was left uncommitted.
    pub reason: String,
}

/// A name a block uses and the blocks that define it in a file it can reach.
#[derive(Serialize, Debug, Clone, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct NameUse {
    pub name: String,
    /// Block ids.
    pub by: Vec<String>,
}

#[derive(Serialize, Debug, Clone)]
#[serde(rename_all = "camelCase")]
pub struct ProposedGroup {
    pub summary: String,
    pub description: String,
    pub units: Vec<String>,
}

/// Blocks not in any group are left uncommitted until placed.
#[derive(Serialize, Debug)]
#[serde(rename_all = "camelCase")]
pub struct Proposal {
    pub units: Vec<Unit>,
    pub groups: Vec<ProposedGroup>,
    /// Commit time of HEAD, the earliest a staggered date may be; None before the first commit.
    pub head_time: Option<i64>,
}

/// `units` holds block ids (the whole block) and line ids (single lines).
#[derive(Deserialize, Debug, Clone, Default)]
#[serde(rename_all = "camelCase")]
pub struct CommitGroup {
    pub message: String,
    pub units: Vec<String>,
    /// A new branch for this commit, cut from the current commit; empty (or the checked-out
    /// branch) keeps it on the checked-out branch. Groups with the same name share a branch.
    #[serde(default)]
    pub branch: String,
    /// Author and commit date in Unix seconds, to stagger the commits; None is now.
    #[serde(default)]
    pub time: Option<i64>,
    /// Minutes east of UTC for `time`.
    #[serde(default)]
    pub offset: i32,
}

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

/// All uncommitted changes against HEAD, staged or not, untracked files included.
fn read_changes(repo: &Path) -> Result<(String, Vec<FileChange>), String> {
    let head = suggest::head_rev(repo);
    let patch = git::run(
        repo,
        &[
            "-c",
            "core.quotepath=off",
            "diff",
            &head,
            "-U0",
            "--no-renames",
            "--no-color",
            "--no-ext-diff",
        ],
    )?;
    let mut files = suggest::read_patch(repo, &patch, &head)?;
    let untracked = git::run(
        repo,
        &[
            "-c",
            "core.quotepath=off",
            "ls-files",
            "--others",
            "--exclude-standard",
            "-z",
        ],
    )?;
    for path in untracked.split('\0').filter(|p| !p.is_empty()) {
        let bytes = std::fs::read(repo.join(path)).unwrap_or_default();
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
            hunks: if whole || text.is_empty() {
                Vec::new()
            } else {
                vec![hunk]
            },
            old_text: String::new(),
            new_text: text,
        });
    }
    // Mode changes and empty new files have no lines.
    for f in &mut files {
        if f.hunks.is_empty() {
            f.whole = true;
        }
    }
    files.sort_by(|a, b| a.path.cmp(&b.path));
    Ok((head, files))
}

fn status_word(b: &Block, files: &[FileChange]) -> &'static str {
    if !b.file_block {
        return "modified";
    }
    match files[b.file].status {
        Status::Added => "added",
        Status::Deleted => "deleted",
        _ => "modified",
    }
}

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

fn load(repo: &Path) -> Result<(String, Changes), String> {
    let (head, files) = read_changes(repo)?;
    Ok((head, blocks::read(repo, files)))
}

/// How to split the uncommitted changes into commits.
pub fn propose(repo: &Path) -> Result<Proposal, String> {
    let (head, ch) = load(repo)?;
    if ch.files.is_empty() {
        return Err("There are no uncommitted changes to split.".into());
    }
    let edges = blocks::edges(&ch);
    let grouping = blocks::group(&ch, &edges);
    let reasons = blocks::reasons(&ch, &edges, &grouping);
    let groups = grouping
        .groups
        .iter()
        .map(|set| {
            let m = blocks::message(&ch, set);
            ProposedGroup {
                summary: m.summary,
                description: m.description,
                units: set.iter().map(|&i| ch.blocks[i].id.clone()).collect(),
            }
        })
        .collect();
    // Names a block uses that another block defines, for the order warnings.
    let mut defined: HashMap<&str, Vec<usize>> = HashMap::new();
    for (i, b) in ch.blocks.iter().enumerate() {
        for d in &b.defines {
            defined.entry(d.as_str()).or_default().push(i);
        }
    }
    let units = (0..ch.blocks.len())
        .map(|i| {
            let b = &ch.blocks[i];
            let uses: Vec<NameUse> = if matches!(b.kind, Kind::Code | Kind::Test | Kind::Config) {
                b.plus
                    .iter()
                    .filter_map(|n| {
                        let by: Vec<String> = defined
                            .get(n.as_str())
                            .into_iter()
                            .flatten()
                            .filter(|&&j| {
                                let d = &ch.blocks[j];
                                j != i
                                    && suggest::reaches(
                                        &b.path,
                                        &d.path,
                                        d.touched.public.contains(n),
                                    )
                            })
                            .map(|&j| ch.blocks[j].id.clone())
                            .collect();
                        (!by.is_empty()).then(|| NameUse {
                            name: n.clone(),
                            by,
                        })
                    })
                    .collect()
            } else {
                Vec::new()
            };
            unit(&ch, i, uses, reasons[i].clone())
        })
        .collect();
    let head_time = (head != EMPTY_TREE)
        .then(|| git::try_run(repo, &["show", "-s", "--format=%ct", &head]))
        .flatten()
        .and_then(|t| t.trim().parse().ok());
    Ok(Proposal {
        units,
        groups,
        head_time,
    })
}

/// The message suggested for a set of blocks, for a group edited by hand. Line ids count for
/// the block they belong to.
pub fn message_for_units(repo: &Path, ids: &[String]) -> Result<suggest::Suggestion, String> {
    let (_, ch) = load(repo)?;
    let wanted: HashSet<&str> = ids.iter().map(String::as_str).collect();
    let atom_block: HashMap<usize, usize> = ch
        .blocks
        .iter()
        .enumerate()
        .flat_map(|(i, b)| b.atoms.iter().map(move |&a| (a, i)))
        .collect();
    let mut members: BTreeSet<usize> = BTreeSet::new();
    for (i, b) in ch.blocks.iter().enumerate() {
        if wanted.contains(b.id.as_str()) {
            members.insert(i);
        }
    }
    for (a, atom) in ch.atoms.iter().enumerate() {
        if wanted.contains(atom.id.as_str())
            && let Some(&b) = atom_block.get(&a)
        {
            members.insert(b);
        }
    }
    let members: Vec<usize> = members.into_iter().collect();
    Ok(blocks::message(&ch, &members))
}

/// What one group commits: whole blocks and single lines.
#[derive(Default)]
struct Selection {
    whole: Vec<usize>,
    atoms: Vec<usize>,
}

/// Commit the groups one after another, as one undoable operation. Lines left out stay
/// uncommitted. Refuses if the changes no longer match the proposal.
///
/// A group whose `branch` names a branch other than the checked-out one goes to that new
/// branch instead, cut from the current commit (see `commit_to_branches`). Groups with a `time`
/// get it as author and commit date: staggered commits.
pub fn commit_all(repo: &Path, groups: &[CommitGroup], merge_back: bool) -> Result<String, String> {
    let groups: Vec<&CommitGroup> = groups.iter().filter(|g| !g.units.is_empty()).collect();
    if groups.is_empty() {
        return Err("Put some changes into a group first.".into());
    }
    if groups.iter().any(|g| g.message.trim().is_empty()) {
        return Err("Every group needs a commit message.".into());
    }
    check_dates(&groups)?;
    if !git::run(repo, &["ls-files", "-u"])?.trim().is_empty() {
        return Err("Resolve the conflicts first.".into());
    }
    let (head, ch) = load(repo)?;
    let selections = select(&ch, &groups)?;
    let branch = current_branch(repo).ok();
    if groups
        .iter()
        .any(|g| new_branch(g, branch.as_deref()).is_some())
    {
        return commit_to_branches(
            repo,
            &head,
            &ch,
            &groups,
            &selections,
            branch.as_deref(),
            merge_back,
        );
    }

    let before = (head != EMPTY_TREE).then(|| head.clone());
    // Start from HEAD; what was staged before is replaced by the groups.
    if before.is_some() {
        git::run(repo, &["read-tree", "HEAD"])?;
    } else {
        git::run(repo, &["read-tree", "--empty"])?;
    }
    let mut committed: HashSet<usize> = HashSet::new();
    let mut committed_whole: HashSet<usize> = HashSet::new();
    let mut made = 0usize;
    let mut failure: Option<String> = None;
    for (g, sel) in groups.iter().zip(&selections) {
        let result = (|| {
            stage_selection(repo, &ch, sel, &committed, &[])?;
            let date = g.time.map(|t| redate::git_date(t, g.offset));
            let env: Vec<(&str, &str)> = match &date {
                Some(d) => vec![("GIT_AUTHOR_DATE", d), ("GIT_COMMITTER_DATE", d)],
                None => Vec::new(),
            };
            git::run_with_input_env(
                repo,
                &["commit", "-q", "--cleanup=strip", "-F", "-"],
                g.message.trim().as_bytes(),
                &env,
            )
        })();
        match result {
            Ok(_) => {
                made += 1;
                committed.extend(sel.atoms.iter().copied());
                committed_whole.extend(sel.whole.iter().copied());
            }
            Err(e) => {
                failure = Some(e);
                break;
            }
        }
    }
    let after = suggest::head_rev(repo);
    let label = parts_label(made);
    if made > 0
        && let Some(b) = &branch
    {
        undo::record_reset(repo, &label, RefChange::branch(b, before, Some(after)))?;
    }
    match failure {
        None => Ok(format!(
            "Created {made} {}.{}",
            if made == 1 { "commit" } else { "commits" },
            left_note(count_left(&ch, &committed, &committed_whole))
        )),
        Some(e) => Err(format!(
            "Committed {made} of {} groups; the next one failed: {}",
            groups.len(),
            e.trim()
        )),
    }
}

fn parts_label(n: usize) -> String {
    format!(
        "Commit changes in {n} {}",
        if n == 1 { "part" } else { "parts" }
    )
}

fn left_note(left: usize) -> String {
    match left {
        0 => String::new(),
        1 => " 1 change left uncommitted.".into(),
        n => format!(" {n} changes left uncommitted."),
    }
}

/// Blocks with something the groups do not commit.
fn count_left(ch: &Changes, atoms: &HashSet<usize>, whole: &HashSet<usize>) -> usize {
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

/// The new branch a group goes to: its `branch`, unless empty or the checked-out branch.
fn new_branch<'a>(g: &'a CommitGroup, current: Option<&str>) -> Option<&'a str> {
    let b = g.branch.trim();
    (!b.is_empty() && Some(b) != current).then_some(b)
}

/// Staggered dates: all groups have one or none does, in commit order, none in the future.
fn check_dates(groups: &[&CommitGroup]) -> Result<(), String> {
    let times: Vec<i64> = groups.iter().filter_map(|g| g.time).collect();
    if times.is_empty() {
        return Ok(());
    }
    if times.len() < groups.len() {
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

/// What each group commits. Refuses ids that no longer exist and changes put in two groups.
fn select(ch: &Changes, groups: &[&CommitGroup]) -> Result<Vec<Selection>, String> {
    let block_ids: HashMap<&str, usize> = ch
        .blocks
        .iter()
        .enumerate()
        .map(|(i, b)| (b.id.as_str(), i))
        .collect();
    let atom_ids: HashMap<&str, usize> = ch
        .atoms
        .iter()
        .enumerate()
        .map(|(i, a)| (a.id.as_str(), i))
        .collect();
    let stale = || {
        "The changes changed since the split was proposed. Close it and open Split again."
            .to_string()
    };
    let mut used_atoms: HashSet<usize> = HashSet::new();
    let mut used_whole: HashSet<usize> = HashSet::new();
    let mut selections: Vec<Selection> = Vec::new();
    for g in groups {
        let mut sel = Selection::default();
        for id in &g.units {
            if let Some(&b) = block_ids.get(id.as_str()) {
                if ch.blocks[b].whole {
                    if !used_whole.insert(b) {
                        return Err("A change is in two commits.".into());
                    }
                    sel.whole.push(b);
                } else {
                    for &a in &ch.blocks[b].atoms {
                        if !used_atoms.insert(a) {
                            return Err("A change is in two commits.".into());
                        }
                        sel.atoms.push(a);
                    }
                }
            } else if let Some(&a) = atom_ids.get(id.as_str()) {
                if !used_atoms.insert(a) {
                    return Err("A change is in two commits.".into());
                }
                sel.atoms.push(a);
            } else {
                return Err(stale());
            }
        }
        selections.push(sel);
    }
    Ok(selections)
}

/// Stage one group on top of the lines the groups before it committed (`committed`). `env`
/// points git at another index file for draft commits.
fn stage_selection(
    repo: &Path,
    ch: &Changes,
    sel: &Selection,
    committed: &HashSet<usize>,
    env: &[(&str, &str)],
) -> Result<(), String> {
    for &b in &sel.whole {
        stage_whole(repo, ch, b, env)?;
    }
    let files: BTreeSet<usize> = sel.atoms.iter().map(|&a| ch.atoms[a].file).collect();
    for f in files {
        let cumulative: Vec<usize> = (0..ch.atoms.len())
            .filter(|&a| {
                ch.atoms[a].file == f && (committed.contains(&a) || sel.atoms.contains(&a))
            })
            .collect();
        stage_file(repo, ch, f, &cumulative, env)?;
    }
    Ok(())
}

/// Commit the groups one after another onto `head` without moving a branch or touching the
/// index or the work tree: each group is staged into a temporary index and written with
/// `git commit-tree`. Returns the commits, oldest first.
fn drafts(
    repo: &Path,
    head: &str,
    ch: &Changes,
    groups: &[&CommitGroup],
    selections: &[Selection],
) -> Result<Vec<String>, String> {
    let git_dir = git::run(repo, &["rev-parse", "--absolute-git-dir"])?;
    let index = PathBuf::from(git_dir.trim()).join("git-manager-split-index");
    let index_arg = index.to_string_lossy().into_owned();
    let env = [("GIT_INDEX_FILE", index_arg.as_str())];
    let result = (|| {
        if head == EMPTY_TREE {
            git::run_env(repo, &["read-tree", "--empty"], &env)?;
        } else {
            git::run_env(repo, &["read-tree", head], &env)?;
        }
        let mut parent = (head != EMPTY_TREE).then(|| head.to_string());
        let mut committed: HashSet<usize> = HashSet::new();
        let mut out = Vec::new();
        for (g, sel) in groups.iter().zip(selections) {
            stage_selection(repo, ch, sel, &committed, &env)?;
            committed.extend(sel.atoms.iter().copied());
            let tree = git::run_env(repo, &["write-tree"], &env)?
                .trim()
                .to_string();
            // What `git commit --cleanup=strip` does to the message.
            let message = git::run_with_input(
                repo,
                &["stripspace", "--strip-comments"],
                g.message.trim().as_bytes(),
            )?;
            let mut args = vec!["commit-tree", tree.as_str()];
            if let Some(p) = &parent {
                args.extend(["-p", p.as_str()]);
            }
            args.extend(["-F", "-"]);
            let date = g.time.map(|t| redate::git_date(t, g.offset));
            let date_env: Vec<(&str, &str)> = match &date {
                Some(d) => vec![("GIT_AUTHOR_DATE", d), ("GIT_COMMITTER_DATE", d)],
                None => Vec::new(),
            };
            let commit = git::run_with_input_env(repo, &args, message.as_bytes(), &date_env)?
                .trim()
                .to_string();
            parent = Some(commit.clone());
            out.push(commit);
        }
        Ok(out)
    })();
    let _ = std::fs::remove_file(&index);
    result
}

/// Commit the groups and put each on its branch, all or nothing: the commits are made as
/// drafts first, then `resplit::place` copies them onto the new branches and moves the
/// checked-out branch. Without `merge_back`, the changes of the other branches leave the work
/// tree, so a file they touch must not keep uncommitted lines.
fn commit_to_branches(
    repo: &Path,
    head: &str,
    ch: &Changes,
    groups: &[&CommitGroup],
    selections: &[Selection],
    branch: Option<&str>,
    merge_back: bool,
) -> Result<String, String> {
    let branch =
        branch.ok_or("Switch to a branch first: new branches are cut from the checked-out one.")?;
    if head == EMPTY_TREE {
        return Err("Make a first commit before putting commits on new branches.".into());
    }
    let atoms: HashSet<usize> = selections
        .iter()
        .flat_map(|s| s.atoms.iter().copied())
        .collect();
    let whole: HashSet<usize> = selections
        .iter()
        .flat_map(|s| s.whole.iter().copied())
        .collect();
    if !merge_back {
        let leaving: BTreeSet<usize> = groups
            .iter()
            .zip(selections)
            .filter(|(g, _)| new_branch(g, Some(branch)).is_some())
            .flat_map(|(_, s)| {
                s.whole
                    .iter()
                    .map(|&b| ch.blocks[b].file)
                    .chain(s.atoms.iter().map(|&a| ch.atoms[a].file))
                    .collect::<Vec<_>>()
            })
            .collect();
        let staying: BTreeSet<usize> = ch
            .blocks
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
            .collect();
        let both: Vec<&str> = leaving
            .intersection(&staying)
            .map(|&f| ch.files[f].path.as_str())
            .collect();
        if !both.is_empty() {
            return Err(format!(
                "{} {} lines left uncommitted, so the changes going to new branches cannot be taken out of {}. Commit those lines too, or merge the new branches back.",
                both.iter().take(5).copied().collect::<Vec<_>>().join(", "),
                if both.len() == 1 { "has" } else { "have" },
                if both.len() == 1 { "it" } else { "them" }
            ));
        }
    }
    let commits = drafts(repo, head, ch, groups, selections)?;
    let placements: Vec<(String, Option<String>)> = commits
        .into_iter()
        .zip(groups)
        .map(|(c, g)| (c, new_branch(g, Some(branch)).map(str::to_string)))
        .collect();
    let msg = resplit::place(repo, branch, head, &placements, merge_back)?;
    let names: BTreeSet<String> = placements.iter().filter_map(|(_, b)| b.clone()).collect();
    crate::nesting::adopt_if_branching_off(repo, branch, &names);
    Ok(format!(
        "{msg}{}",
        left_note(count_left(ch, &atoms, &whole))
    ))
}

/// A new branch name for each group, by the auto brancher: draft commits of the groups are
/// grouped like a branch's commits on the resplit board (a group that builds on another one
/// goes on its branch, after it). Groups on one branch share the name; empty groups get "".
pub fn suggest_split_branches(repo: &Path, groups: &[CommitGroup]) -> Result<Vec<String>, String> {
    let (head, ch) = load(repo)?;
    if head == EMPTY_TREE {
        return Err("Make a first commit before putting commits on new branches.".into());
    }
    let filled: Vec<usize> = (0..groups.len())
        .filter(|&i| !groups[i].units.is_empty())
        .collect();
    let refs: Vec<&CommitGroup> = filled.iter().map(|&i| &groups[i]).collect();
    let selections = select(&ch, &refs)?;
    let commits = drafts(repo, &head, &ch, &refs, &selections)?;
    let mut names = vec![String::new(); groups.len()];
    let mut taken: HashSet<String> = HashSet::new();
    for s in suggest_branches(repo, &commits)? {
        let mut name = branching::unique(repo, &s.name);
        let mut n = 2;
        while taken.contains(&name.to_lowercase()) {
            name = branching::unique(repo, &format!("{}-{n}", s.name));
            n += 1;
        }
        taken.insert(name.to_lowercase());
        for c in &s.commits {
            if let Some(k) = commits.iter().position(|x| x == c) {
                names[filled[k]] = name.clone();
            }
        }
    }
    Ok(names)
}

fn stage_whole(repo: &Path, ch: &Changes, b: usize, env: &[(&str, &str)]) -> Result<(), String> {
    let f = &ch.files[ch.blocks[b].file];
    if f.status == Status::Deleted {
        git::run_env(
            repo,
            &["rm", "--cached", "-q", "--ignore-unmatch", "--", &f.path],
            env,
        )?;
    } else {
        git::run_env(repo, &["add", "-f", "--", &f.path], env)?;
    }
    Ok(())
}

/// Put a file into the index with the given lines (everything committed so far plus the
/// current group) applied to its HEAD version.
fn stage_file(
    repo: &Path,
    ch: &Changes,
    f: usize,
    lines: &[usize],
    env: &[(&str, &str)],
) -> Result<(), String> {
    let file = &ch.files[f];
    let all = ch.atoms.iter().filter(|a| a.file == f).count();
    if lines.len() == all {
        match file.status {
            Status::Deleted => {
                git::run_env(
                    repo,
                    &["rm", "--cached", "-q", "--ignore-unmatch", "--", &file.path],
                    env,
                )?;
                return Ok(());
            }
            Status::Added => {
                git::run_env(repo, &["add", "-f", "--", &file.path], env)?;
                return Ok(());
            }
            _ => {}
        }
    }
    let atoms: Vec<&blocks::Atom> = lines.iter().map(|&a| &ch.atoms[a]).collect();
    let text = blocks::apply(&file.old_text, &atoms);
    // New files were read from disk as they are, so git's filters (line endings) apply; the
    // other texts come from git already normalized.
    let path_arg = format!("--path={}", file.path);
    let args: Vec<&str> = if file.status == Status::Added {
        vec!["hash-object", "-w", &path_arg, "--stdin"]
    } else {
        vec!["hash-object", "-w", "--no-filters", "--stdin"]
    };
    let blob = git::run_with_input(repo, &args, text.as_bytes())?;
    let staged = git::run_env(repo, &["ls-files", "-s", "--", &file.path], env)?;
    let mode = staged
        .split_whitespace()
        .next()
        .unwrap_or("100644")
        .to_string();
    git::run_env(
        repo,
        &[
            "update-index",
            "--add",
            "--cacheinfo",
            &format!("{mode},{},{}", blob.trim(), file.path),
        ],
        env,
    )?;
    Ok(())
}

// ---------------------------------------------------------------------------------------------
// Branch suggestion for the resplit board

/// A subject that only lists files ("Update src (4 files)", "Update a, b and 3 more"), which
/// makes a poor branch name.
fn generic_subject(s: &str) -> bool {
    let s = s.trim();
    s.ends_with(" files)")
        || s.contains(" more (")
        || (s.starts_with("Update ") && s.split_whitespace().count() <= 3)
}

#[derive(Serialize, Debug, Clone, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct BranchSuggestion {
    pub name: String,
    /// Oldest first.
    pub commits: Vec<String>,
}

struct CommitInfo {
    hash: String,
    subject: String,
    files: Vec<FileChange>,
    touched: Vec<Touched>,
    /// Per file, the names its changes define.
    file_defines: Vec<BTreeSet<String>>,
    defines: BTreeSet<String>,
    uses: BTreeSet<String>,
}

fn ranges_meet(a: (u32, u32), b: (u32, u32), slack: u32) -> bool {
    let (a0, a1) = (a.0.saturating_sub(slack), a.0 + a.1.max(1) + slack);
    let (b0, b1) = (b.0, b.0 + b.1.max(1));
    a0 < b1 && b0 < a1
}

/// Whether `user` uses a name that `def` adds or changes, where `user`'s files can reach it.
fn uses_names(def: &CommitInfo, user: &CommitInfo) -> bool {
    for (fb, tb) in user.files.iter().zip(&user.touched) {
        // `user.uses` leaves out what `user` defines itself.
        for u in tb.uses.iter().filter(|u| user.uses.contains(*u)) {
            let found = def
                .files
                .iter()
                .zip(&def.touched)
                .zip(&def.file_defines)
                .any(|((fa, ta), defs)| {
                    defs.contains(u) && suggest::reaches(&fb.path, &fa.path, ta.public.contains(u))
                });
            if found {
                return true;
            }
        }
    }
    false
}

/// Whether the later commit `b` builds on the earlier `a`.
fn depends(a: &CommitInfo, b: &CommitInfo) -> bool {
    if uses_names(a, b) {
        return true;
    }
    for (fb, tb) in b.files.iter().zip(&b.touched) {
        let b_old = fb.old_path.as_deref().unwrap_or(&fb.path);
        for (fa, ta) in a.files.iter().zip(&a.touched) {
            if fa.path != b_old {
                continue;
            }
            if fa.status == Status::Added || fb.status == Status::Deleted {
                return true;
            }
            let made: HashSet<&str> = ta
                .added
                .iter()
                .chain(&ta.changed)
                .map(|(_, n)| n.as_str())
                .collect();
            if tb
                .changed
                .iter()
                .chain(&tb.removed)
                .any(|(_, n)| made.contains(n.as_str()))
            {
                return true;
            }
            for hb in &fb.hunks {
                if fa.hunks.iter().any(|ha| {
                    ranges_meet(
                        (ha.new_start, ha.new_count),
                        (hb.old_start, hb.old_count),
                        3,
                    )
                }) {
                    return true;
                }
            }
        }
    }
    false
}

/// Group the commits (oldest first) into branches: a commit that builds on another (uses a
/// name it adds, edits what it added or changed, or touches the lines next to its edits) goes
/// on the same branch after it; the rest go to separate branches.
pub fn suggest_branches(repo: &Path, commits: &[String]) -> Result<Vec<BranchSuggestion>, String> {
    if commits.is_empty() {
        return Ok(Vec::new());
    }
    let mut args: Vec<&str> = vec![
        "-c",
        "core.quotepath=off",
        "show",
        "-U0",
        "--no-renames",
        "--no-color",
        "--no-ext-diff",
        "--first-parent",
        "--format=format:%x01%H%x02%s",
    ];
    args.extend(commits.iter().map(String::as_str));
    let out = git::run(repo, &args)?;
    let mut infos: Vec<CommitInfo> = Vec::new();
    for rec in out.split('\u{1}').filter(|r| !r.trim().is_empty()) {
        let (head, patch) = rec.split_once('\n').unwrap_or((rec, ""));
        let (hash, subject) = head.split_once('\u{2}').unwrap_or((head, ""));
        let files = suggest::read_patch(repo, patch, &format!("{hash}^"))?;
        let mut touched = Vec::new();
        let mut file_defines = Vec::new();
        let (mut defines, mut uses) = (BTreeSet::new(), BTreeSet::new());
        for f in &files {
            let p = suggest::parse(f);
            let mut t = Touched::default();
            for h in &f.hunks {
                t.merge(&suggest::touched(&p, h));
            }
            let own: BTreeSet<String> = t.defines().into_iter().collect();
            defines.extend(own.iter().cloned());
            uses.extend(t.uses.iter().cloned());
            file_defines.push(own);
            touched.push(t);
        }
        infos.push(CommitInfo {
            hash: hash.trim().to_string(),
            subject: subject.to_string(),
            files,
            touched,
            file_defines,
            defines,
            uses,
        });
    }
    // `git show` lists commits in the order given; keep the caller's order regardless.
    let order: HashMap<&str, usize> = commits
        .iter()
        .enumerate()
        .map(|(i, h)| (h.as_str(), i))
        .collect();
    infos.sort_by_key(|c| order.get(c.hash.as_str()).copied().unwrap_or(usize::MAX));
    // A commit's own definitions do not count as uses.
    for c in &mut infos {
        let own = c.defines.clone();
        c.uses.retain(|u| !own.contains(u));
    }
    let mut g = Groups::new(infos.len());
    for j in 0..infos.len() {
        for i in 0..j {
            // Also when the earlier commit uses what the later one adds: commits in the wrong
            // order still cannot go to different branches.
            if depends(&infos[i], &infos[j]) || uses_names(&infos[j], &infos[i]) {
                g.union(i, j);
            }
        }
    }
    Ok(g.sets()
        .into_iter()
        .map(|set| {
            // Name the branch after its most telling subject, not a file count.
            let subject = set
                .iter()
                .map(|&i| infos[i].subject.as_str())
                .find(|s| !generic_subject(s))
                .unwrap_or(&infos[set[0]].subject);
            BranchSuggestion {
                name: branching::name_for(repo, subject),
                commits: set.iter().map(|&i| infos[i].hash.clone()).collect(),
            }
        })
        .collect())
}
