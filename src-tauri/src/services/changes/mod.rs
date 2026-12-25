//! Changes: the working tree's status, per-file diffs split into staged and unstaged hunks, and
//! staging of whole files, hunks or single lines. With it comes the commit engine behind Suggest and
//! Suggest split ([`engine`], which writes every commit message) and the code reading it needs
//! ([`reading`], [`symbols`], [`facts`]). See `README.md`.
//!
//! Line staging builds a patch from the same diff the UI showed and feeds it to
//! `git apply --cached`. Staging works on the unstaged diff (index -> work tree), unstaging
//! applies the staged diff (HEAD -> index) in reverse. In both cases the side of the patch that
//! must match the index is left untouched, so the original hunk positions stay valid.

pub mod bounded;
pub mod contents;
pub mod discard;
pub mod engine;
pub mod facts;
pub mod imports;
pub mod reading;
pub mod receipt;
pub mod symbols;

use std::collections::HashSet;

use serde::{Deserialize, Serialize};

use crate::core::repo_ctx::RepoCtx;
use crate::core::saved::{self, Read};
use crate::services::history::numstat::{self, LineCount};

/// Lines of an untracked file are counted up to this many.
const MAX_COUNTED: u32 = 5000;

/// A changed file in the working tree or the index.
#[derive(Serialize, Deserialize, Debug, Clone, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct FileStatus {
    /// The path, relative to the repository root.
    pub path: String,
    /// The path before a rename or copy.
    pub old_path: Option<String>,
    /// Index status letter from `git status`, `.` when unchanged.
    pub index: String,
    /// Work tree status letter, `.` when unchanged.
    pub worktree: String,
    /// Not tracked by git.
    pub untracked: bool,
    /// Has unresolved merge conflicts.
    pub conflicted: bool,
    /// `none`, `partial` or `all`: how much of the file's change is staged.
    pub staged: String,
    /// Staged plus unstaged lines; untracked files count as all added.
    pub lines: Option<LineCount>,
}

/// The changed files for the window (see [`status`]).
pub const STATUS: Read<Vec<FileStatus>> = Read {
    domain: "status",
    basis: saved::no_basis,
    ask: |ctx, _| status(ctx),
};

/// The changed files (`git status --porcelain=v2`), untracked ones included.
pub fn status(ctx: &RepoCtx) -> Result<Vec<FileStatus>, String> {
    let out = ctx.run(
        &["status", "--porcelain=v2", "-z", "--untracked-files=all"],
    )?;
    let mut records = out.split('\0').filter(|r| !r.is_empty());
    let mut files = Vec::new();
    while let Some(rec) = records.next() {
        // The kind and one space; a name may start with a space too.
        let Some((kind, rest)) = rec.split_once(' ') else { continue };
        let entry = match kind {
            "1" => {
                let f: Vec<&str> = rest.splitn(8, ' ').collect();
                (f.len() == 8).then(|| (f[0], f[7].to_string(), None, false))
            }
            "2" => {
                let f: Vec<&str> = rest.splitn(9, ' ').collect();
                let old = records.next().map(str::to_string);
                (f.len() == 9).then(|| (f[0], f[8].to_string(), old, false))
            }
            "u" => {
                let f: Vec<&str> = rest.splitn(10, ' ').collect();
                (f.len() == 10).then(|| (f[0], f[9].to_string(), None, true))
            }
            "?" => {
                files.push(FileStatus {
                    path: rest.to_string(),
                    old_path: None,
                    index: ".".into(),
                    worktree: "?".into(),
                    untracked: true,
                    conflicted: false,
                    staged: "none".into(),
                    lines: None,
                });
                None
            }
            _ => None,
        };
        let Some((xy, path, old_path, conflicted)) = entry else {
            continue;
        };
        let mut xy = xy.chars();
        let index = xy.next().unwrap_or('.');
        let worktree = xy.next().unwrap_or('.');
        let staged = match (index != '.', worktree != '.') {
            _ if conflicted => "none",
            (true, false) => "all",
            (true, true) => "partial",
            _ => "none",
        };
        files.push(FileStatus {
            path,
            old_path,
            index: index.to_string(),
            worktree: worktree.to_string(),
            untracked: false,
            conflicted,
            staged: staged.into(),
            lines: None,
        });
    }
    add_line_counts(ctx, &mut files);
    files.sort_by_key(|f| f.path.to_lowercase());
    Ok(files)
}

