//! Units: the uncommitted changes cut into blocks at symbol boundaries.
//!
//! Every changed line is an atom that can be committed on its own. A block is the atoms of one
//! symbol (function, method, class, Vue block, CSS rule, top-level JSON key), the imports that
//! serve the same blocks, or the rest of a file's top level. Each atom carries the names its
//! line refers to, read by the file's grammar or lexer (see `symbols::references`), which is
//! what the evidence between blocks is built from.

use std::collections::{BTreeMap, BTreeSet, HashMap, HashSet};

use rayon::prelude::*;
use serde::Serialize;

use crate::core::repo_ctx::RepoCtx;
use crate::services::changes::{DiffLine, Hunk};
use super::renames::Rename;
use crate::services::changes::reading::{self, FileChange, Status, Touched, and_list, dir_of, file_name, is_docs, is_test};
use crate::services::changes::imports::Import;
use crate::services::changes::symbols;
use crate::services::runs::coverage::Ran;

/// Blocks of files with more changed lines than this move only as a whole.
const MAX_LINES: usize = 2000;
/// Files larger than this are not read for names (the same limit as for symbols).
const MAX_PARSE: usize = 512 * 1024;
/// Lines of a whole-file block sent for display.
const PREVIEW_LINES: usize = 60;

/// What kind of change a block is, decided before grouping.
#[derive(Serialize, Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
#[serde(rename_all = "lowercase")]
pub enum Kind {
    /// Manifests and lock files.
    Dependency,
    /// Program code.
    Code,
    /// Configuration files.
    Config,
    /// Tests.
    Test,
    /// Changes to whitespace or formatting only.
    Format,
    /// Changes to comments only.
    Comment,
    /// Documentation.
    Docs,
}

/// One changed line.
#[derive(Debug, Clone)]
pub struct Atom {
    /// Stable id, for selections in the review.
    pub id: String,
    /// Index of its file in [`Changes::files`].
    pub file: usize,
    /// A removed line (else an added one).
    pub removal: bool,
    /// Old lines before the place this line applies: a removal takes out old line `at + 1`,
    /// an addition is inserted after old line `at`.
    pub at: usize,
    /// Order of additions at the same place.
    pub seq: usize,
    /// The line's text.
    pub text: String,
    /// Followed by "\ No newline at end of file".
    pub no_newline: bool,
    /// Line number in the old file (removals).
    pub old_no: Option<u32>,
    /// Line number in the new file (additions).
    pub new_no: Option<u32>,
    /// Names the line refers to.
    pub names: Vec<String>,
    /// The line holds only a comment, by the file's lexer.
    pub comment: bool,
}

/// A group of changed lines that belong together: a symbol's changes, the imports, or the
/// rest of a file's top level.
#[derive(Debug, Clone)]
pub struct Block {
    /// Stable id, for selections in the review.
    pub id: String,
    /// Index of its file in [`Changes::files`].
    pub file: usize,
    /// The file's path.
    pub path: String,
    /// Whether the block covers a whole added, deleted or binary file.
    pub file_block: bool,
    /// Committed only as the whole file: binary, mode changes, lock files, huge diffs.
    pub whole: bool,
    /// Header: the symbol, "imports", "top level", "new file".
    pub symbol: String,
    /// What happened: "highlightMatch (new)", "lines 12-18".
    pub label: String,
    /// What kind of change it is.
    pub kind: Kind,
    /// Indices of its lines in [`Changes::atoms`].
    pub atoms: Vec<usize>,
    /// Lines shown for whole blocks.
    pub preview: Vec<DiffLine>,
    /// Lines left out of `preview`.
    pub more_lines: usize,
    /// Lines added.
    pub added: usize,
    /// Lines removed.
    pub removed: usize,
    /// What it does to definitions.
    pub touched: Touched,
    /// Identifiers on added and on removed lines, keywords left out.
    pub plus: BTreeSet<String>,
    /// Identifiers on removed lines, keywords left out.
    pub minus: BTreeSet<String>,
    /// Names it uses only as local variables or parameters, so never from another file.
    pub local: BTreeSet<String>,
    /// Names this block adds that others can use.
    pub defines: Vec<String>,
    /// Symbols whose first line (the signature) this block changes.
    pub signature: BTreeSet<String>,
    /// One identifier replaced by another throughout the block.
    pub rename: Option<(String, String)>,
    /// For import blocks: the blocks of the same file the imports serve.
    pub import_for: Option<Vec<usize>>,
}

/// The changes to plan, cut into lines (atoms) and blocks.
pub struct Changes {
    /// The changed files.
    pub files: Vec<FileChange>,
    /// Every changed line.
    pub atoms: Vec<Atom>,
    /// The blocks, in file order.
    pub blocks: Vec<Block>,
    /// The definitions of each file, before and after.
    pub parsed: Vec<reading::Parsed>,
    /// What each file imports, before and after.
    pub imports: Vec<Vec<Import>>,
    /// Deleted and new files that are one renamed file.
    pub renames: Vec<Rename>,
    /// What each changed test ran when its coverage was last measured.
    pub covered: HashMap<String, Ran>,
    /// Read from what is staged rather than from all uncommitted changes.
    pub staged: bool,
    /// The real index as it was when the changes were read (`mode,blob,path` by path), for whole
    /// files taken from what is staged. Committing replaces the index, so it is read up front.
    pub index: std::collections::HashMap<String, String>,
}

impl Changes {
    /// These changes with `later` ones behind them, so that links between the two can be found. A
    /// file changed in both is there twice.
    pub(super) fn followed_by(&self, later: &Changes) -> Changes {
        let (files, atoms, blocks) = (self.files.len(), self.atoms.len(), self.blocks.len());
        let mut out = Changes {
            files: self.files.iter().chain(&later.files).cloned().collect(),
            atoms: self.atoms.iter().chain(&later.atoms).cloned().collect(),
            blocks: self.blocks.iter().chain(&later.blocks).cloned().collect(),
            parsed: self.parsed.iter().chain(&later.parsed).cloned().collect(),
            imports: self.imports.iter().chain(&later.imports).cloned().collect(),
            renames: self.renames.clone(),
            covered: self.covered.clone(),
            staged: self.staged,
            index: HashMap::new(),
        };
        out.atoms[atoms..].iter_mut().for_each(|a| a.file += files);
        for b in &mut out.blocks[blocks..] {
            b.file += files;
            b.atoms.iter_mut().for_each(|a| *a += atoms);
            b.import_for.iter_mut().flatten().for_each(|t| *t += blocks);
        }
        out
    }
}

