//! Rule-based grouping: splitting uncommitted changes into several commits, and suggesting
//! branches for the resplit board.
//!
//! The changes against HEAD are read with zero context, so every hunk can be committed on its
//! own: a commit's version of a file is HEAD's text with the hunks of that commit and the
//! commits before it applied (`suggest::apply_hunks`).

use std::collections::{BTreeSet, HashMap, HashSet};
use std::path::Path;

use serde::{Deserialize, Serialize};

use crate::changes::{DiffLine, Hunk};
use crate::git;
use crate::reshape::current_branch;
use crate::suggest::{
    self, EMPTY_TREE, FileChange, FileSummary, Groups, Status, Touched, dir_of, is_docs, is_test,
    tested_stem,
};
use crate::symbols;
use crate::undo::{self, RefChange};

/// Lines of a hunk sent for display.
const PREVIEW_LINES: usize = 60;

/// One piece of the changes that can go into a commit: a hunk, or a whole file (new, deleted,
/// binary, or a mode change).
#[derive(Serialize, Debug, Clone)]
#[serde(rename_all = "camelCase")]
pub struct Unit {
    pub id: String,
    pub path: String,
    /// `added`, `deleted` or `modified`.
    pub status: &'static str,
    pub whole: bool,
    /// What it touches: "highlightMatch (new)", "pick, template", or "lines 12-18".
    pub label: String,
    pub lines: Vec<DiffLine>,
    /// Lines left out of `lines`.
    pub more_lines: usize,
    pub added: usize,
    pub removed: usize,
    /// Names this unit defines.
    pub defines: Vec<String>,
    /// Names defined by other units that this one uses.
    pub uses: Vec<String>,
}

#[derive(Serialize, Debug, Clone)]
#[serde(rename_all = "camelCase")]
pub struct ProposedGroup {
    pub summary: String,
    pub description: String,
    pub units: Vec<String>,
}

#[derive(Serialize, Debug)]
#[serde(rename_all = "camelCase")]
pub struct Proposal {
    pub units: Vec<Unit>,
    pub groups: Vec<ProposedGroup>,
}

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

fn label_for(t: &Touched, h: Option<&Hunk>) -> String {
    let mut parts: Vec<String> = Vec::new();
    parts.extend(t.added.iter().map(|(_, n)| format!("{n} (new)")));
    parts.extend(t.changed.iter().map(|(_, n)| n.clone()));
    parts.extend(t.removed.iter().map(|(_, n)| format!("{n} (removed)")));
    if parts.len() > 3 {
        let more = parts.len() - 2;
        parts.truncate(2);
        parts.push(format!("{more} more"));
    }
    if !parts.is_empty() {
        return parts.join(", ");
    }
    match h {
        Some(h) if h.new_count > 0 => {
            let end = h.new_start + h.new_count - 1;
            if end == h.new_start {
                format!("line {}", h.new_start)
            } else {
                format!("lines {}-{end}", h.new_start)
            }
        }
        Some(h) => format!("removed lines after {}", h.new_start),
        None => String::new(),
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
        files.push(FileChange {
            path: path.to_string(),
            old_path: None,
            status: Status::Added,
            whole,
            hunks: if whole {
                Vec::new()
            } else {
                vec![whole_add_hunk(&text)]
            },
            old_text: String::new(),
            new_text: text,
        });
    }
    // Mode changes have no hunks.
    for f in &mut files {
        if f.hunks.is_empty() {
            f.whole = true;
        }
    }
    files.sort_by(|a, b| a.path.cmp(&b.path));
    Ok((head, files))
}

