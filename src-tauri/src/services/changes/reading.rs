//! Reading a diff: its files with their text on both sides, and which definitions the changed
//! lines belong to (see `symbols`). The commit engine works on what this finds.

use std::collections::{BTreeSet, HashMap, HashSet};

use crate::core::repo_ctx::RepoCtx;
use crate::services::changes::{Hunk, parse_diff};
use crate::services::changes::symbols::{self, Symbol};

/// Git's empty tree, the base for a repository without commits.
pub const EMPTY_TREE: &str = "4b825dc642cb6eb9a060e54bf8d69288fbee4904";

/// Files larger than this are not parsed for symbols.
const MAX_PARSE: usize = 512 * 1024;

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

/// The files and hunks of a patch, without their texts.
pub(crate) fn patch_files(patch: &str) -> Vec<FileChange> {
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
    files
}

/// Read a patch made with `-U0` against `old_rev` (a commit or tree, `None` for the index's
/// base when there is no commit yet). New texts are rebuilt from the old ones and the hunks.
pub fn read_patch(ctx: &RepoCtx, patch: &str, old_rev: &str) -> Result<Vec<FileChange>, String> {
    let mut files = patch_files(patch);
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
#[derive(Clone)]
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
// Paths and names

/// The last part of a path, `/` or `\` separated.
pub(crate) fn file_name(path: &str) -> &str {
    path.rsplit(['/', '\\']).next().unwrap_or(path)
}

/// The folder part of a `/`-separated path; empty at the top.
pub fn dir_of(path: &str) -> &str {
    path.rfind('/').map(|i| &path[..i]).unwrap_or("")
}

/// "a", "a and b", "a, b and c".
pub(crate) fn and_list(items: &[String]) -> String {
    match items {
        [] => String::new(),
        [a] => a.clone(),
        [rest @ .., last] => format!("{} and {last}", rest.join(", ")),
    }
}

// ---------------------------------------------------------------------------------------------
// Grouping, shared by the split proposal and the branch suggestion.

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
    }
}