/// A short stable id from some strings.
pub fn hash_id(parts: &[&str]) -> String {
    use std::hash::{Hash, Hasher};
    let mut h = std::collections::hash_map::DefaultHasher::new();
    parts.hash(&mut h);
    format!("{:016x}", h.finish())
}

/// A hunk's header and lines as one string, for ids.
fn hunk_text(h: &Hunk) -> String {
    let mut s = h.header.clone();
    for l in &h.lines {
        s.push(l.kind);
        s.push_str(&l.text);
        s.push('\n');
    }
    s
}

/// The last part of a qualified name (`a.b` → `b`, `A::b` → `b`).
pub(super) fn last_part(name: &str) -> &str {
    name.rsplit(['.', ':']).next().unwrap_or(name)
}

/// Whether a line is an import (`use`, `import`, `require`, `from … import`, …) for the
/// file's language.
fn is_import_line(path: &str, text: &str) -> bool {
    let t = text.trim_start();
    let lower = path.to_ascii_lowercase();
    if lower.ends_with(".rs") {
        return t.starts_with("use ")
            || t.starts_with("pub use ")
            || t.starts_with("extern crate ");
    }
    if lower.ends_with(".py") {
        return t.starts_with("import ") || (t.starts_with("from ") && t.contains(" import "));
    }
    if lower.ends_with(".css") || lower.ends_with(".scss") {
        return t.starts_with("@import ") || t.starts_with("@use ");
    }
    t.starts_with("import ")
        || t.starts_with("import{")
        || t.starts_with("import type ")
        || (t.starts_with("export ") && t.contains(" from "))
        || (t.starts_with("const ") && t.contains("require("))
        || t.starts_with("#include")
}

/// Manifests and the lock files that go with them.
const LOCKFILES: &[(&str, &[&str])] = &[
    (
        "package.json",
        &[
            "pnpm-lock.yaml",
            "package-lock.json",
            "yarn.lock",
            "bun.lockb",
        ],
    ),
    ("Cargo.toml", &["Cargo.lock"]),
    ("pyproject.toml", &["poetry.lock", "uv.lock"]),
    ("Gemfile", &["Gemfile.lock"]),
    ("composer.json", &["composer.lock"]),
    ("go.mod", &["go.sum"]),
];

/// Whether a path is a lock file (`package-lock.json`, `Cargo.lock`, …).
pub fn is_lockfile(path: &str) -> bool {
    let name = file_name(path);
    LOCKFILES.iter().any(|(_, locks)| locks.contains(&name))
}

/// Whether a path is a manifest that has a lock file (`package.json`, `Cargo.toml`, …).
pub(super) fn is_manifest(path: &str) -> bool {
    let name = file_name(path);
    LOCKFILES.iter().any(|(m, _)| *m == name)
}

/// Whether `lock` is the lock file of the manifest at `manifest`: same folder or a parent
/// (workspaces keep one lock file at the root).
pub(super) fn locks(manifest: &str, lock: &str) -> bool {
    let (m, l) = (file_name(manifest), file_name(lock));
    let pair = LOCKFILES.iter().any(|(mm, ls)| *mm == m && ls.contains(&l));
    let (md, ld) = (dir_of(manifest), dir_of(lock));
    pair && (ld.is_empty() || md == ld || md.starts_with(&format!("{ld}/")))
}

/// Files whose content is configuration rather than code.
fn plain(path: &str) -> bool {
    !symbols::supported(path) || path.to_ascii_lowercase().ends_with(".json")
}

/// Added and removed lines.
fn counts(lines: &[DiffLine]) -> (usize, usize) {
    (
        lines.iter().filter(|l| l.kind == '+').count(),
        lines.iter().filter(|l| l.kind == '-').count(),
    )
}

/// A block's label: the symbols it adds, changes or removes, else its line range.
fn label_for(t: &Touched, lines: &[DiffLine]) -> String {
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
    let new: Vec<u32> = lines.iter().filter_map(|l| l.new_no).collect();
    if let (Some(a), Some(b)) = (new.iter().min(), new.iter().max()) {
        return if a == b {
            format!("line {a}")
        } else {
            format!("lines {a}-{b}")
        };
    }
    let old: Vec<u32> = lines.iter().filter_map(|l| l.old_no).collect();
    match (old.iter().min(), old.iter().max()) {
        (Some(a), Some(b)) if a == b => format!("removed line {a}"),
        (Some(a), Some(b)) => format!("removed lines {a}-{b}"),
        _ => String::new(),
    }
}

/// An atom as a diff line, for previews.
fn diff_line(a: &Atom) -> DiffLine {
    DiffLine {
        kind: if a.removal { '-' } else { '+' },
        text: a.text.clone(),
        old_no: a.old_no,
        new_no: a.new_no,
        no_newline: a.no_newline,
        cut: 0,
    }
}

/// What a set of lines in one file touches, from a synthetic hunk.
fn touched_by(parsed: &reading::Parsed, lines: Vec<DiffLine>) -> Touched {
    let h = Hunk {
        id: String::new(),
        header: String::new(),
        old_start: 0,
        old_count: 0,
        new_start: 0,
        new_count: 0,
        lines,
    };
    reading::touched(parsed, &h)
}

/// What kind of change a block is: docs, dependency, test, config, formatting, comment or
/// code.
fn classify(b: &Block, file: &FileChange, atoms: &[Atom]) -> Kind {
    let path = &b.path;
    if is_docs(path) {
        return Kind::Docs;
    }
    if is_lockfile(path) {
        return Kind::Dependency;
    }
    if is_manifest(path) {
        let deps =
            b.symbol.to_ascii_lowercase().contains("dependencies") || !symbols::supported(path);
        return if deps { Kind::Dependency } else { Kind::Config };
    }
    if !b.file_block && !b.whole && file.status == Status::Modified {
        let lines: Vec<&Atom> = b.atoms.iter().map(|&i| &atoms[i]).collect();
        let squash = |removal: bool| -> String {
            lines
                .iter()
                .filter(|a| a.removal == removal)
                .flat_map(|a| a.text.chars().filter(|c| !c.is_whitespace()))
                .collect()
        };
        let (minus, plus) = (squash(true), squash(false));
        if minus == plus {
            return Kind::Format;
        }
        let meaningful: Vec<&&Atom> = lines.iter().filter(|a| !a.text.trim().is_empty()).collect();
        if !meaningful.is_empty() && meaningful.iter().all(|a| a.comment) {
            return Kind::Comment;
        }
    }
    if is_test(path) {
        return Kind::Test;
    }
    if plain(path) {
        return Kind::Config;
    }
    Kind::Code
}