/// Fills `lines` from the staged and unstaged numstat; untracked files are counted from disk.
fn add_line_counts(ctx: &RepoCtx, files: &mut [FileStatus]) {
    let stat = |args: &[&str]| {
        ctx.try_run(args)
            .map(|o| numstat::parse(&o))
            .unwrap_or_default()
    };
    let staged = stat(&["diff", "--cached", "-M", "--numstat", "-z", "--no-ext-diff"]);
    let unstaged = stat(&["diff", "--numstat", "-z", "--no-ext-diff"]);
    for f in files.iter_mut() {
        f.lines = if f.untracked {
            Some(numstat::untracked(&ctx.path().join(&f.path), MAX_COUNTED))
        } else {
            match (staged.get(&f.path), unstaged.get(&f.path)) {
                (None, None) => None,
                (a, b) => Some(
                    a.copied()
                        .unwrap_or_default()
                        .plus(b.copied().unwrap_or_default()),
                ),
            }
        };
    }
}

/// One file of a commit, compared with the commit's first parent (or nothing, for a root commit).
#[derive(Serialize, Debug)]
#[serde(rename_all = "camelCase")]
pub struct CommitFileDiff {
    /// The file's path in the commit.
    pub path: String,
    /// The diff.
    pub section: Section,
    /// False when the content is not UTF-8 text.
    pub text: bool,
    /// Set for merge commits: the parent the diff is against.
    pub first_parent: Option<String>,
}

/// The diff of one file of a commit against its parent (`old_path` for renames).
pub fn commit_file_diff(
    ctx: &RepoCtx,
    hash: &str,
    path: &str,
    old_path: Option<&str>,
) -> Result<CommitFileDiff, String> {
    let line = ctx.run(&["rev-list", "--parents", "-n", "1", hash, "--"])?;
    let parents: Vec<&str> = line.split_whitespace().skip(1).collect();
    let mut paths = vec![path];
    if let Some(old) = old_path.filter(|o| *o != path) {
        paths.push(old);
    }
    let mut args: Vec<&str> = match parents.first() {
        None => vec![
            "diff-tree",
            "-p",
            "--root",
            "--no-commit-id",
            "--no-ext-diff",
            "--no-color",
            "-U3",
            hash,
        ],
        Some(p) => vec!["diff", "--no-ext-diff", "--no-color", "-U3", "-M", p, hash],
    };
    let paths: Vec<String> = paths.iter().map(|p| literal(p)).collect();
    args.push("--");
    args.extend(paths.iter().map(String::as_str));
    let mut raw = ctx.run_raw(&args)?;
    // A stash keeps its untracked files in a third parent, which has no parent of its own.
    if raw.is_empty() && parents.len() == 3 && crate::services::history::graph::is_stash(ctx, hash) {
        let mut untracked = vec![
            "diff-tree",
            "-p",
            "--root",
            "--no-commit-id",
            "--no-ext-diff",
            "--no-color",
            "-U3",
            parents[2],
            "--",
        ];
        untracked.extend(paths.iter().map(String::as_str));
        raw = ctx.run_raw(&untracked)?;
    }
    let (section, text) = match String::from_utf8(raw) {
        Ok(t) => (parse_diff(&t), true),
        Err(_) => (Section::default(), false),
    };
    Ok(CommitFileDiff {
        path: path.to_string(),
        text,
        first_parent: (parents.len() > 1).then(|| parents[0].to_string()),
        section,
    })
}

