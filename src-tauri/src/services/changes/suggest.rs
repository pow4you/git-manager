//! Rule-based commit messages: a diff is read file by file, each changed line is mapped to the
//! definition around it (see `symbols`), and templates turn the result into a summary line
//! and a per-file description.

use std::collections::{BTreeSet, HashMap, HashSet};

use rayon::prelude::*;
use serde::Serialize;

use crate::core::repo_ctx::RepoCtx;
use crate::services::changes::{Hunk, parse_diff};
use crate::services::changes::facts::{self, Fact};
use crate::services::changes::symbols::{self, Symbol};

/// Git's empty tree, the base for a repository without commits.
pub const EMPTY_TREE: &str = "4b825dc642cb6eb9a060e54bf8d69288fbee4904";

/// Files larger than this are not parsed for symbols.
const MAX_PARSE: usize = 512 * 1024;

/// A suggested commit message.
#[derive(Serialize, Debug, Clone, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct Suggestion {
    /// The summary line.
    pub summary: String,
    /// The description; may be empty.
    pub description: String,
}

/// What a diff does to a file.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Status {
    /// A new file.
    Added,
    /// A deleted file.
    Deleted,
    /// A changed file.
    Modified,
    /// A renamed (possibly also changed) file.
    Renamed,
}

/// One file of a diff, with the text on both sides when it is text.
#[derive(Debug, Clone)]
pub struct FileChange {
    /// The path after the change.
    pub path: String,
    /// The path before a rename.
    pub old_path: Option<String>,
    /// Added, deleted, modified or renamed.
    pub status: Status,
    /// Binary, not UTF-8, or too large: only whole-file handling.
    pub whole: bool,
    /// The diff's hunks.
    pub hunks: Vec<Hunk>,
    /// The text before the change; empty when added or not text.
    pub old_text: String,
    /// The text after the change; empty when deleted or not text.
    pub new_text: String,
}