/// What a changed line belongs to, for cutting blocks.
#[derive(Clone, PartialEq, Eq, Hash, PartialOrd, Ord, Debug)]
enum Key {
    /// Inside a symbol, by qualified name.
    Sym(String),
    /// An import line.
    Imports,
    /// Top-level code outside any symbol.
    Top,
    /// Blank or comment line outside any symbol: goes with its neighbour.
    Loose,
}

/// A changed line's key.
struct Keyed {
    /// What it belongs to.
    key: Key,
    /// The symbol does not exist on the other side (added or removed).
    fresh: bool,
    /// The hunk it came from.
    hunk: usize,
}

/// The atoms, blocks and definitions of a file.
type FileCut = (Vec<Atom>, Vec<Block>, reading::Parsed);

/// What a file imports, before and after the change.
fn imports_of(f: &FileChange) -> Vec<Import> {
    let mut out = Vec::new();
    for (path, text) in [(f.old_path.as_deref().unwrap_or(&f.path), &f.old_text), (&f.path, &f.new_text)] {
        if text.len() <= MAX_PARSE {
            out.extend(symbols::imports(path, text));
        }
    }
    out
}

/// Fill in which names each block of a file only uses as local variables.
fn scope_names(f: &FileChange, atoms: &[Atom], blocks: &mut [Block]) {
    if atoms.is_empty() {
        return;
    }
    let read = |path: &str, text: &str| (text.len() <= MAX_PARSE).then(|| symbols::free_names(path, text)).flatten();
    let old = read(f.old_path.as_deref().unwrap_or(&f.path), &f.old_text);
    let new = read(&f.path, &f.new_text);
    for b in blocks {
        let mut free: BTreeSet<&str> = BTreeSet::new();
        let mut local: BTreeSet<&str> = BTreeSet::new();
        for a in b.atoms.iter().map(|&i| &atoms[i]) {
            let (side, no) = if a.removal { (&old, a.old_no) } else { (&new, a.new_no) };
            let line = side.as_ref().and_then(|s| s.get(no? as usize - 1));
            for n in &a.names {
                let here = line.is_some_and(|l| !l.contains(n));
                if here { local.insert(n) } else { free.insert(n) };
            }
        }
        b.local = local.difference(&free).map(|n| n.to_string()).collect();
    }
}

/// Cut the changes into atoms and blocks, several files at a time: reading their code is most of
/// the work.
pub fn build(ctx: &RepoCtx, files: Vec<FileChange>) -> Changes {
    let cut: Vec<(FileCut, Vec<Import>)> = ctx.compute(|| {
        files
            .par_iter()
            .enumerate()
            .map(|(fi, f)| {
                let mut cut = build_file(ctx, fi, f);
                scope_names(f, &cut.0, &mut cut.1);
                (cut, imports_of(f))
            })
            .collect()
    });
    let mut atoms: Vec<Atom> = Vec::new();
    let mut blocks: Vec<Block> = Vec::new();
    let mut parsed: Vec<reading::Parsed> = Vec::new();
    let mut imports: Vec<Vec<Import>> = Vec::new();
    for ((mut file_atoms, mut file_blocks, file_parsed), file_imports) in cut {
        imports.push(file_imports);
        parsed.push(file_parsed);
        // Atoms are numbered within their file so far.
        let first = atoms.len();
        file_atoms.iter_mut().for_each(|a| a.seq += first);
        file_blocks
            .iter_mut()
            .flat_map(|b| &mut b.atoms)
            .for_each(|i| *i += first);
        atoms.append(&mut file_atoms);
        blocks.append(&mut file_blocks);
    }
    Changes {
        files,
        atoms,
        blocks,
        parsed,
        imports,
        renames: Vec::new(),
        covered: HashMap::new(),
        staged: false,
        index: Default::default(),
    }
}

/// The atoms, blocks and definitions of one file.
fn build_file(ctx: &RepoCtx, fi: usize, f: &FileChange) -> FileCut {
    let n_lines: usize = f.hunks.iter().map(|h| h.lines.len()).sum();
    let parsed = reading::parse(f);
    if f.whole || is_lockfile(&f.path) || n_lines > MAX_LINES {
        return (Vec::new(), vec![whole_block(ctx, fi, f, &parsed)], parsed);
    }
    let hunks = realigned(f, &parsed);
    let old_path = f.old_path.as_deref().unwrap_or(&f.path);
    let old_refs = (f.old_text.len() <= MAX_PARSE)
        .then(|| symbols::references(old_path, &f.old_text))
        .flatten();
    let new_refs = (f.new_text.len() <= MAX_PARSE)
        .then(|| symbols::references(&f.path, &f.new_text))
        .flatten();
    let old_comments = (f.old_text.len() <= MAX_PARSE)
        .then(|| symbols::comment_lines(old_path, &f.old_text))
        .flatten();
    let new_comments = (f.new_text.len() <= MAX_PARSE)
        .then(|| symbols::comment_lines(&f.path, &f.new_text))
        .flatten();
    let mut atoms: Vec<Atom> = Vec::new();
    let mut hunk_of: Vec<usize> = Vec::new();
    for (hi, h) in hunks.iter().enumerate() {
        let text = hunk_text(h);
        let insert_at = if h.old_count == 0 {
            h.old_start
        } else {
            h.old_start - 1 + h.old_count
        } as usize;
        for (li, l) in h.lines.iter().enumerate() {
            if l.kind == ' ' {
                continue;
            }
            let removal = l.kind == '-';
            let (refs, comments, no, path) = if removal {
                (&old_refs, &old_comments, l.old_no, old_path)
            } else {
                (&new_refs, &new_comments, l.new_no, f.path.as_str())
            };
            let names = line_names(path, refs.as_deref(), no, &l.text);
            let comment = match (comments, no) {
                (Some(c), Some(n)) => c.get(n as usize - 1).copied().unwrap_or(false),
                _ => symbols::is_comment_line(path, &l.text),
            };
            atoms.push(Atom {
                id: hash_id(&[&f.path, "line", &text, &li.to_string()]),
                file: fi,
                removal,
                at: if removal {
                    l.old_no.unwrap_or(1).saturating_sub(1) as usize
                } else {
                    insert_at
                },
                seq: atoms.len(),
                text: l.text.clone(),
                no_newline: l.no_newline,
                old_no: l.old_no,
                new_no: l.new_no,
                names,
                comment,
            });
            hunk_of.push(hi);
        }
    }
    let ids: Vec<usize> = (0..atoms.len()).collect();
    if f.status != Status::Modified {
        let lines: Vec<DiffLine> = ids.iter().map(|&i| diff_line(&atoms[i])).collect();
        let touched = touched_by(&parsed, lines.clone());
        let (added, removed) = counts(&lines);
        let deleted = f.status == Status::Deleted;
        let label = label_for(&touched, &[]);
        let mut b = Block {
            id: hash_id(&[
                &f.path,
                "file",
                &format!("{:?}", f.status),
                &f.new_text,
                &f.old_text,
            ]),
            file: fi,
            path: f.path.clone(),
            file_block: true,
            whole: false,
            symbol: if deleted { "deleted file" } else { "new file" }.into(),
            label: if !label.is_empty() {
                label
            } else if deleted {
                "deleted".into()
            } else {
                "new file".into()
            },
            kind: Kind::Code,
            atoms: ids,
            preview: Vec::new(),
            more_lines: 0,
            added,
            removed,
            defines: if f.path.ends_with(".json") || deleted {
                Vec::new()
            } else {
                touched.defines()
            },
            touched,
            plus: BTreeSet::new(),
            minus: BTreeSet::new(),
        local: BTreeSet::new(),
            signature: BTreeSet::new(),
            rename: None,
            import_for: None,
        };
        fill_idents(&mut b, &atoms);
        b.kind = classify(&b, f, &atoms);
        return (atoms, vec![b], parsed);
    }
    let blocks = symbol_blocks(fi, f, &parsed, &atoms, &ids, &hunk_of);
    (atoms, blocks, parsed)
}