/// One line of a hunk.
#[derive(Serialize, Debug, Clone, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct DiffLine {
    /// ` ` context, `+` added, `-` removed.
    pub kind: char,
    /// The text without the leading marker.
    pub text: String,
    /// Line number in the old file; None for added lines.
    pub old_no: Option<u32>,
    /// Line number in the new file; None for removed lines.
    pub new_no: Option<u32>,
    /// Followed by "\ No newline at end of file".
    pub no_newline: bool,
    /// Characters left out at the end of a very long line (see [`bounded`]).
    pub cut: usize,
}

/// A hunk of a diff.
#[derive(Serialize, Debug, Clone)]
#[serde(rename_all = "camelCase")]
pub struct Hunk {
    /// Fingerprint of the header and lines; selections must name it, so a selection made on
    /// an older version of the diff is refused instead of staging the wrong lines.
    pub id: String,
    /// The `@@ -a,b +c,d @@` line.
    pub header: String,
    /// First line in the old file.
    pub old_start: u32,
    /// Lines in the old file.
    pub old_count: u32,
    /// First line in the new file.
    pub new_start: u32,
    /// Lines in the new file.
    pub new_count: u32,
    /// The lines, context included.
    pub lines: Vec<DiffLine>,
}

/// The staged or unstaged half of a file's changes.
#[derive(Serialize, Debug, Default)]
#[serde(rename_all = "camelCase")]
pub struct Section {
    /// The `diff --git` header block, reused when building patches.
    #[serde(skip)]
    pub header: Vec<String>,
    /// The hunks.
    pub hunks: Vec<Hunk>,
    /// Binary content: no hunks.
    pub binary: bool,
    /// Lines left out at the end (see [`bounded`]). The last hunk may be cut short.
    pub more_lines: usize,
}

/// A changed file's staged and unstaged diffs, for line staging.
#[derive(Serialize, Debug)]
#[serde(rename_all = "camelCase")]
pub struct FileDiff {
    /// The file's path.
    pub path: String,
    /// Changes in the index against HEAD.
    pub staged: Section,
    /// Changes in the work tree against the index.
    pub unstaged: Section,
    /// The file is untracked (its content shows as unstaged additions).
    pub untracked: bool,
    /// A large new file that was not read, with its size in bytes (see [`bounded`]).
    pub ask_first: Option<u64>,
    /// False for binary or non-UTF-8 content: only whole-file staging is offered.
    pub line_staging: bool,
}

/// A hunk's id: a hash of its header and lines.
fn fingerprint(h: &Hunk) -> String {
    use std::hash::{Hash, Hasher};
    let mut hasher = std::collections::hash_map::DefaultHasher::new();
    (h.old_start, h.old_count, h.new_start, h.new_count).hash(&mut hasher);
    for l in &h.lines {
        // Ignore CR so an untracked CRLF file matches git's view of it after `git add -N`.
        (l.kind, l.text.trim_end_matches('\r'), l.no_newline).hash(&mut hasher);
    }
    format!("{:016x}", hasher.finish())
}

/// Set a finished hunk's id.
fn finish_hunk(mut h: Hunk) -> Hunk {
    h.id = fingerprint(&h);
    h
}

/// Parse `12,3` (or `12`, a count of 1) from a hunk header.
fn parse_range(s: &str) -> (u32, u32) {
    match s.split_once(',') {
        Some((a, b)) => (a.parse().unwrap_or(0), b.parse().unwrap_or(0)),
        None => (s.parse().unwrap_or(0), 1),
    }
}

/// The old start, old count, new start and new count of an `@@` line.
fn parse_hunk_header(line: &str) -> Option<(u32, u32, u32, u32)> {
    let inner = line.strip_prefix("@@ ")?;
    let end = inner.find(" @@")?;
    let mut parts = inner[..end].split(' ');
    let (os, oc) = parse_range(parts.next()?.strip_prefix('-')?);
    let (ns, nc) = parse_range(parts.next()?.strip_prefix('+')?);
    Some((os, oc, ns, nc))
}

