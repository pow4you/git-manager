//! Rule-based grouping: splitting uncommitted changes into several commits, and suggesting
//! branches for the resplit board.
//!
//! The changes against HEAD are read with zero context and cut into blocks of single lines
//! (`blocks`), so any set of lines can be committed on its own: a commit's version of a file
//! is HEAD's text with the lines of that commit and the commits before it applied.

use std::collections::{BTreeSet, HashMap, HashSet};
use std::path::Path;

use serde::{Deserialize, Serialize};

use crate::blocks::{self, Block, Changes, Kind};
use crate::changes::{DiffLine, Hunk};
use crate::git;
use crate::reshape::current_branch;
use crate::symbols;
use crate::undo::{self, RefChange};

/// Lines of a hunk sent for display.
const PREVIEW_LINES: usize = 60;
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
    /// Names defined by other blocks that this one uses.
    pub uses: Vec<String>,
    /// Why it is in its group, or why it was left uncommitted.
    pub reason: String,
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
}

/// `units` holds block ids (the whole block) and line ids (single lines).
#[derive(Deserialize, Debug, Clone)]
#[serde(rename_all = "camelCase")]
pub struct CommitGroup {
    pub message: String,
    pub units: Vec<String>,
}

/// A unit with what is needed to commit it and to word messages.
struct Piece {
    unit: Unit,
    file: usize,
    /// Index into the file's hunks; `None` for whole-file units.
    hunk: Option<usize>,
    touched: Touched,
}

fn hash_id(parts: &[&str]) -> String {
    use std::hash::{Hash, Hasher};
    let mut h = std::collections::hash_map::DefaultHasher::new();
    parts.hash(&mut h);
    format!("{:016x}", h.finish())
}

fn hunk_text(h: &Hunk) -> String {
    let mut s = h.header.clone();
    for l in &h.lines {
        s.push(l.kind);
        s.push_str(&l.text);
        s.push('\n');
    }
    s
}

/// A synthetic hunk adding every line of a new file, so its definitions count as added.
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