/// Names a line refers to: from the whole file's grammar or lexer when it was read, otherwise
/// from the line alone.
fn line_names(path: &str, refs: Option<&[Vec<String>]>, no: Option<u32>, text: &str) -> Vec<String> {
    match (refs, no) {
        (Some(r), Some(n)) => r.get(n as usize - 1).cloned().unwrap_or_default(),
        _ => symbols::line_names(path, text),
    }
}

/// Fill a block's `plus` and `minus` identifiers from its atoms.
fn fill_idents(b: &mut Block, atoms: &[Atom]) {
    for &i in &b.atoms {
        let a = &atoms[i];
        let set = if a.removal { &mut b.minus } else { &mut b.plus };
        set.extend(a.names.iter().cloned());
    }
}

/// One block for a whole file (binary, lock file, mode change, too large).
fn whole_block(ctx: &RepoCtx, fi: usize, f: &FileChange, parsed: &reading::Parsed) -> Block {
    let mut t = Touched::default();
    if !is_lockfile(&f.path) {
        for h in &f.hunks {
            t.merge(&reading::touched(parsed, h));
        }
    }
    let size = std::fs::metadata(ctx.path().join(&f.path))
        .map(|m| m.len())
        .unwrap_or(0)
        .to_string();
    let body: String = f.hunks.iter().map(hunk_text).collect();
    let lines: Vec<DiffLine> = f
        .hunks
        .iter()
        .flat_map(|h| h.lines.iter().cloned())
        .collect();
    let (added, removed) = counts(&lines);
    let label = match f.status {
        Status::Deleted => "deleted".to_string(),
        _ if f.hunks.is_empty() && f.status == Status::Modified => "mode or binary change".into(),
        _ if f.whole => "binary or non-text file".into(),
        _ if is_lockfile(&f.path) => "lock file".into(),
        _ => {
            let l = label_for(&t, &[]);
            if l.is_empty() {
                format!("{} lines", lines.len())
            } else {
                l
            }
        }
    };
    let status_word = match f.status {
        Status::Added => "added",
        Status::Deleted => "deleted",
        _ => "modified",
    };
    let mut b = Block {
        id: hash_id(&[&f.path, status_word, "whole", &size, &body]),
        file: fi,
        path: f.path.clone(),
        file_block: true,
        whole: true,
        symbol: match f.status {
            Status::Added => "new file",
            Status::Deleted => "deleted file",
            _ => "whole file",
        }
        .into(),
        label,
        kind: Kind::Code,
        atoms: Vec::new(),
        more_lines: lines.len().saturating_sub(PREVIEW_LINES),
        preview: lines.into_iter().take(PREVIEW_LINES).collect(),
        added,
        removed,
        defines: if f.path.ends_with(".json") || is_lockfile(&f.path) {
            Vec::new()
        } else {
            t.defines()
        },
        touched: t,
        plus: BTreeSet::new(),
        minus: BTreeSet::new(),
        local: BTreeSet::new(),
        signature: BTreeSet::new(),
        rename: None,
        import_for: None,
    };
    b.kind = classify(&b, f, &[]);
    b
}