/// Parse the output of `git diff` for a single file.
pub fn parse_diff(out: &str) -> Section {
    let mut section = Section::default();
    let mut current: Option<Hunk> = None;
    let (mut old_no, mut new_no) = (0u32, 0u32);
    let mut lines: Vec<&str> = out.split('\n').collect();
    if lines.last() == Some(&"") {
        lines.pop();
    }
    for line in lines {
        if let Some((os, oc, ns, nc)) = parse_hunk_header(line) {
            if let Some(h) = current.take() {
                section.hunks.push(finish_hunk(h));
            }
            old_no = os;
            new_no = ns;
            current = Some(Hunk {
                id: String::new(),
                header: line.to_string(),
                old_start: os,
                old_count: oc,
                new_start: ns,
                new_count: nc,
                lines: Vec::new(),
            });
            continue;
        }
        match current.as_mut() {
            None => {
                if line.starts_with("Binary files ") || line == "GIT binary patch" {
                    section.binary = true;
                }
                section.header.push(line.to_string());
            }
            Some(h) => {
                let kind = line.chars().next().unwrap_or(' ');
                let text = line.get(1..).unwrap_or("").to_string();
                match kind {
                    '\\' => {
                        if let Some(last) = h.lines.last_mut() {
                            last.no_newline = true;
                        }
                    }
                    '+' => {
                        h.lines.push(DiffLine {
                            kind,
                            text,
                            old_no: None,
                            new_no: Some(new_no),
                            no_newline: false,
                            cut: 0,
                        });
                        new_no += 1;
                    }
                    '-' => {
                        h.lines.push(DiffLine {
                            kind,
                            text,
                            old_no: Some(old_no),
                            new_no: None,
                            no_newline: false,
                            cut: 0,
                        });
                        old_no += 1;
                    }
                    _ => {
                        h.lines.push(DiffLine {
                            kind: ' ',
                            text,
                            old_no: Some(old_no),
                            new_no: Some(new_no),
                            no_newline: false,
                            cut: 0,
                        });
                        old_no += 1;
                        new_no += 1;
                    }
                }
            }
        }
    }
    if let Some(h) = current {
        section.hunks.push(finish_hunk(h));
    }
    section
}

/// A path for git's command line that means this one file: a file may be called `*` or `:/`, which
/// git would take for a pattern.
pub(crate) fn literal(path: &str) -> String {
    format!(":(literal){path}")
}

/// `git diff` arguments for one path, staged (`cached`) or not.
fn diff_args(cached: bool, path: &str) -> Vec<&str> {
    let mut args = vec!["diff", "--no-ext-diff", "--no-color", "-U3"];
    if cached {
        args.push("--cached");
    }
    args.extend(["--", path]);
    args
}

/// Diff text for one side; `None` when the output is not valid UTF-8.
fn diff_text(ctx: &RepoCtx, cached: bool, path: &str) -> Result<Option<String>, String> {
    let raw = ctx.run_raw(&diff_args(cached, &literal(path)))?;
    Ok(String::from_utf8(raw).ok())
}

/// A hunk header range: `start`, or `start,count` unless the count is 1.
fn count_header(start: u32, count: u32) -> String {
    if count == 1 {
        format!("{start}")
    } else {
        format!("{start},{count}")
    }
}

/// An untracked file shown as one all-added hunk, laid out the way `git diff` would show it
/// after `git add -N`, so selections made on it map onto git's hunk.
fn untracked_section(ctx: &RepoCtx, path: &str) -> Result<(Section, bool), String> {
    let file = ctx.path().join(path);
    let cannot = |e| format!("Cannot read {path}: {e}");
    let mut section = Section::default();
    if bounded::is_binary(&file).map_err(cannot)? {
        section.binary = true;
        return Ok((section, false));
    }
    let Ok(text) = String::from_utf8(std::fs::read(&file).map_err(cannot)?) else {
        return Ok((section, false));
    };
    if text.is_empty() {
        return Ok((section, true));
    }
    let no_newline = !text.ends_with('\n');
    let mut lines: Vec<DiffLine> = text
        .strip_suffix('\n')
        .unwrap_or(&text)
        .split('\n')
        .enumerate()
        .map(|(i, l)| DiffLine {
            kind: '+',
            text: l.to_string(),
            old_no: None,
            new_no: Some(i as u32 + 1),
            no_newline: false,
            cut: 0,
        })
        .collect();
    if let Some(last) = lines.last_mut() {
        last.no_newline = no_newline;
    }
    let n = lines.len() as u32;
    section.hunks.push(finish_hunk(Hunk {
        id: String::new(),
        header: format!("@@ -0,0 +{} @@", count_header(1, n)),
        old_start: 0,
        old_count: 0,
        new_start: 1,
        new_count: n,
        lines,
    }));
    Ok((section, true))
}