fn pieces(repo: &Path, files: &[FileChange]) -> Vec<Piece> {
    let mut out = Vec::new();
    for (fi, f) in files.iter().enumerate() {
        let parsed = suggest::parse(f);
        let per_hunk: Vec<Touched> = f
            .hunks
            .iter()
            .map(|h| suggest::touched(&parsed, h))
            .collect();
        let counts = |h: &Hunk| {
            (
                h.lines.iter().filter(|l| l.kind == '+').count(),
                h.lines.iter().filter(|l| l.kind == '-').count(),
            )
        };
        if f.whole || f.status != Status::Modified {
            let mut t = Touched::default();
            for x in &per_hunk {
                t.merge(x);
            }
            let size = std::fs::metadata(repo.join(&f.path))
                .map(|m| m.len())
                .unwrap_or(0)
                .to_string();
            let body: String = f.hunks.iter().map(hunk_text).collect();
            let lines: Vec<DiffLine> = f
                .hunks
                .iter()
                .flat_map(|h| h.lines.iter().cloned())
                .collect();
            let (added, removed) = f
                .hunks
                .iter()
                .map(counts)
                .fold((0, 0), |a, b| (a.0 + b.0, a.1 + b.1));
            let label = match f.status {
                Status::Deleted => "deleted".to_string(),
                _ if f.whole && f.hunks.is_empty() && f.status == Status::Modified => {
                    "mode or binary change".into()
                }
                _ if f.whole => "binary or non-text file".into(),
                _ => label_for(&t, None),
            };
            out.push(Piece {
                unit: Unit {
                    id: hash_id(&[&f.path, status_word(f.status), "file", &size, &body]),
                    path: f.path.clone(),
                    status: status_word(f.status),
                    whole: true,
                    label: if label.is_empty() {
                        "new file".into()
                    } else {
                        label
                    },
                    more_lines: lines.len().saturating_sub(PREVIEW_LINES),
                    lines: lines.into_iter().take(PREVIEW_LINES).collect(),
                    added,
                    removed,
                    defines: t.defines(),
                    uses: Vec::new(),
                },
                file: fi,
                hunk: None,
                touched: t,
            });
            continue;
        }
        for (hi, (h, t)) in f.hunks.iter().zip(per_hunk).enumerate() {
            let (added, removed) = counts(h);
            out.push(Piece {
                unit: Unit {
                    id: hash_id(&[&f.path, "hunk", &hunk_text(h)]),
                    path: f.path.clone(),
                    status: "modified",
                    whole: false,
                    label: label_for(&t, Some(h)),
                    more_lines: h.lines.len().saturating_sub(PREVIEW_LINES),
                    lines: h.lines.iter().take(PREVIEW_LINES).cloned().collect(),
                    added,
                    removed,
                    defines: t.defines(),
                    uses: Vec::new(),
                },
                file: fi,
                hunk: Some(hi),
                touched: t,
            });
        }
fn status_word(b: &Block, files: &[FileChange]) -> &'static str {
    if !b.file_block {
        return "modified";
    }
    // Keep only the uses that point at another unit's definitions.
    let defined: HashMap<String, usize> = out
        .iter()
        .enumerate()
        .flat_map(|(i, p)| p.unit.defines.iter().map(move |d| (d.clone(), i)))
        .collect();
    for (i, p) in out.iter_mut().enumerate() {
        p.unit.uses = p
            .touched
            .uses
            .iter()
            .filter(|u| defined.get(*u).is_some_and(|&j| j != i))
            .cloned()
            .collect();
    match files[b.file].status {
        Status::Added => "added",
        Status::Deleted => "deleted",
        _ => "modified",
    }
    out
}

/// Files whose hunks are grouped by folder rather than by symbols: configuration, lock files.
fn plain(path: &str) -> bool {
    !symbols::supported(path) || path.to_ascii_lowercase().ends_with(".json")
}

/// Group the pieces: a file's hunks stay together, a hunk using a name defined in another goes
/// with it, tests go with the code they test, configuration files group by folder, and docs
/// go together. Everything else stays apart, so unrelated folders separate.
fn group(pieces: &[Piece], files: &[FileChange]) -> Vec<Vec<usize>> {
    let mut g = Groups::new(pieces.len());
    let mut first_of_file: HashMap<usize, usize> = HashMap::new();
    for (i, p) in pieces.iter().enumerate() {
        match first_of_file.get(&p.file) {
            Some(&j) => g.union(i, j),
            None => {
                first_of_file.insert(p.file, i);
            }
        }
    }
    let defined: HashMap<&str, usize> = pieces
        .iter()
        .enumerate()
        .flat_map(|(i, p)| p.unit.defines.iter().map(move |d| (d.as_str(), i)))
        .collect();
    for (i, p) in pieces.iter().enumerate() {
        for u in &p.unit.uses {
            if let Some(&j) = defined.get(u.as_str()) {
                g.union(i, j);
            }
        }
    }
    // Tests: with the code whose names they use, else with the file of the same stem.
    for (i, p) in pieces.iter().enumerate() {
        let path = &files[p.file].path;
        if !is_test(path) {
            continue;
        }
        let mut linked = false;
        for (j, q) in pieces.iter().enumerate() {
            if is_test(&files[q.file].path) {
                continue;
            }
            let names = q
                .touched
                .added
                .iter()
                .chain(&q.touched.changed)
                .map(|(_, n)| n.rsplit(['.', ':']).next().unwrap_or(n));
            if names.into_iter().any(|n| p.touched.uses.contains(n)) {
                g.union(i, j);
                linked = true;
            }
        }
        if !linked {
            let stem = tested_stem(path);
            if let Some((j, _)) = pieces.iter().enumerate().find(|(_, q)| {
                !is_test(&files[q.file].path)
                    && symbols::stem(&files[q.file].path).eq_ignore_ascii_case(&stem)
            }) {
                g.union(i, j);
            }
        }
    }
    let mut plain_dirs: HashMap<&str, usize> = HashMap::new();
    let mut docs: Option<usize> = None;
    for (i, p) in pieces.iter().enumerate() {
        let path = &files[p.file].path;
        if is_docs(path) {
            match docs {
                Some(j) => g.union(i, j),
                None => docs = Some(i),
            }
        } else if plain(path) {
            match plain_dirs.get(dir_of(path)) {
                Some(&j) => g.union(i, j),
                None => {
                    plain_dirs.insert(dir_of(path), i);
                }
            }
        }
    }
    let mut sets = g.sets();
    // Docs last.
    sets.sort_by_key(|s| s.iter().all(|&i| is_docs(&files[pieces[i].file].path)));
    sets
}

/// The message for a set of pieces, one file summary per file.
fn message_for(pieces: &[&Piece], files: &[FileChange]) -> suggest::Suggestion {
    let mut by_file: Vec<(usize, Touched, bool)> = Vec::new();
    for p in pieces {
        match by_file.iter_mut().find(|(f, _, _)| *f == p.file) {
            Some((_, t, whole)) => {
                t.merge(&p.touched);
                *whole |= p.hunk.is_none();
            }
            None => by_file.push((p.file, p.touched.clone(), p.hunk.is_none())),
        }
    }
    by_file.sort_by_key(|(f, _, _)| *f);
    let summaries: Vec<FileSummary> = by_file
        .into_iter()
        .map(|(f, touched, whole)| {
            let file = &files[f];
            FileSummary {
                path: file.path.clone(),
                old_path: file.old_path.clone(),
                status: if whole { file.status } else { Status::Modified },
                touched,
            }
        })
        .collect();
    suggest::message(&summaries)
}

/// How to split the uncommitted changes into commits.
pub fn propose(repo: &Path) -> Result<Proposal, String> {
    let (_, files) = read_changes(repo)?;
    if files.is_empty() {
        return Err("There are no uncommitted changes to split.".into());
    }
    let pieces = pieces(repo, &files);
    let groups = group(&pieces, &files)
        .into_iter()
        .map(|set| {
            let members: Vec<&Piece> = set.iter().map(|&i| &pieces[i]).collect();
            let m = message_for(&members, &files);
            ProposedGroup {
                summary: m.summary,
                description: m.description,
                units: members.iter().map(|p| p.unit.id.clone()).collect(),
            }
        })
        .collect();
    Ok(Proposal {
        units: pieces.into_iter().map(|p| p.unit).collect(),
        groups,
    })
}

/// The message suggested for a set of units, for a group edited by hand.
pub fn message_for_units(repo: &Path, ids: &[String]) -> Result<suggest::Suggestion, String> {
    let (_, files) = read_changes(repo)?;
    let pieces = pieces(repo, &files);
    let wanted: HashSet<&str> = ids.iter().map(String::as_str).collect();
    let members: Vec<&Piece> = pieces
        .iter()
        .filter(|p| wanted.contains(p.unit.id.as_str()))
        .collect();
    Ok(message_for(&members, &files))
}

/// Commit the groups one after another, as one undoable operation. Units left out stay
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
    let (head, files) = read_changes(repo)?;
    let pieces = pieces(repo, &files);
    let by_id: HashMap<&str, &Piece> = pieces.iter().map(|p| (p.unit.id.as_str(), p)).collect();
    for g in &groups {
        if g.units.iter().any(|u| !by_id.contains_key(u.as_str())) {
            return Err(
                "The changes changed since the split was proposed. Close it and open Split again."
                    .into(),
            );
        }
    }
    let branch = current_branch(repo).ok();
    let before = (head != EMPTY_TREE).then(|| head.clone());
    // Start from HEAD; what was staged before is replaced by the groups.
    if before.is_some() {
        git::run(repo, &["read-tree", "HEAD"])?;
    } else {
        git::run(repo, &["read-tree", "--empty"])?;
    }
    let mut committed: Vec<&Piece> = Vec::new();
    let mut made = 0usize;
    let mut failure: Option<String> = None;
    for g in &groups {
        let members: Vec<&Piece> = g.units.iter().map(|u| by_id[u.as_str()]).collect();
        let result = (|| {
            // Every piece of a touched file committed so far or in this group.
            let touched_files: HashSet<usize> = members.iter().map(|p| p.file).collect();
            let mut all: Vec<&Piece> = committed
                .iter()
                .copied()
                .filter(|p| touched_files.contains(&p.file))
                .collect();
            all.extend(members.iter().copied());
            stage_group(repo, &files, &members, &all)?;
            git::run_with_input(
                repo,
                &["commit", "-q", "--cleanup=strip", "-F", "-"],
                g.message.trim().as_bytes(),
            )
        })();
        match result {
            Ok(_) => {
                made += 1;
                committed.extend(members);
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
    let left = pieces.len() - committed.len();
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

/// Put one group's version of its files into the index. `all` holds every piece of those files
/// committed so far plus the group's own.
fn stage_group(
    repo: &Path,
    files: &[FileChange],
    members: &[&Piece],
    all: &[&Piece],
) -> Result<(), String> {
    let mut done: HashSet<usize> = HashSet::new();
    for p in members {
        if !done.insert(p.file) {
            continue;
        }
        let f = &files[p.file];
        if p.hunk.is_none() {
            if f.status == Status::Deleted {
                git::run(
                    repo,
                    &["rm", "--cached", "-q", "--ignore-unmatch", "--", &f.path],
                )?;
            } else {
                git::run(repo, &["add", "-f", "--", &f.path])?;
            }
            continue;
        }
        let mut hunks: Vec<&Hunk> = all
            .iter()
            .filter(|q| q.file == p.file)
            .filter_map(|q| q.hunk.map(|h| &f.hunks[h]))
            .collect();
        hunks.sort_by_key(|h| h.old_start);
        hunks.dedup_by(|a, b| std::ptr::eq(*a, *b));
        let text = suggest::apply_hunks(&f.old_text, &hunks);
        let blob = git::run_with_input(
            repo,
            &["hash-object", "-w", "--no-filters", "--stdin"],
            text.as_bytes(),
        )?;
        let staged = git::run(repo, &["ls-files", "-s", "--", &f.path])?;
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
                &format!("{mode},{},{}", blob.trim(), f.path),
            ],
        )?;
    }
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