/// Blocks of a modified text file: one per symbol, imports by what they serve, the rest of
/// the top level.
fn symbol_blocks(
    fi: usize,
    f: &FileChange,
    parsed: &reading::Parsed,
    atoms: &[Atom],
    ids: &[usize],
    hunk_of: &[usize],
) -> Vec<Block> {
    let json = f.path.to_ascii_lowercase().ends_with(".json");
    let mut signature: HashMap<usize, String> = HashMap::new();
    let mut keyed: Vec<Keyed> = ids
        .iter()
        .zip(hunk_of)
        .map(|(&i, &hunk)| {
            let a = &atoms[i];
            let (syms, other, line) = if a.removal {
                (&parsed.old, &parsed.new_names, a.old_no.unwrap_or(0))
            } else {
                (&parsed.new, &parsed.old_names, a.new_no.unwrap_or(0))
            };
            let c = reading::chain(syms, line);
            if let Some(s) = c.last()
                && s.start == line
                && other.contains(&s.name)
                && s.code
            {
                signature.insert(i, last_part(&s.name).to_string());
            }
            let fresh = c.iter().find(|s| !other.contains(&s.name));
            let pick = if json {
                c.first().copied()
            } else {
                fresh.copied().or(c.last().copied())
            };
            let key = match pick {
                Some(s) => Key::Sym(s.name.clone()),
                None if is_import_line(&f.path, &a.text) => Key::Imports,
                None if a.text.trim().is_empty() || a.comment => Key::Loose,
                None => Key::Top,
            };
            Keyed {
                key,
                fresh: fresh.is_some(),
                hunk,
            }
        })
        .collect();
    // Loose lines join the next line of the same hunk and side, else the previous one.
    for k in 0..keyed.len() {
        if keyed[k].key != Key::Loose {
            continue;
        }
        let side = atoms[ids[k]].removal;
        let same = |j: usize| keyed[j].hunk == keyed[k].hunk && atoms[ids[j]].removal == side;
        let next = (k + 1..keyed.len())
            .take_while(|&j| keyed[j].hunk == keyed[k].hunk)
            .find(|&j| same(j) && keyed[j].key != Key::Loose);
        let prev = (0..k)
            .rev()
            .take_while(|&j| keyed[j].hunk == keyed[k].hunk)
            .find(|&j| same(j) && keyed[j].key != Key::Loose);
        keyed[k].key = next
            .or(prev)
            .map(|j| keyed[j].key.clone())
            .unwrap_or(Key::Top);
        if keyed[k].key == Key::Loose {
            keyed[k].key = Key::Top;
        }
    }
    // A hunk that replaces a removed symbol with an added one line for line is a rename; the
    // removed symbol's lines then go with the new name everywhere.
    let mut renamed: HashMap<Key, Key> = HashMap::new();
    let hunks: BTreeSet<usize> = keyed.iter().map(|k| k.hunk).collect();
    for h in hunks {
        let side_keys = |removal: bool| -> (BTreeSet<Key>, usize, bool) {
            let mut keys = BTreeSet::new();
            let (mut n, mut fresh) = (0, true);
            for (k, &i) in keyed.iter().zip(ids) {
                if k.hunk == h && atoms[i].removal == removal {
                    keys.insert(k.key.clone());
                    n += 1;
                    fresh &= k.fresh;
                }
            }
            (keys, n, fresh)
        };
        let (old_keys, n_old, old_fresh) = side_keys(true);
        let (new_keys, n_new, new_fresh) = side_keys(false);
        if old_keys.len() == 1
            && new_keys.len() == 1
            && n_old == n_new
            && old_fresh
            && new_fresh
            && matches!(old_keys.first(), Some(Key::Sym(_)))
            && matches!(new_keys.first(), Some(Key::Sym(_)))
            && let (Some(from), Some(to)) = (old_keys.first(), new_keys.first())
        {
            renamed.insert(from.clone(), to.clone());
        }
    }
    for k in &mut keyed {
        if let Some(to) = renamed.get(&k.key) {
            k.key = to.clone();
        }
    }

    // Symbol and top-level blocks, in order of first appearance.
    let mut order: Vec<Key> = Vec::new();
    let mut members: HashMap<Key, Vec<usize>> = HashMap::new();
    let mut import_atoms: Vec<usize> = Vec::new();
    for (k, &i) in keyed.iter().zip(ids) {
        if k.key == Key::Imports {
            import_atoms.push(i);
            continue;
        }
        if !members.contains_key(&k.key) {
            order.push(k.key.clone());
        }
        members.entry(k.key.clone()).or_default().push(i);
    }
    let mut out: Vec<Block> = Vec::new();
    for key in &order {
        let list = members.remove(key).unwrap_or_default();
        let symbol = match key {
            Key::Sym(s) => s.clone(),
            _ => "top level".into(),
        };
        out.push(make_block(
            fi, f, parsed, atoms, list, symbol, &signature, None,
        ));
    }
    // Imports, grouped by the blocks of this file that use what they import.
    let mut by_targets: BTreeMap<Vec<usize>, Vec<usize>> = BTreeMap::new();
    for &i in &import_atoms {
        let a = &atoms[i];
        let names: BTreeSet<&String> = a.names.iter().collect();
        let targets: Vec<usize> = out
            .iter()
            .enumerate()
            .filter(|(_, b)| {
                let side = if a.removal { &b.minus } else { &b.plus };
                names.iter().any(|n| side.contains(*n))
            })
            .map(|(j, _)| j)
            .collect();
        by_targets.entry(targets).or_default().push(i);
    }
    for (targets, list) in by_targets {
        let symbol = "imports".to_string();
        let mut b = make_block(
            fi,
            f,
            parsed,
            atoms,
            list,
            symbol,
            &signature,
            Some(targets.clone()),
        );
        b.label = if targets.is_empty() {
            "imports".into()
        } else {
            let names: Vec<String> = targets.iter().map(|&t| out[t].symbol.clone()).collect();
            format!("imports for {}", and_list(&names))
        };
        out.push(b);
    }
    // Import targets are indices into this file's blocks; `globalize_imports` offsets them.
    out
}

/// A block from some atoms of a file, with its kind, label and what it touches.
#[allow(clippy::too_many_arguments)]
fn make_block(
    fi: usize,
    f: &FileChange,
    parsed: &reading::Parsed,
    atoms: &[Atom],
    list: Vec<usize>,
    symbol: String,
    signature: &HashMap<usize, String>,
    import_for: Option<Vec<usize>>,
) -> Block {
    let lines: Vec<DiffLine> = list.iter().map(|&i| diff_line(&atoms[i])).collect();
    let touched = touched_by(parsed, lines.clone());
    let (added, removed) = counts(&lines);
    let atom_ids: Vec<&str> = list.iter().map(|&i| atoms[i].id.as_str()).collect();
    let mut b = Block {
        id: hash_id(&[&f.path, "block", &symbol, &atom_ids.join(",")]),
        file: fi,
        path: f.path.clone(),
        file_block: false,
        whole: false,
        label: label_for(&touched, &lines),
        symbol,
        kind: Kind::Code,
        signature: list
            .iter()
            .filter_map(|i| signature.get(i).cloned())
            .collect(),
        atoms: list,
        preview: Vec::new(),
        more_lines: 0,
        added,
        removed,
        defines: if f.path.to_ascii_lowercase().ends_with(".json") || import_for.is_some() {
            Vec::new()
        } else {
            touched.defines()
        },
        touched,
        plus: BTreeSet::new(),
        minus: BTreeSet::new(),
        local: BTreeSet::new(),
        rename: None,
        import_for,
    };
    fill_idents(&mut b, atoms);
    b.kind = classify(&b, f, atoms);
    if matches!(b.kind, Kind::Code | Kind::Test) && b.import_for.is_none() {
        let gone: Vec<&String> = b.minus.difference(&b.plus).collect();
        let new: Vec<&String> = b.plus.difference(&b.minus).collect();
        if let ([r], [a]) = (gone.as_slice(), new.as_slice()) {
            b.rename = Some(((*r).clone(), (*a).clone()));
            let renamed_symbol = b
                .touched
                .added
                .iter()
                .any(|(_, n)| last_part(n) == a.as_str())
                && b.touched
                    .removed
                    .iter()
                    .any(|(_, n)| last_part(n) == r.as_str());
            if renamed_symbol {
                b.label = format!("{r} renamed to {a}");
            }
        }
    }
    b
}