/// The staged and unstaged diffs of one file; untracked files diff against nothing.
pub fn file_diff(ctx: &RepoCtx, path: &str, untracked: bool) -> Result<FileDiff, String> {
    let mut line_staging = true;
    let staged = if untracked {
        Section::default()
    } else {
        match diff_text(ctx, true, path)? {
            Some(t) => parse_diff(&t),
            None => {
                line_staging = false;
                Section::default()
            }
        }
    };
    let unstaged = if untracked {
        let (s, ok) = untracked_section(ctx, path)?;
        line_staging &= ok;
        s
    } else {
        match diff_text(ctx, false, path)? {
            Some(t) => parse_diff(&t),
            None => {
                line_staging = false;
                Section::default()
            }
        }
    };
    Ok(FileDiff {
        path: path.to_string(),
        line_staging: line_staging && !staged.binary && !unstaged.binary,
        staged,
        unstaged,
        untracked,
        ask_first: None,
    })
}

/// Lines chosen in one hunk for staging or unstaging.
#[derive(Deserialize, Debug, Clone)]
#[serde(rename_all = "camelCase")]
pub struct Selection {
    /// Index of the hunk in the section as the UI received it.
    pub hunk: usize,
    /// The hunk `id` the UI saw; the request is refused if the diff changed since.
    pub id: String,
    /// Indices into the hunk's `lines`; context lines are ignored.
    #[serde(default)]
    pub lines: Vec<usize>,
    /// Every line of the hunk, also those the UI has not shown yet (see [`bounded`]).
    #[serde(default)]
    pub whole: bool,
}

/// Build a patch that applies only the selected lines.
///
/// `reverse` is for unstaging: the patch is then applied with `git apply -R`.
/// Forward: unselected `-` lines become context, unselected `+` lines are dropped.
/// Reverse: unselected `+` lines become context, unselected `-` lines are dropped.
pub fn build_patch(
    section: &Section,
    picks: &[(&Hunk, HashSet<usize>)],
    reverse: bool,
    path: &str,
) -> String {
    let total_changes: usize = section
        .hunks
        .iter()
        .flat_map(|h| h.lines.iter())
        .filter(|l| l.kind != ' ')
        .count();
    let picked_changes: usize = picks
        .iter()
        .map(|(h, set)| {
            set.iter()
                .filter(|&&i| h.lines.get(i).is_some_and(|l| l.kind != ' '))
                .count()
        })
        .sum();
    let partial = picked_changes < total_changes;

    let mut out = String::new();
    for line in &section.header {
        // A partial change can't create or delete the file; turn it into a modification.
        if partial && !reverse && line.starts_with("deleted file mode") {
            continue;
        }
        if partial && reverse && line.starts_with("new file mode") {
            continue;
        }
        if partial && !reverse && line == "+++ /dev/null" {
            out.push_str(&format!("+++ b/{path}\n"));
            continue;
        }
        if partial && reverse && line == "--- /dev/null" {
            out.push_str(&format!("--- a/{path}\n"));
            continue;
        }
        out.push_str(line);
        out.push('\n');
    }

    let mut delta: i64 = 0;
    for (hunk, set) in picks {
        let mut body = String::new();
        let (mut old_count, mut new_count) = (0u32, 0u32);
        let mut changes = 0;
        for (i, l) in hunk.lines.iter().enumerate() {
            let selected = set.contains(&i);
            let emit = match (l.kind, selected, reverse) {
                (' ', _, _) => Some(' '),
                ('+', true, _) => Some('+'),
                ('-', true, _) => Some('-'),
                ('+', false, true) => Some(' '),
                ('-', false, false) => Some(' '),
                _ => None,
            };
            let Some(k) = emit else { continue };
            if k != ' ' {
                changes += 1;
            }
            if k != '+' {
                old_count += 1;
            }
            if k != '-' {
                new_count += 1;
            }
            body.push(k);
            body.push_str(&l.text);
            body.push('\n');
            if l.no_newline {
                body.push_str("\\ No newline at end of file\n");
            }
        }
        if changes == 0 {
            continue;
        }
        // The side that has to match the index keeps its original start line.
        let (old_start, new_start) = if reverse {
            let ns = hunk.new_start as i64;
            let os = if old_count == 0 {
                ns - delta - 1
            } else {
                ns - delta
            };
            (os.max(0), ns)
        } else {
            let os = hunk.old_start as i64;
            let ns = if new_count == 0 {
                os + delta - 1
            } else {
                os + delta
            };
            (os, ns.max(0))
        };
        delta += new_count as i64 - old_count as i64;
        out.push_str(&format!(
            "@@ -{old_start},{old_count} +{new_start},{new_count} @@\n"
        ));
        out.push_str(&body);
    }
    out
}