fn unit(ch: &Changes, i: usize, uses: Vec<String>, reason: String) -> Unit {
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
    let (_, ch) = load(repo)?;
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
    let mut defined: HashMap<&str, HashSet<usize>> = HashMap::new();
    for (i, b) in ch.blocks.iter().enumerate() {
        for d in &b.defines {
            defined.entry(d.as_str()).or_default().insert(i);
        }
    }
    let units = (0..ch.blocks.len())
        .map(|i| {
            let b = &ch.blocks[i];
            let uses: Vec<String> = if matches!(b.kind, Kind::Code | Kind::Test | Kind::Config) {
                b.plus
                    .iter()
                    .filter(|n| {
                        defined
                            .get(n.as_str())
                            .is_some_and(|s| s.iter().any(|&j| j != i))
                    })
                    .cloned()
                    .collect()
            } else {
                Vec::new()
            };
            unit(&ch, i, uses, reasons[i].clone())
        })
        .collect();
    Ok(Proposal { units, groups })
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
pub fn commit_all(repo: &Path, groups: &[CommitGroup]) -> Result<String, String> {
    let groups: Vec<&CommitGroup> = groups.iter().filter(|g| !g.units.is_empty()).collect();
    if groups.is_empty() {
        return Err("Put some changes into a group first.".into());
    }
    if groups.iter().any(|g| g.message.trim().is_empty()) {
        return Err("Every group needs a commit message.".into());
    }
    if !git::run(repo, &["ls-files", "-u"])?.trim().is_empty() {
        return Err("Resolve the conflicts first.".into());
    }
    let (head, ch) = load(repo)?;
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
    for g in &groups {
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

    let branch = current_branch(repo).ok();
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
            for &b in &sel.whole {
                stage_whole(repo, &ch, b)?;
            }
            let files: BTreeSet<usize> = sel.atoms.iter().map(|&a| ch.atoms[a].file).collect();
            for f in files {
                let cumulative: Vec<usize> = (0..ch.atoms.len())
                    .filter(|&a| {
                        ch.atoms[a].file == f && (committed.contains(&a) || sel.atoms.contains(&a))
                    })
                    .collect();
                stage_file(repo, &ch, f, &cumulative)?;
            }
            git::run_with_input(
                repo,
                &["commit", "-q", "--cleanup=strip", "-F", "-"],
                g.message.trim().as_bytes(),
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
    let label = format!(
        "Commit changes in {made} {}",
        if made == 1 { "part" } else { "parts" }
    );
    if made > 0
        && let Some(b) = &branch
    {
        undo::record_reset(repo, &label, RefChange::branch(b, before, Some(after)))?;
    }
    let left = ch
        .blocks
        .iter()
        .enumerate()
        .filter(|(i, b)| {
            if b.whole {
                !committed_whole.contains(i)
            } else {
                b.atoms.iter().any(|a| !committed.contains(a))
            }
        })
        .count();
    let left_note = if left > 0 && failure.is_none() {
        format!(
            " {left} {} left uncommitted.",
            if left == 1 { "change" } else { "changes" }
        )
    } else {
        String::new()
    };
    match failure {
        None => Ok(format!(
            "Created {made} {}.{left_note}",
            if made == 1 { "commit" } else { "commits" }
        )),
        Some(e) => Err(format!(
            "Committed {made} of {} groups; the next one failed: {}",
            groups.len(),
            e.trim()
        )),
    }
}

fn stage_whole(repo: &Path, ch: &Changes, b: usize) -> Result<(), String> {
    let f = &ch.files[ch.blocks[b].file];
    if f.status == Status::Deleted {
        git::run(
            repo,
            &["rm", "--cached", "-q", "--ignore-unmatch", "--", &f.path],
        )?;
    } else {
        git::run(repo, &["add", "-f", "--", &f.path])?;
    }
    Ok(())
}

/// Put a file into the index with the given lines (everything committed so far plus the
/// current group) applied to its HEAD version.
fn stage_file(repo: &Path, ch: &Changes, f: usize, lines: &[usize]) -> Result<(), String> {
    let file = &ch.files[f];
    let all = ch.atoms.iter().filter(|a| a.file == f).count();
    if lines.len() == all {
        match file.status {
            Status::Deleted => {
                git::run(
                    repo,
                    &["rm", "--cached", "-q", "--ignore-unmatch", "--", &file.path],
                )?;
                return Ok(());
            }
            Status::Added => {
                git::run(repo, &["add", "-f", "--", &file.path])?;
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
    let staged = git::run(repo, &["ls-files", "-s", "--", &file.path])?;
    let mode = staged
        .split_whitespace()
        .next()
        .unwrap_or("100644")
        .to_string();
    git::run(
        repo,
        &[
            "update-index",
            "--add",
            "--cacheinfo",
            &format!("{mode},{},{}", blob.trim(), file.path),
        ],
    )?;
    Ok(())
}

// ---------------------------------------------------------------------------------------------
// Branch suggestion for the resplit board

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
    defines: BTreeSet<String>,
    uses: BTreeSet<String>,
}

const VERBS: &[&str] = &[
    "add",
    "adds",
    "added",
    "update",
    "updates",
    "updated",
    "fix",
    "fixes",
    "fixed",
    "remove",
    "removes",
    "removed",
    "refactor",
    "use",
    "make",
    "implement",
    "improve",
    "change",
    "rename",
    "move",
    "support",
    "allow",
    "create",
    "delete",
    "clean",
    "tidy",
    "introduce",
];
const STOP: &[&str] = &[
    "a", "an", "the", "to", "of", "for", "and", "in", "on", "with", "from", "into", "ts", "js",
    "rs", "vue", "py", "css", "md",
];

/// A branch name from a commit subject: "Add highlightMatch to search.ts" gives
/// `highlight-match-search`.
pub fn branch_name(subject: &str) -> String {
    let mut spaced = String::new();
    let mut prev_lower = false;
    for c in subject.chars() {
        if c.is_uppercase() && prev_lower {
            spaced.push(' ');
        }
        prev_lower = c.is_lowercase() || c.is_ascii_digit();
        spaced.push(c);
    }
    let words: Vec<String> = spaced
        .to_lowercase()
        .split(|c: char| !c.is_ascii_alphanumeric())
        .filter(|w| !w.is_empty())
        .map(str::to_string)
        .collect();
    let skip = usize::from(words.first().is_some_and(|w| VERBS.contains(&w.as_str())));
    let kept: Vec<&str> = words
        .iter()
        .skip(skip)
        .map(String::as_str)
        .filter(|w| !STOP.contains(w))
        .take(4)
        .collect();
    if kept.is_empty() {
        "branch".into()
    } else {
        kept.join("-")
    }
}

fn ranges_meet(a: (u32, u32), b: (u32, u32), slack: u32) -> bool {
    let (a0, a1) = (a.0.saturating_sub(slack), a.0 + a.1.max(1) + slack);
    let (b0, b1) = (b.0, b.0 + b.1.max(1));
    a0 < b1 && b0 < a1
}

/// Whether the later commit `b` builds on the earlier `a`.
fn depends(a: &CommitInfo, b: &CommitInfo) -> bool {
    if b.uses.iter().any(|u| a.defines.contains(u)) {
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
        let (mut defines, mut uses) = (BTreeSet::new(), BTreeSet::new());
        for f in &files {
            let p = suggest::parse(f);
            let mut t = Touched::default();
            for h in &f.hunks {
                t.merge(&suggest::touched(&p, h));
            }
            defines.extend(t.defines());
            uses.extend(t.uses.iter().cloned());
            touched.push(t);
        }
        infos.push(CommitInfo {
            hash: hash.trim().to_string(),
            subject: subject.to_string(),
            files,
            touched,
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
            if depends(&infos[i], &infos[j]) {
                g.union(i, j);
            }
        }
    }
    Ok(g.sets()
        .into_iter()
        .map(|set| BranchSuggestion {
            name: branch_name(&infos[set[0]].subject),
            commits: set.iter().map(|&i| infos[i].hash.clone()).collect(),
        })
        .collect())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn branch_names_drop_verbs_and_split_camel_case() {
        assert_eq!(
            branch_name("Add highlightMatch to search.ts"),
            "highlight-match-search"
        );
        assert_eq!(
            branch_name("Search box using helper"),
            "search-box-using-helper"
        );
        assert_eq!(branch_name("Fix: the footer"), "footer");
        assert_eq!(branch_name("Update"), "branch");
    }
}