/// Fix the per-file import targets to global block indices. `build` pushes the blocks of one
/// file together, so the offset is where that file's blocks start.
fn globalize_imports(blocks: &mut [Block]) {
    let mut start = 0;
    while start < blocks.len() {
        let file = blocks[start].file;
        let end = (start..blocks.len())
            .find(|&i| blocks[i].file != file)
            .unwrap_or(blocks.len());
        for b in &mut blocks[start..end] {
            if let Some(t) = &mut b.import_for {
                for x in t.iter_mut() {
                    *x += start;
                }
            }
        }
        start = end;
    }
}

/// Atoms and blocks, ready for grouping.
pub fn read(ctx: &RepoCtx, files: Vec<FileChange>) -> Changes {
    let mut ch = build(ctx, files);
    globalize_imports(&mut ch.blocks);
    ch
}

// ---------------------------------------------------------------------------------------------
// Realigning diffs
//
// A diff is often ambiguous: when a function is added after another, the old closing brace can
// be paired with either function's brace. Git picks one; when it picks the wrong one, the new
// function's block lacks its last line and the old function's block gains one, so committing
// either alone breaks the code. Among the equivalent diffs, prefer the one where added and
// removed symbols are complete.

/// One step of an edit script; line numbers are 1-based.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
enum Op {
    /// Old line equals new line.
    Eq(usize, usize),
    /// Old line removed.
    Del(usize),
    /// New line inserted.
    Ins(usize),
}

/// The edit script of zero-context hunks: every old and new line, 1-based.
fn script_of(hunks: &[Hunk], n_old: usize) -> Vec<Op> {
    let mut ops = Vec::new();
    let (mut o, mut n) = (1usize, 1usize);
    let mut sorted: Vec<&Hunk> = hunks.iter().collect();
    sorted.sort_by_key(|h| h.old_start);
    for h in sorted {
        let first_old = if h.old_count > 0 {
            h.old_start as usize
        } else {
            h.old_start as usize + 1
        };
        while o < first_old {
            ops.push(Op::Eq(o, n));
            o += 1;
            n += 1;
        }
        for _ in 0..h.old_count {
            ops.push(Op::Del(o));
            o += 1;
        }
        for _ in 0..h.new_count {
            ops.push(Op::Ins(n));
            n += 1;
        }
    }
    while o <= n_old {
        ops.push(Op::Eq(o, n));
        o += 1;
        n += 1;
    }
    ops
}

/// Lines inside symbols that exist on only one side.
fn fresh_lines(syms: &[symbols::Symbol], other: &HashSet<String>, n: usize) -> Vec<bool> {
    let mut out = vec![false; n + 2];
    for s in syms.iter().filter(|s| !other.contains(&s.name)) {
        let end = (s.end as usize).min(n);
        if let Some(lines) = out.get_mut(s.start as usize..=end) {
            lines.fill(true);
        }
    }
    out
}

/// Both sides of a file, for realigning a diff.
struct Sides<'a> {
    /// Old lines.
    old: &'a [&'a str],
    /// New lines.
    new: &'a [&'a str],
    /// Old lines inside a symbol that only the old side has.
    fresh_old: Vec<bool>,
    /// New lines inside a symbol that only the new side has.
    fresh_new: Vec<bool>,
}

impl Sides<'_> {
    /// Unchanged lines that sit inside an added or removed symbol.
    fn cost(&self, ops: &[Op]) -> usize {
        ops.iter()
            .map(|op| match *op {
                Op::Eq(o, n) => usize::from(self.fresh_old[o]) + usize::from(self.fresh_new[n]),
                _ => 0,
            })
            .sum()
    }
}