/// Stage (`section == "unstaged"`) or unstage (`section == "staged"`) the selected lines.
pub fn apply_lines(
    ctx: &RepoCtx,
    path: &str,
    untracked: bool,
    section: &str,
    selections: &[Selection],
) -> Result<(), String> {
    let _lane = ctx.write_lane();
    let reverse = match section {
        "unstaged" => false,
        "staged" => true,
        _ => return Err(format!("Unknown section {section}")),
    };
    // New files need an index entry before parts of them can be staged.
    let intent_to_add = untracked && !reverse;
    if intent_to_add {
        ctx.run(&["add", "-N", "--", &literal(path)])?;
    }
    let result = (|| {
        let text = diff_text(ctx, reverse, path)?
            .ok_or("This file is not UTF-8 text; stage it as a whole")?;
        let parsed = parse_diff(&text);
        if parsed.binary {
            return Err("Binary files can only be staged as a whole".to_string());
        }
        let mut picks = Vec::new();
        for s in selections {
            let hunk = parsed
                .hunks
                .get(s.hunk)
                .filter(|h| h.id == s.id)
                .ok_or("The file changed since it was shown. Refresh and try again.")?;
            let lines: HashSet<usize> = if s.whole {
                (0..hunk.lines.len()).collect()
            } else {
                s.lines.iter().copied().collect()
            };
            picks.push((hunk, lines));
        }
        let patch = build_patch(&parsed, &picks, reverse, path);
        if !patch.contains("\n@@ ") {
            return Ok(());
        }
        let mut args = vec!["apply", "--cached", "--whitespace=nowarn"];
        if reverse {
            args.push("-R");
        }
        args.push("-");
        ctx.run_with_input(&args, patch.as_bytes()).map(|_| ())
    })();
    if result.is_err() && intent_to_add {
        let _ = ctx.run(&["reset", "-q", "--", &literal(path)]);
    }
    result
}