/// What one hunk (or a whole file) does to definitions.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct Touched {
    /// `(kind, name)`, in order of appearance.
    pub added: Vec<(&'static str, String)>,
    /// Definitions changed in place, `(kind, name)`.
    pub changed: Vec<(&'static str, String)>,
    /// Definitions removed, `(kind, name)`.
    pub removed: Vec<(&'static str, String)>,
    /// Identifiers on added lines.
    pub uses: BTreeSet<String>,
    /// Plain names of added or changed definitions that other files can use.
    pub public: BTreeSet<String>,
    /// What changed inside definitions changed in place (see `facts`), by name.
    pub facts: Vec<(String, Vec<Fact>)>,
    /// The names of all of them, in order of appearance.
    pub seen: Vec<String>,
}

impl Touched {
    /// Note where a name appears first.
    fn see(&mut self, name: &str) {
        if !self.seen.iter().any(|n| n == name) {
            self.seen.push(name.to_string());
        }
    }

    /// Add a symbol to a list unless a symbol of that name is there.
    fn push(list: &mut Vec<(&'static str, String)>, s: &Symbol) {
        if !list.iter().any(|(_, n)| *n == s.name) {
            list.push((s.kind, s.name.clone()));
        }
    }

    /// Add another hunk's findings, keeping first-seen order without repeats.
    pub fn merge(&mut self, other: &Touched) {
        for (k, n) in &other.added {
            if !self.added.iter().any(|(_, m)| m == n) {
                self.added.push((k, n.clone()));
            }
        }
        for (k, n) in &other.changed {
            if !self.changed.iter().any(|(_, m)| m == n) {
                self.changed.push((k, n.clone()));
            }
        }
        for (k, n) in &other.removed {
            if !self.removed.iter().any(|(_, m)| m == n) {
                self.removed.push((k, n.clone()));
            }
        }
        for n in &other.seen {
            self.see(n);
        }
        self.uses.extend(other.uses.iter().cloned());
        self.public.extend(other.public.iter().cloned());
        let gone: HashSet<String> = self
            .added
            .iter()
            .chain(&self.removed)
            .map(|(_, n)| n.clone())
            .collect();
        self.changed.retain(|(_, n)| !gone.contains(n));
    }

    /// Plain identifiers this defines: the last part of each added name.
    pub fn defines(&self) -> Vec<String> {
        self.added.iter().filter_map(|(_, n)| plain(n)).collect()
    }

    /// Note a symbol's plain name when other files can use it.
    fn mark_public(&mut self, s: &Symbol) {
        if let Some(n) = plain(&s.name).filter(|_| s.public) {
            self.public.insert(n);
        }
    }
}

/// The last part of a qualified name (`Search.render`, `Repo::open`), if it is an identifier.
fn plain(name: &str) -> Option<String> {
    let last = name.rsplit(['.', ':']).next().unwrap_or(name);
    is_identifier(last).then(|| last.to_string())
}

/// Whether code in the file `user` can refer to a name defined in the file `def`: always in the
/// same file; otherwise only in the same language, and only if the definition is `public` or, in
/// Rust, the user sits in the module tree of the defining file (private items of `lib.rs` reach
/// the whole crate, those of `foo.rs` reach `foo/`).
pub fn reaches(user: &str, def: &str, public: bool) -> bool {
    if user == def {
        return true;
    }
    let Some(lang) = symbols::family(def) else {
        return false;
    };
    if symbols::family(user) != Some(lang) {
        return false;
    }
    public || (lang == "rust" && user.starts_with(&rust_module_dir(def)))
}

/// The folder holding the submodules of a Rust file.
fn rust_module_dir(path: &str) -> String {
    let (dir, file) = path.rsplit_once('/').unwrap_or(("", path));
    match file {
        "lib.rs" | "main.rs" | "mod.rs" if dir.is_empty() => String::new(),
        "lib.rs" | "main.rs" | "mod.rs" => format!("{dir}/"),
        _ => format!("{}/", path.trim_end_matches(".rs")),
    }
}

/// Whether `s` looks like an identifier worth tracking (3+ chars, letters, digits, `_`, `$`).
pub(crate) fn is_identifier(s: &str) -> bool {
    s.len() >= 3
        && s.chars()
            .next()
            .is_some_and(|c| c.is_alphabetic() || c == '_' || c == '$')
        && s.chars()
            .all(|c| c.is_alphanumeric() || c == '_' || c == '$')
}

/// Identifiers of at least three characters in a line of code.
pub fn identifiers(line: &str, out: &mut BTreeSet<String>) {
    let mut word = String::new();
    for c in line.chars().chain(std::iter::once(' ')) {
        if c.is_alphanumeric() || c == '_' || c == '$' {
            word.push(c);
        } else {
            if is_identifier(&word) {
                out.insert(std::mem::take(&mut word));
            }
            word.clear();
        }
    }
}

// ---------------------------------------------------------------------------------------------
// Reading diffs

/// Split a multi-file patch into `(header lines, chunk text)` per file.
fn chunks(out: &str) -> Vec<&str> {
    let mut starts: Vec<usize> = Vec::new();
    let mut pos = 0;
    for line in out.split_inclusive('\n') {
        if line.starts_with("diff --git ") {
            starts.push(pos);
        }
        pos += line.len();
    }
    starts
        .iter()
        .enumerate()
        .map(|(i, &s)| &out[s..starts.get(i + 1).copied().unwrap_or(out.len())])
        .collect()
}

/// Paths and status from a chunk's header. `None` for paths git had to quote.
fn chunk_paths(chunk: &str) -> Option<(String, Option<String>, Status)> {
    let first = chunk.lines().next()?;
    let rest = first.strip_prefix("diff --git a/")?;
    let (mut from, mut to) = (None, None);
    let mut status = Status::Modified;
    for line in chunk.lines().skip(1) {
        if line.starts_with("@@") {
            break;
        }
        if let Some(p) = line.strip_prefix("rename from ") {
            from = Some(p.to_string());
            status = Status::Renamed;
        } else if let Some(p) = line.strip_prefix("rename to ") {
            to = Some(p.to_string());
        } else if line.starts_with("new file mode") {
            status = Status::Added;
        } else if line.starts_with("deleted file mode") {
            status = Status::Deleted;
        }
    }
    if status == Status::Renamed {
        let (from, to) = (from?, to?);
        if from.starts_with('"') || to.starts_with('"') {
            return None;
        }
        return Some((to, Some(from), status));
    }
    // "a/<p> b/<p>": both halves are the same path.
    if rest.starts_with('"') || rest.len() < 3 || (rest.len() - 3) % 2 != 0 {
        return None;
    }
    let half = (rest.len() - 3) / 2;
    let (a, b) = (rest.get(..half)?, rest.get(half + 3..)?);
    (a == b && rest.get(half..half + 3) == Some(" b/")).then(|| (a.to_string(), None, status))
}

/// Contents of `rev:path` for each spec, `None` where it does not exist.
pub fn blobs(ctx: &RepoCtx, specs: &[String]) -> Result<Vec<Option<Vec<u8>>>, String> {
    if specs.is_empty() {
        return Ok(Vec::new());
    }
    let mut input = specs.join("\n");
    input.push('\n');
    let out = ctx.run_with_input_raw(&["cat-file", "--batch"], input.as_bytes())?;
    let mut res = Vec::with_capacity(specs.len());
    let mut pos = 0;
    for _ in specs {
        let Some(nl) = out[pos..].iter().position(|&b| b == b'\n') else {
            break;
        };
        let header = String::from_utf8_lossy(&out[pos..pos + nl]).to_string();
        pos += nl + 1;
        let parts: Vec<&str> = header.split(' ').collect();
        if parts.len() == 3
            && let Ok(size) = parts[2].parse::<usize>()
        {
            let end = (pos + size).min(out.len());
            res.push((parts[1] == "blob").then(|| out[pos..end].to_vec()));
            pos = end + 1;
        } else {
            res.push(None);
        }
    }
    res.resize(specs.len(), None);
    Ok(res)
}

/// Lines of `s` without their `\n`, and whether `s` ends with one.
pub(crate) fn split_lines(s: &str) -> (Vec<&str>, bool) {
    if s.is_empty() {
        return (Vec::new(), true);
    }
    let ends = s.ends_with('\n');
    let body = if ends { &s[..s.len() - 1] } else { s };
    (body.split('\n').collect(), ends)
}

/// Apply zero-context hunks (all made against `old`) to `old`. Any subset can be applied.
pub fn apply_hunks(old: &str, hunks: &[&Hunk]) -> String {
    let (lines, ends) = split_lines(old);
    let mut sorted: Vec<&&Hunk> = hunks.iter().collect();
    sorted.sort_by_key(|h| h.old_start);
    let mut out: Vec<(&str, bool)> = Vec::new();
    let last = lines.len().saturating_sub(1);
    let old_line = |i: usize| (lines[i], i != last || ends);
    let mut cursor = 0usize;
    for h in sorted {
        let at = if h.old_count == 0 {
            h.old_start as usize
        } else {
            h.old_start as usize - 1
        };
        let at = at.min(lines.len());
        while cursor < at {
            out.push(old_line(cursor));
            cursor += 1;
        }
        for l in h.lines.iter().filter(|l| l.kind == '+') {
            out.push((l.text.as_str(), !l.no_newline));
        }
        cursor = (at + h.old_count as usize).min(lines.len()).max(cursor);
    }
    while cursor < lines.len() {
        out.push(old_line(cursor));
        cursor += 1;
    }
    let mut s = String::new();
    for (i, (t, nl)) in out.iter().enumerate() {
        s.push_str(t);
        if *nl || i + 1 < out.len() {
            s.push('\n');
        }
    }
    s
}

/// Read a patch made with `-U0` against `old_rev` (a commit or tree, `None` for the index's
/// base when there is no commit yet). New texts are rebuilt from the old ones and the hunks.
pub fn read_patch(ctx: &RepoCtx, patch: &str, old_rev: &str) -> Result<Vec<FileChange>, String> {
    let mut files: Vec<FileChange> = Vec::new();
    for chunk in chunks(patch) {
        let Some((path, old_path, status)) = chunk_paths(chunk) else {
            continue;
        };
        let section = parse_diff(chunk);
        let whole = section.binary || chunk.contains('\u{FFFD}');
        files.push(FileChange {
            path,
            old_path,
            status,
            whole,
            hunks: section.hunks,
            old_text: String::new(),
            new_text: String::new(),
        });
    }
    let wanted: Vec<usize> = files
        .iter()
        .enumerate()
        .filter(|(_, f)| f.status != Status::Added && !f.whole)
        .map(|(i, _)| i)
        .collect();
    let specs: Vec<String> = wanted
        .iter()
        .map(|&i| {
            format!(
                "{old_rev}:{}",
                files[i].old_path.as_deref().unwrap_or(&files[i].path)
            )
        })
        .collect();
    let found = if old_rev == EMPTY_TREE {
        vec![None; specs.len()]
    } else {
        blobs(ctx, &specs)?
    };
    for (&i, blob) in wanted.iter().zip(found) {
        match blob.map(String::from_utf8) {
            Some(Ok(text)) => files[i].old_text = text,
            _ => files[i].whole = true,
        }
    }
    for f in &mut files {
        if !f.whole {
            let all: Vec<&Hunk> = f.hunks.iter().collect();
            f.new_text = apply_hunks(&f.old_text, &all);
        }
    }
    Ok(files)
}

/// Whether HEAD exists.
pub fn head_rev(ctx: &RepoCtx) -> String {
    ctx.commit_of("HEAD").unwrap_or_else(|| EMPTY_TREE.to_string())
}

// ---------------------------------------------------------------------------------------------
// Mapping hunks to definitions

/// Symbols of both sides of a file, parsed once.
pub struct Parsed {
    /// Definitions before the change.
    pub(crate) old: Vec<Symbol>,
    /// Definitions after the change.
    pub(crate) new: Vec<Symbol>,
    /// Plain names defined before.
    pub(crate) old_names: HashSet<String>,
    /// Plain names defined after.
    pub(crate) new_names: HashSet<String>,
}

/// Parse both sides of a file (skipped for whole-file changes and texts over 512 KB).
pub fn parse(f: &FileChange) -> Parsed {
    let usable = |t: &str| !f.whole && t.len() <= MAX_PARSE;
    let old_path = f.old_path.as_deref().unwrap_or(&f.path);
    let old = if usable(&f.old_text) {
        symbols::symbols(old_path, &f.old_text)
    } else {
        Vec::new()
    };
    let new = if usable(&f.new_text) {
        symbols::symbols(&f.path, &f.new_text)
    } else {
        Vec::new()
    };
    Parsed {
        old_names: old.iter().map(|s| s.name.clone()).collect(),
        new_names: new.iter().map(|s| s.name.clone()).collect(),
        old,
        new,
    }
}

/// Definitions containing `line`, outermost first.
pub(crate) fn chain(syms: &[Symbol], line: u32) -> Vec<&Symbol> {
    let mut c: Vec<&Symbol> = syms
        .iter()
        .filter(|s| s.start <= line && line <= s.end)
        .collect();
    c.sort_by_key(|s| (s.start, std::cmp::Reverse(s.end)));
    c
}

/// What a hunk adds, changes and removes. A line inside a new definition counts for the
/// outermost new one; otherwise for the innermost definition around it.
pub fn touched(p: &Parsed, h: &Hunk) -> Touched {
    let mut t = Touched::default();
    for l in &h.lines {
        match l.kind {
            '+' => {
                identifiers(&l.text, &mut t.uses);
                let Some(n) = l.new_no else { continue };
                let c = chain(&p.new, n);
                if let Some(s) = c.iter().find(|s| !p.old_names.contains(&s.name)) {
                    Touched::push(&mut t.added, s);
                    t.see(&s.name);
                    t.mark_public(s);
                } else if let Some(s) = c.last() {
                    Touched::push(&mut t.changed, s);
                    t.see(&s.name);
                    t.mark_public(s);
                }
            }
            '-' => {
                let Some(o) = l.old_no else { continue };
                let c = chain(&p.old, o);
                if let Some(s) = c.iter().find(|s| !p.new_names.contains(&s.name)) {
                    Touched::push(&mut t.removed, s);
                    t.see(&s.name);
                } else if let Some(s) = c.last() {
                    Touched::push(&mut t.changed, s);
                    t.see(&s.name);
                }
            }
            _ => {}
        }
    }
    let gone: HashSet<String> = t
        .added
        .iter()
        .chain(&t.removed)
        .map(|(_, n)| n.clone())
        .collect();
    t.changed.retain(|(_, n)| !gone.contains(n));
    t
}

// ---------------------------------------------------------------------------------------------
// Messages

/// What a commit does to one file, the input of the templates.
#[derive(Debug, Clone)]
pub struct FileSummary {
    /// The path after the change.
    pub path: String,
    /// The path before a rename.
    pub old_path: Option<String>,
    /// Added, deleted, modified or renamed.
    pub status: Status,
    /// What it does to definitions.
    pub touched: Touched,
}

/// What a change does to one file, over all its hunks.
pub fn summarize(f: &FileChange) -> FileSummary {
    let p = parse(f);
    let mut t = Touched::default();
    for h in &f.hunks {
        t.merge(&touched(&p, h));
    }
    let names: Vec<String> = t.changed.iter().map(|(_, n)| n.clone()).collect();
    t.facts = facts::changed(
        f.old_path.as_deref().unwrap_or(&f.path),
        &f.old_text,
        &p.old,
        &f.path,
        &f.new_text,
        &p.new,
        &f.hunks,
        &names,
    );
    FileSummary {
        path: f.path.clone(),
        old_path: f.old_path.clone(),
        status: f.status,
        touched: t,
    }
}

/// The longest summary line a suggestion uses.
const SUMMARY_MAX: usize = 72;
/// The most lines in a description.
const DESCRIBE_MAX: usize = 25;

/// The last part of a path, `/` or `\` separated.
pub(crate) fn file_name(path: &str) -> &str {
    path.rsplit(['/', '\\']).next().unwrap_or(path)
}

/// The folder part of a `/`-separated path; empty at the top.
pub fn dir_of(path: &str) -> &str {
    path.rfind('/').map(|i| &path[..i]).unwrap_or("")
}

/// The topic of a file for summaries: its stem, or its folder for generic names.
pub(crate) fn topic(path: &str) -> String {
    let stem = symbols::stem(path);
    if matches!(
        stem.to_ascii_lowercase().as_str(),
        "index" | "mod" | "main" | "lib" | "__init__" | "style" | "styles"
    ) && let Some(d) = dir_of(path).rsplit('/').next().filter(|d| !d.is_empty())
    {
        return d.to_string();
    }
    stem.to_string()
}

/// "a", "a and b", "a, b and c".
pub(crate) fn and_list(items: &[String]) -> String {
    match items {
        [] => String::new(),
        [a] => a.clone(),
        [rest @ .., last] => format!("{} and {last}", rest.join(", ")),
    }
}

/// `n` definitions of a kind, e.g. `2 functions`, `3 classes`.
fn plural(kind: &str, n: usize) -> String {
    let one = if kind.is_empty() { "definition" } else { kind };
    if n == 1 {
        one.to_string()
    } else if ["s", "x", "ch", "sh"].iter().any(|e| one.ends_with(e)) {
        format!("{one}es")
    } else {
        format!("{one}s")
    }
}

/// Names when they are few and short, otherwise a count ("4 functions").
fn names_phrase(list: &[(&'static str, String)], limit: usize) -> String {
    let names: Vec<String> = list.iter().map(|(_, n)| n.clone()).collect();
    let joined = and_list(&names);
    if names.len() <= 3 && joined.len() <= limit {
        return joined;
    }
    let kind = list[0].0;
    let same = list.iter().all(|(k, _)| *k == kind);
    format!(
        "{} {}",
        list.len(),
        plural(if same { kind } else { "" }, list.len())
    )
}

/// `s` when it fits in a summary line.
fn fits(s: String) -> Option<String> {
    (s.len() <= SUMMARY_MAX).then_some(s)
}

/// The summary line for a change to one file.
fn single_summary(f: &FileSummary) -> String {
    let name = file_name(&f.path);
    let t = &f.touched;
    match f.status {
        Status::Added => return format!("Add {name}"),
        Status::Deleted => return format!("Remove {name}"),
        Status::Renamed => {
            let old = f.old_path.as_deref().unwrap_or("");
            return if file_name(old) == name {
                let dir = dir_of(&f.path);
                format!(
                    "Move {name} to {}",
                    if dir.is_empty() {
                        "the top folder"
                    } else {
                        dir
                    }
                )
            } else {
                format!("Rename {} to {name}", file_name(old))
            };
        }
        Status::Modified => {}
    }
    let room = SUMMARY_MAX.saturating_sub(name.len() + 12);
    let (a, c, r) = (
        !t.added.is_empty(),
        !t.changed.is_empty(),
        !t.removed.is_empty(),
    );
    let tried = match (a, c, r) {
        (true, false, false) => fits(format!("Add {} to {name}", names_phrase(&t.added, room))),
        (false, true, false) => fits(format!(
            "Update {} in {name}",
            names_phrase(&t.changed, room)
        )),
        (false, false, true) => fits(format!(
            "Remove {} from {name}",
            names_phrase(&t.removed, room)
        )),
        (true, true, false) => fits(format!(
            "Add {} and update {} in {name}",
            names_phrase(&t.added, room / 2),
            names_phrase(&t.changed, room / 2)
        )),
        _ => None,
    };
    tried.unwrap_or_else(|| format!("Update {name}"))
}

/// The summary line for a change to several files.
fn multi_summary(files: &[FileSummary]) -> String {
    let n = files.len();
    let names: Vec<String> = files
        .iter()
        .map(|f| file_name(&f.path).to_string())
        .collect();
    let common = {
        let mut dir = dir_of(&files[0].path).to_string();
        for f in files {
            while !dir.is_empty()
                && !(f.path.starts_with(&dir) && f.path[dir.len()..].starts_with('/'))
            {
                dir = dir_of(&dir).to_string();
            }
        }
        dir
    };
    let all = |s: Status| files.iter().all(|f| f.status == s);
    for (status, verb) in [(Status::Added, "Add"), (Status::Deleted, "Remove")] {
        if all(status) {
            if let Some(s) = fits(format!("{verb} {}", and_list(&names))).filter(|_| n <= 3) {
                return s;
            }
            return if common.is_empty() {
                format!("{verb} {n} files")
            } else {
                format!("{verb} {n} files in {common}")
            };
        }
    }
    // One file adds definitions, the rest only change existing code.
    let adders: Vec<&FileSummary> = files
        .iter()
        .filter(|f| !f.touched.added.is_empty() && f.status == Status::Modified)
        .collect();
    if adders.len() == 1
        && files
            .iter()
            .all(|f| f.status == Status::Modified && f.touched.removed.is_empty())
        && let Some(s) = {
            let a = adders[0];
            let others: Vec<String> = files
                .iter()
                .filter(|f| f.path != a.path)
                .map(|f| topic(&f.path))
                .collect::<BTreeSet<_>>()
                .into_iter()
                .collect();
            let others = if others.len() <= 2 {
                and_list(&others)
            } else {
                format!("{} more files", n - 1)
            };
            fits(format!(
                "Add {} to {}, update {others}",
                names_phrase(&a.touched.added, 30),
                file_name(&a.path)
            ))
        }
    {
        return s;
    }
    let mut topics: Vec<String> = Vec::new();
    for f in files {
        let t = topic(&f.path);
        if !topics.contains(&t) {
            topics.push(t);
        }
    }
    if n <= 2
        && topics.len() == n
        && let Some(s) = fits(format!("Update {}", and_list(&names)))
    {
        return s;
    }
    if topics.len() <= 2
        && let Some(s) = fits(format!("Update {} ({n} files)", and_list(&topics)))
    {
        return s;
    }
    if !common.is_empty() {
        return format!("Update {common} ({n} files)");
    }
    fits(format!(
        "Update {}, {} and {} more ({n} files)",
        topics[0],
        topics[1],
        topics.len() - 2
    ))
    .unwrap_or_else(|| format!("Update {n} files"))
}

/// Up to six names joined with commas, then how many more.
fn list_names(list: &[(&'static str, String)]) -> String {
    const SHOW: usize = 6;
    let mut names: Vec<String> = list.iter().take(SHOW).map(|(_, n)| n.clone()).collect();
    if list.len() > SHOW {
        names.push(format!("{} more", list.len() - SHOW));
        return names.join(", ");
    }
    names.join(", ")
}

/// The description lines for one file: one for each definition, in order of appearance.
fn describe(f: &FileSummary) -> Vec<String> {
    let t = &f.touched;
    let line = |what: &str| format!("- {}: {what}", f.path);
    let mut out: Vec<String> = Vec::new();
    match f.status {
        Status::Added if t.added.is_empty() => return vec![line("new file")],
        Status::Added => return vec![line(&format!("new file with {}", list_names(&t.added)))],
        Status::Deleted => return vec![line("deleted")],
        Status::Renamed => out.push(line(&format!(
            "renamed from {}",
            f.old_path.as_deref().unwrap_or("?")
        ))),
        Status::Modified => {}
    }
    let has = |list: &[(&'static str, String)], name: &str| list.iter().any(|(_, n)| n == name);
    let mut names: Vec<&String> = t.seen.iter().collect();
    for (_, n) in t.added.iter().chain(&t.changed).chain(&t.removed) {
        if !names.contains(&n) {
            names.push(n);
        }
    }
    for name in names {
        if has(&t.added, name) {
            out.push(line(&format!("{name} (new)")));
        } else if has(&t.removed, name) {
            out.push(line(&format!("{name} (removed)")));
        } else if let Some((_, list)) = t.facts.iter().find(|(n, _)| n == name) {
            const SHOW: usize = 3;
            let mut words: Vec<String> = list.iter().take(SHOW).map(facts::word).collect();
            if list.len() > SHOW {
                words.push(format!("{} more", list.len() - SHOW));
            }
            out.push(line(&format!("{name} {}", words.join(", "))));
        } else if has(&t.changed, name) {
            out.push(line(&format!("{name} (changed)")));
        }
    }
    if out.is_empty() {
        out.push(line("changed"));
    }
    out
}

/// The description lines of all files; past [`DESCRIBE_MAX`] it says how many are left out.
fn description(files: &[FileSummary]) -> String {
    let mut lines: Vec<String> = files.iter().flat_map(describe).collect();
    if lines.len() > DESCRIBE_MAX {
        let more = lines.len() - DESCRIBE_MAX + 1;
        lines.truncate(DESCRIBE_MAX - 1);
        lines.push(format!("- and {more} more"));
    }
    lines.join("\n")
}

/// Summary line and description for a set of file changes.
pub fn message(files: &[FileSummary]) -> Suggestion {
    match files {
        [] => Suggestion {
            summary: String::new(),
            description: String::new(),
        },
        [f] => {
            let summary = single_summary(f);
            let t = &f.touched;
            let all_named = t
                .added
                .iter()
                .chain(&t.changed)
                .chain(&t.removed)
                .all(|(_, n)| summary.contains(n.as_str()));
            let description = if f.status != Status::Renamed
                && t.facts.is_empty()
                && (all_named
                    || matches!(f.status, Status::Added | Status::Deleted) && t.added.is_empty())
            {
                String::new()
            } else {
                description(files)
            };
            Suggestion {
                summary,
                description,
            }
        }
        _ => Suggestion {
            summary: multi_summary(files),
            description: description(files),
        },
    }
}

/// A message for what is staged.
pub fn suggest_staged(ctx: &RepoCtx) -> Result<Suggestion, String> {
    let head = head_rev(ctx);
    let mut args = vec![
        "-c",
        "core.quotepath=off",
        "diff",
        "--cached",
        "-M",
        "-U0",
        "--no-color",
        "--no-ext-diff",
    ];
    if head == EMPTY_TREE {
        args.push(EMPTY_TREE);
    }
    let patch = ctx.run(&args)?;
    let files = read_patch(ctx, &patch, &head)?;
    if files.is_empty() {
        return Err("Stage some changes first.".into());
    }
    let read: Vec<FileSummary> = ctx.compute(|| files.par_iter().map(summarize).collect());
    Ok(message(&read))
}

// ---------------------------------------------------------------------------------------------
// Grouping helpers shared by the split proposal and the branch suggestion.

/// Union-find over indexes.
pub struct Groups(Vec<usize>);

impl Groups {
    /// `n` items, each in a group of its own.
    pub fn new(n: usize) -> Self {
        Groups((0..n).collect())
    }
    /// The root of `i`'s group (with path compression).
    pub fn find(&mut self, i: usize) -> usize {
        let p = self.0[i];
        if p == i {
            return i;
        }
        let r = self.find(p);
        self.0[i] = r;
        r
    }
    /// Join the groups of `a` and `b`; the smaller index stays the root.
    pub fn union(&mut self, a: usize, b: usize) {
        let (ra, rb) = (self.find(a), self.find(b));
        // Keep the smaller index as the root so groups keep the order of their first member.
        if ra < rb {
            self.0[rb] = ra;
        } else if rb < ra {
            self.0[ra] = rb;
        }
    }
    /// Members per group, groups ordered by their first member.
    pub fn sets(&mut self) -> Vec<Vec<usize>> {
        let mut by_root: HashMap<usize, Vec<usize>> = HashMap::new();
        let mut order = Vec::new();
        for i in 0..self.0.len() {
            let r = self.find(i);
            by_root
                .entry(r)
                .or_insert_with(|| {
                    order.push(r);
                    Vec::new()
                })
                .push(i);
        }
        order
            .into_iter()
            .map(|r| by_root.remove(&r).unwrap_or_default())
            .collect()
    }
}

/// Whether a path is a test: `search.test.ts`, `test_search.py`, `tests/`, `src/__tests__/`.
pub fn is_test(path: &str) -> bool {
    let lower = path.to_ascii_lowercase();
    let name = file_name(&lower);
    lower
        .split('/')
        .any(|d| matches!(d, "test" | "tests" | "__tests__" | "spec"))
        || name.contains(".test.")
        || name.contains(".spec.")
        || name.contains("_test.")
        || name.starts_with("test_")
}

/// The stem a test file is about: `search.test.ts` and `test_search.py` give `search`.
pub fn tested_stem(path: &str) -> String {
    let name = file_name(path);
    let name = name.strip_prefix("test_").unwrap_or(name);
    let stem = name.split('.').next().unwrap_or(name);
    stem.strip_suffix("_test")
        .unwrap_or(stem)
        .to_ascii_lowercase()
}

/// Whether a path is documentation (Markdown, reStructuredText, AsciiDoc, or under `docs/`).
pub fn is_docs(path: &str) -> bool {
    let lower = path.to_ascii_lowercase();
    lower.ends_with(".md")
        || lower.ends_with(".rst")
        || lower.ends_with(".adoc")
        || lower.starts_with("docs/")
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn names_reach_other_files_by_language_and_visibility() {
        assert!(reaches("src/a.ts", "src/a.ts", false));
        assert!(reaches("src/App.vue", "src/api.ts", true));
        assert!(!reaches("src/App.vue", "scripts/shots.mjs", false));
        assert!(!reaches("src-tauri/src/lib.rs", "src/api.ts", true));
        assert!(!reaches("src/App.vue", "src/style.css", true));
        assert!(!reaches("README.md", "src/api.ts", true));
        // Private Rust items reach the module tree of their file; lib.rs is the whole crate.
        assert!(reaches(
            "src-tauri/src/autosplit.rs",
            "src-tauri/src/lib.rs",
            false
        ));
        assert!(reaches("src/repo/open.rs", "src/repo.rs", false));
        assert!(reaches("src/repo/open.rs", "src/repo/mod.rs", false));
        assert!(!reaches("src/changes.rs", "src/repo.rs", false));
        assert!(reaches("src/changes.rs", "src/repo.rs", true));
    }

    fn fs(
        path: &str,
        status: Status,
        added: &[&str],
        changed: &[&str],
        removed: &[&str],
    ) -> FileSummary {
        let l = |v: &[&str]| v.iter().map(|n| ("function", n.to_string())).collect();
        FileSummary {
            path: path.into(),
            old_path: None,
            status,
            touched: Touched {
                added: l(added),
                changed: l(changed),
                removed: l(removed),
                ..Default::default()
            },
        }
    }

    #[test]
    fn single_file_summaries() {
        let m = message(&[fs(
            "src/search.ts",
            Status::Modified,
            &["highlightMatch"],
            &[],
            &[],
        )]);
        assert_eq!(m.summary, "Add highlightMatch to search.ts");
        assert_eq!(m.description, "");
        let m = message(&[fs(
            "src/search.ts",
            Status::Modified,
            &[],
            &["search", "rank"],
            &[],
        )]);
        assert_eq!(m.summary, "Update search and rank in search.ts");
        let m = message(&[fs(
            "src/search.ts",
            Status::Modified,
            &["a1x", "b1x", "c1x", "d1x"],
            &[],
            &[],
        )]);
        assert_eq!(m.summary, "Add 4 functions to search.ts");
        assert_eq!(
            m.description,
            "- src/search.ts: a1x (new)\n- src/search.ts: b1x (new)\n- src/search.ts: c1x (new)\n- src/search.ts: d1x (new)"
        );
        let m = message(&[fs(
            "src/search.ts",
            Status::Modified,
            &["open"],
            &[],
            &["close"],
        )]);
        assert_eq!(m.summary, "Update search.ts");
        assert_eq!(m.description, "- src/search.ts: open (new)\n- src/search.ts: close (removed)");
        assert_eq!(
            message(&[fs("a/New.vue", Status::Added, &[], &[], &[])]).summary,
            "Add New.vue"
        );
        assert_eq!(
            message(&[fs("README.md", Status::Modified, &[], &[], &[])]).summary,
            "Update README.md"
        );
    }

    #[test]
    fn a_long_description_ends_with_how_many_lines_are_left() {
        let names: Vec<String> = (0..30).map(|i| format!("part{i}")).collect();
        let names: Vec<&str> = names.iter().map(String::as_str).collect();
        let m = message(&[fs("src/a.ts", Status::Modified, &names, &[], &[])]);
        let lines: Vec<&str> = m.description.lines().collect();
        assert_eq!(lines.len(), DESCRIBE_MAX);
        assert_eq!(lines[23], "- src/a.ts: part23 (new)");
        assert_eq!(lines[24], "- and 6 more");
    }

    #[test]
    fn multi_file_summaries() {
        let m = message(&[
            fs("src/search.ts", Status::Modified, &[], &["search"], &[]),
            fs("src/search.test.ts", Status::Modified, &[], &[], &[]),
            fs("src/Footer.vue", Status::Modified, &[], &["template"], &[]),
        ]);
        assert_eq!(m.summary, "Update search and Footer (3 files)");
        assert_eq!(m.description.lines().count(), 3);
        let m = message(&[
            fs(
                "src/search.ts",
                Status::Modified,
                &["highlightMatch"],
                &[],
                &[],
            ),
            fs("src/SearchBox.vue", Status::Modified, &[], &["pick"], &[]),
        ]);
        assert_eq!(
            m.summary,
            "Add highlightMatch to search.ts, update SearchBox"
        );
        let m = message(&[
            fs("a.ts", Status::Modified, &[], &[], &[]),
            fs("b.ts", Status::Modified, &[], &[], &[]),
        ]);
        assert_eq!(m.summary, "Update a.ts and b.ts");
        let m = message(&[
            fs("src/x/a.ts", Status::Added, &[], &[], &[]),
            fs("src/x/b.ts", Status::Added, &[], &[], &[]),
            fs("src/x/c.ts", Status::Added, &[], &[], &[]),
            fs("src/x/d.ts", Status::Added, &[], &[], &[]),
        ]);
        assert_eq!(m.summary, "Add 4 files in src/x");
        let m = message(&[
            fs("src/a/one.ts", Status::Modified, &[], &[], &[]),
            fs("src/b/two.ts", Status::Modified, &[], &[], &[]),
            fs("src/c/three.ts", Status::Modified, &[], &[], &[]),
        ]);
        assert_eq!(m.summary, "Update src (3 files)");
        assert_eq!(topic("src/search/index.ts"), "search");
    }

    #[test]
    fn applies_any_subset_of_zero_context_hunks() {
        let patch = "diff --git a/f.txt b/f.txt\nindex 1..2 100644\n--- a/f.txt\n+++ b/f.txt\n@@ -0,0 +1 @@\n+top\n@@ -2 +3 @@\n-b\n+B\n@@ -4,0 +6,2 @@\n+x\n+y\n@@ -5 +7,0 @@\n-e\n";
        let old = "a\nb\nc\nd\ne\n";
        let hunks = parse_diff(patch).hunks;
        let all: Vec<&Hunk> = hunks.iter().collect();
        assert_eq!(apply_hunks(old, &all), "top\na\nB\nc\nd\nx\ny\n");
        assert_eq!(apply_hunks(old, &[&hunks[1]]), "a\nB\nc\nd\ne\n");
        assert_eq!(
            apply_hunks(old, &[&hunks[0], &hunks[3]]),
            "top\na\nb\nc\nd\n"
        );
        assert_eq!(apply_hunks(old, &[]), old);
        // A last line without a newline gets one.
        let patch = "diff --git a/f b/f\n--- a/f\n+++ b/f\n@@ -2 +2,2 @@\n-b\n\\ No newline at end of file\n+b\n+c\n\\ No newline at end of file\n";
        let h = parse_diff(patch).hunks;
        assert_eq!(apply_hunks("a\nb", &[&h[0]]), "a\nb\nc");
    }

    #[test]
    fn chunk_paths_handle_plain_new_and_renamed_files() {
        assert_eq!(
            chunk_paths("diff --git a/my file.ts b/my file.ts\nnew file mode 100644\n"),
            Some(("my file.ts".into(), None, Status::Added))
        );
        assert_eq!(
            chunk_paths("diff --git a/x b/y\nsimilarity index 90%\nrename from x\nrename to y\n"),
            Some(("y".into(), Some("x".into()), Status::Renamed))
        );
        assert_eq!(chunk_paths("diff --git \"a/\\303\" \"b/\\303\"\n"), None);
    }

    #[test]
    fn touched_maps_lines_to_new_and_changed_definitions() {
        let old = "function a() {\n  return 1;\n}\n";
        let new = "function a() {\n  return 2;\n}\nfunction helper() {\n  return 3;\n}\n";
        let patch = "diff --git a/s.ts b/s.ts\n--- a/s.ts\n+++ b/s.ts\n@@ -2 +2 @@\n-  return 1;\n+  return 2;\n@@ -3,0 +4,3 @@\n+function helper() {\n+  return 3;\n+}\n";
        let hunks = parse_diff(patch).hunks;
        let f = FileChange {
            path: "s.ts".into(),
            old_path: None,
            status: Status::Modified,
            whole: false,
            hunks: hunks.clone(),
            old_text: old.into(),
            new_text: new.into(),
        };
        let p = parse(&f);
        let t0 = touched(&p, &hunks[0]);
        assert_eq!(t0.changed, [("function", "a".to_string())]);
        let t1 = touched(&p, &hunks[1]);
        assert_eq!(t1.added, [("function", "helper".to_string())]);
        assert_eq!(t1.defines(), ["helper"]);
        assert_eq!(
            message(&[summarize(&f)]).summary,
            "Add helper and update a in s.ts"
        );
    }
}