/// Equivalent windows for the change run `ops[s..e]`: each starts at the returned index and
/// replaces as many ops as it has.
fn alternatives(ops: &[Op], s: usize, e: usize, sides: &Sides) -> Vec<(usize, Vec<Op>)> {
    let dels: Vec<usize> = ops[s..e]
        .iter()
        .filter_map(|op| if let Op::Del(o) = op { Some(*o) } else { None })
        .collect();
    let ins: Vec<usize> = ops[s..e]
        .iter()
        .filter_map(|op| if let Op::Ins(n) = op { Some(*n) } else { None })
        .collect();
    let after: Vec<(usize, usize)> = ops[e..]
        .iter()
        .map_while(|op| {
            if let Op::Eq(o, n) = op {
                Some((*o, *n))
            } else {
                None
            }
        })
        .collect();
    let before: Vec<(usize, usize)> = ops[..s]
        .iter()
        .rev()
        .map_while(|op| {
            if let Op::Eq(o, n) = op {
                Some((*o, *n))
            } else {
                None
            }
        })
        .collect();
    let mut out = Vec::new();
    // Slide the tail of the insertions down past equal lines.
    if let (Some(&c), Some(&last)) = (ins.first(), ins.last()) {
        let d = last + 1;
        for p in 0..ins.len() {
            let start = c + p;
            let len = d - start;
            let mut s_ok = 0;
            while s_ok < len.min(after.len())
                && sides.new.get(start + s_ok - 1) == sides.new.get(d + s_ok - 1)
            {
                s_ok += 1;
                let mut w: Vec<Op> = dels.iter().map(|&o| Op::Del(o)).collect();
                w.extend((c..start).map(Op::Ins));
                w.extend((0..s_ok).map(|t| Op::Eq(after[t].0, start + t)));
                w.extend((start + s_ok..d + s_ok).map(Op::Ins));
                out.push((s, w));
            }
        }
        // A pure insertion can also slide up.
        if dels.is_empty() {
            let mut s_ok = 0;
            while s_ok < (d - c).min(before.len())
                && sides.new.get(d - 1 - s_ok - 1) == sides.new.get(c - 1 - s_ok - 1)
            {
                s_ok += 1;
                let mut w: Vec<Op> = (c - s_ok..d - s_ok).map(Op::Ins).collect();
                let olds: Vec<usize> = before[..s_ok].iter().rev().map(|&(o, _)| o).collect();
                w.extend(
                    olds.iter()
                        .enumerate()
                        .map(|(t, &o)| Op::Eq(o, d - s_ok + t)),
                );
                out.push((s - s_ok, w));
            }
        }
    }
    // The same for removals, on the old side.
    if let (Some(&a), Some(&last)) = (dels.first(), dels.last()) {
        let b = last + 1;
        for p in 0..dels.len() {
            let start = a + p;
            let len = b - start;
            let mut s_ok = 0;
            while s_ok < len.min(after.len())
                && sides.old.get(start + s_ok - 1) == sides.old.get(b + s_ok - 1)
            {
                s_ok += 1;
                let mut w: Vec<Op> = (a..start).map(Op::Del).collect();
                w.extend(ins.iter().map(|&n| Op::Ins(n)));
                w.extend((0..s_ok).map(|t| Op::Eq(start + t, after[t].1)));
                w.extend((start + s_ok..b + s_ok).map(Op::Del));
                out.push((s, w));
            }
        }
        if ins.is_empty() {
            let mut s_ok = 0;
            while s_ok < (b - a).min(before.len())
                && sides.old.get(b - 1 - s_ok - 1) == sides.old.get(a - 1 - s_ok - 1)
            {
                s_ok += 1;
                let mut w: Vec<Op> = (a - s_ok..b - s_ok).map(Op::Del).collect();
                let news: Vec<usize> = before[..s_ok].iter().rev().map(|&(_, n)| n).collect();
                w.extend(
                    news.iter()
                        .enumerate()
                        .map(|(t, &n)| Op::Eq(b - s_ok + t, n)),
                );
                out.push((s - s_ok, w));
            }
        }
    }
    out
}

/// Shift ambiguous insertions and deletions so that added and removed symbols are complete
/// (see the comment above [`Op`]).
fn realign_ops(mut ops: Vec<Op>, sides: &Sides) -> Vec<Op> {
    let mut i = 0;
    while i < ops.len() {
        if matches!(ops[i], Op::Eq(..)) {
            i += 1;
            continue;
        }
        let e = (i..ops.len())
            .find(|&j| matches!(ops[j], Op::Eq(..)))
            .unwrap_or(ops.len());
        let mut best: Option<(usize, Vec<Op>, isize)> = None;
        for (at, w) in alternatives(&ops, i, e, sides) {
            let gain = sides.cost(&ops[at..at + w.len()]) as isize - sides.cost(&w) as isize;
            if gain > 0 && best.as_ref().is_none_or(|b| gain > b.2) {
                best = Some((at, w, gain));
            }
        }
        let mut next = e;
        if let Some((at, w, _)) = best {
            next = at + w.len();
            ops.splice(at..at + w.len(), w);
        }
        i = next.max(i + 1);
    }
    ops
}

/// Zero-context hunks from an edit script.
fn hunks_of(ops: &[Op], old: &[&str], new: &[&str], old_ends: bool, new_ends: bool) -> Vec<Hunk> {
    let mut out = Vec::new();
    let (mut o_before, mut n_before) = (0usize, 0usize);
    let mut i = 0;
    while i < ops.len() {
        if let Op::Eq(o, n) = ops[i] {
            o_before = o;
            n_before = n;
            i += 1;
            continue;
        }
        let e = (i..ops.len())
            .find(|&j| matches!(ops[j], Op::Eq(..)))
            .unwrap_or(ops.len());
        let mut dels = Vec::new();
        let mut ins = Vec::new();
        for op in &ops[i..e] {
            match *op {
                Op::Del(o) => dels.push(o),
                Op::Ins(n) => ins.push(n),
                Op::Eq(..) => {}
            }
        }
        let mut lines: Vec<DiffLine> = dels
            .iter()
            .map(|&o| DiffLine {
                kind: '-',
                text: old[o - 1].to_string(),
                old_no: Some(o as u32),
                new_no: None,
                no_newline: o == old.len() && !old_ends,
                cut: 0,
            })
            .collect();
        lines.extend(ins.iter().map(|&n| DiffLine {
            kind: '+',
            text: new[n - 1].to_string(),
            old_no: None,
            new_no: Some(n as u32),
            no_newline: n == new.len() && !new_ends,
            cut: 0,
        }));
        let old_start = dels.first().copied().unwrap_or(o_before) as u32;
        let new_start = ins.first().copied().unwrap_or(n_before) as u32;
        let (oc, nc) = (dels.len() as u32, ins.len() as u32);
        if let Some(&o) = dels.last() {
            o_before = o;
        }
        if let Some(&n) = ins.last() {
            n_before = n;
        }
        out.push(Hunk {
            id: String::new(),
            header: format!("@@ -{old_start},{oc} +{new_start},{nc} @@"),
            old_start,
            old_count: oc,
            new_start,
            new_count: nc,
            lines,
        });
        i = e;
    }
    out
}

/// The hunks that turn one text into another.
pub(super) fn hunks_between(old: &str, new: &str) -> Vec<Hunk> {
    let ((old, old_ends), (new, new_ends)) = (reading::split_lines(old), reading::split_lines(new));
    let mut ops: Vec<Op> = Vec::new();
    for d in similar::capture_diff_slices(similar::Algorithm::Myers, &old, &new) {
        let (o, n) = (d.old_range(), d.new_range());
        if d.tag() == similar::DiffTag::Equal {
            ops.extend(o.zip(n).map(|(o, n)| Op::Eq(o + 1, n + 1)));
        } else {
            ops.extend(o.map(|o| Op::Del(o + 1)));
            ops.extend(n.map(|n| Op::Ins(n + 1)));
        }
    }
    hunks_of(&ops, &old, &new, old_ends, new_ends)
}