/// Stage whole files. A path that is in neither the work tree nor the index is a deletion that
/// is staged already; `git add` would fail on it ("pathspec did not match"), so it is skipped.
pub fn stage_files(ctx: &RepoCtx, paths: &[String]) -> Result<(), String> {
    let _lane = ctx.write_lane();
    if paths.is_empty() {
        return Ok(());
    }
    let all: Vec<String> = paths.iter().map(|p| literal(p)).collect();
    let mut ls = vec!["ls-files", "-z", "--"];
    ls.extend(all.iter().map(String::as_str));
    let listed = ctx.run(&ls)?;
    let in_index: std::collections::HashSet<&str> = listed.split('\0').filter(|p| !p.is_empty()).collect();
    let paths: Vec<String> = paths
        .iter()
        .filter(|p| in_index.contains(p.as_str()) || ctx.path().join(p).symlink_metadata().is_ok())
        .map(|p| literal(p))
        .collect();
    if paths.is_empty() {
        return Ok(());
    }
    let mut args = vec!["add", "-A", "--"];
    args.extend(paths.iter().map(String::as_str));
    ctx.run(&args).map(|_| ())
}

/// Unstage whole files (`git reset -q -- <paths>`).
pub fn unstage_files(ctx: &RepoCtx, paths: &[String]) -> Result<(), String> {
    let _lane = ctx.write_lane();
    if paths.is_empty() {
        return Ok(());
    }
    let paths: Vec<String> = paths.iter().map(|p| literal(p)).collect();
    let mut args = vec!["reset", "-q", "--"];
    args.extend(paths.iter().map(String::as_str));
    ctx.run(&args).map(|_| ())
}

/// Commit the index. Returns the new commit's hash.
pub fn commit(ctx: &RepoCtx, message: &str) -> Result<String, String> {
    let _lane = ctx.write_lane();
    if message.trim().is_empty() {
        return Err("Write a commit message first".into());
    }
    ctx.run_with_input(
        &["commit", "--cleanup=whitespace", "-F", "-"],
        message.as_bytes(),
    )?;
    ctx.run(&["rev-parse", "HEAD"]).map(|h| h.trim().to_string())
}

#[cfg(test)]
mod tests {
    use super::*;

    const DIFF: &str = "diff --git a/f.txt b/f.txt\nindex 1111111..2222222 100644\n--- a/f.txt\n+++ b/f.txt\n@@ -1,4 +1,4 @@\n a\n-b\n+B\n c\n-d\n+D\n";

    #[test]
    fn parses_hunks_and_line_numbers() {
        let s = parse_diff(DIFF);
        assert_eq!(s.header.len(), 4);
        assert_eq!(s.hunks.len(), 1);
        let h = &s.hunks[0];
        assert_eq!(
            (h.old_start, h.old_count, h.new_start, h.new_count),
            (1, 4, 1, 4)
        );
        let kinds: String = h.lines.iter().map(|l| l.kind).collect();
        assert_eq!(kinds, " -+ -+");
        assert_eq!(h.lines[2].new_no, Some(2));
        assert_eq!(h.lines[4].old_no, Some(4));
    }

    #[test]
    fn single_line_ranges_and_no_newline_marker() {
        let s =
            parse_diff("--- a/x\n+++ b/x\n@@ -1 +1 @@\n-old\n\\ No newline at end of file\n+new\n");
        let h = &s.hunks[0];
        assert_eq!((h.old_count, h.new_count), (1, 1));
        assert!(h.lines[0].no_newline);
        assert!(!h.lines[1].no_newline);
    }

    #[test]
    fn forward_patch_keeps_only_selected_lines() {
        let s = parse_diff(DIFF);
        let picks = vec![(&s.hunks[0], HashSet::from([1, 2]))];
        let p = build_patch(&s, &picks, false, "f.txt");
        assert!(p.ends_with("@@ -1,4 +1,4 @@\n a\n-b\n+B\n c\n d\n"), "{p}");
    }

    #[test]
    fn reverse_patch_turns_unselected_additions_into_context() {
        let s = parse_diff(DIFF);
        let picks = vec![(&s.hunks[0], HashSet::from([5]))];
        let p = build_patch(&s, &picks, true, "f.txt");
        assert!(p.ends_with("@@ -1,3 +1,4 @@\n a\n B\n c\n+D\n"), "{p}");
    }

    #[test]
    fn untracked_header_matches_git() {
        assert_eq!(count_header(1, 1), "1");
        assert_eq!(count_header(1, 3), "1,3");
    }
}