/// The file's hunks, realigned so added and removed symbols are complete.
fn realigned(f: &FileChange, parsed: &reading::Parsed) -> Vec<Hunk> {
    if f.status != Status::Modified || (parsed.old.is_empty() && parsed.new.is_empty()) {
        return f.hunks.clone();
    }
    let (old, old_ends) = reading::split_lines(&f.old_text);
    let (new, new_ends) = reading::split_lines(&f.new_text);
    let ops = script_of(&f.hunks, old.len());
    let ins = ops
        .iter()
        .filter(|op| matches!(op, Op::Ins(_) | Op::Eq(..)))
        .count();
    if ins != new.len() {
        // The hunks do not describe the texts; leave them as git wrote them.
        return f.hunks.clone();
    }
    let sides = Sides {
        old: &old,
        new: &new,
        fresh_old: fresh_lines(&parsed.old, &parsed.new_names, old.len()),
        fresh_new: fresh_lines(&parsed.new, &parsed.old_names, new.len()),
    };
    let fixed = realign_ops(ops.clone(), &sides);
    if fixed == ops {
        return f.hunks.clone();
    }
    hunks_of(&fixed, &old, &new, old_ends, new_ends)
}

// ---------------------------------------------------------------------------------------------
// Applying atoms

/// The old text with the given atoms (all of one file) applied. Any subset can be applied.
pub fn apply(old: &str, atoms: &[&Atom]) -> String {
    let (lines, ends) = reading::split_lines(old);
    let mut sorted: Vec<&&Atom> = atoms.iter().collect();
    sorted.sort_by_key(|a| (a.at, a.removal, a.seq));
    let last = lines.len().saturating_sub(1);
    let old_line = |i: usize| (lines[i], i != last || ends);
    let mut out: Vec<(&str, bool)> = Vec::new();
    let mut cursor = 0usize;
    for a in sorted {
        let at = a.at.min(lines.len());
        while cursor < at {
            out.push(old_line(cursor));
            cursor += 1;
        }
        if a.removal {
            if cursor == at && cursor < lines.len() {
                cursor += 1;
            }
        } else {
            out.push((a.text.as_str(), !a.no_newline));
        }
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

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn lock_files_pair_with_their_manifests() {
        assert!(locks("package.json", "pnpm-lock.yaml"));
        assert!(locks("web/package.json", "pnpm-lock.yaml"));
        assert!(locks("src-tauri/Cargo.toml", "src-tauri/Cargo.lock"));
        assert!(!locks("src-tauri/Cargo.toml", "pnpm-lock.yaml"));
        assert!(!locks("package.json", "web/pnpm-lock.yaml"));
    }

    #[test]
    fn imports_by_language() {
        assert!(is_import_line("a.ts", "import { x } from './x';"));
        assert!(is_import_line("a.rs", "use crate::core::git;"));
        assert!(is_import_line("a.py", "from x import y"));
        assert!(!is_import_line("a.ts", "const important = 1;"));
    }

    #[test]
    fn realigns_so_a_new_function_keeps_its_closing_brace() {
        let old = "export function search(q: string) {
  return q;
}
";
        let new = "export function search(q: string) {
  return q.trim();
}

export function highlightMatch(s: string) {
  return s;
}
";
        // How git pairs it: line 2 replaced by five lines, the old brace kept as the last one.
        let lines = |v: &[(char, &str, Option<u32>, Option<u32>)]| -> Vec<DiffLine> {
            v.iter()
                .map(|&(kind, text, old_no, new_no)| DiffLine {
                    kind,
                    text: text.into(),
                    old_no,
                    new_no,
                    no_newline: false,
                    cut: 0,
                })
                .collect()
        };
        let f = FileChange {
            path: "search.ts".into(),
            old_path: None,
            status: Status::Modified,
            whole: false,
            hunks: vec![Hunk {
                id: String::new(),
                header: String::new(),
                old_start: 2,
                old_count: 1,
                new_start: 2,
                new_count: 5,
                lines: lines(&[
                    ('-', "  return q;", Some(2), None),
                    ('+', "  return q.trim();", None, Some(2)),
                    ('+', "}", None, Some(3)),
                    ('+', "", None, Some(4)),
                    (
                        '+',
                        "export function highlightMatch(s: string) {",
                        None,
                        Some(5),
                    ),
                    ('+', "  return s;", None, Some(6)),
                ]),
            }],
            old_text: old.into(),
            new_text: new.into(),
        };
        let parsed = reading::parse(&f);
        let hunks = realigned(&f, &parsed);
        let shape: Vec<(u32, u32, u32, u32)> = hunks
            .iter()
            .map(|h| (h.old_start, h.old_count, h.new_start, h.new_count))
            .collect();
        assert_eq!(shape, [(2, 1, 2, 1), (3, 0, 4, 4)]);
        assert_eq!(hunks[1].lines.last().unwrap().text, "}");
        let all: Vec<&Hunk> = hunks.iter().collect();
        assert_eq!(reading::apply_hunks(old, &all), new);
    }

    #[test]
    fn hunks_between_two_texts() {
        let (old, new) = ("a\nb\nc\nd\n", "a\nB\nc\nd\ne\n");
        let hunks = hunks_between(old, new);
        assert_eq!(hunks.len(), 2);
        let all: Vec<&Hunk> = hunks.iter().collect();
        assert_eq!(reading::apply_hunks(old, &all), new);
    }

    #[test]
    fn applies_any_subset_of_lines() {
        let at = |removal: bool, at: usize, seq: usize, text: &str| Atom {
            id: String::new(),
            file: 0,
            removal,
            at,
            seq,
            text: text.into(),
            no_newline: false,
            old_no: None,
            new_no: None,
            names: Vec::new(),
            comment: false,
        };
        // Replace line 2 ("b") with "B1", "B2"; insert "x" after line 3.
        let atoms = [
            at(true, 1, 0, "b"),
            at(false, 2, 1, "B1"),
            at(false, 2, 2, "B2"),
            at(false, 3, 3, "x"),
        ];
        let all: Vec<&Atom> = atoms.iter().collect();
        assert_eq!(apply("a\nb\nc\n", &all), "a\nB1\nB2\nc\nx\n");
        assert_eq!(apply("a\nb\nc\n", &[&atoms[0]]), "a\nc\n");
        assert_eq!(
            apply("a\nb\nc\n", &[&atoms[2], &atoms[3]]),
            "a\nb\nB2\nc\nx\n"
        );
        assert_eq!(apply("a\nb\nc\n", &[]), "a\nb\nc\n");
    }
}