//! The splitter's view of uncommitted changes (M15): blocks cut at symbol boundaries, the
//! evidence that links blocks, grouping by that evidence, and messages per group.
//!
//! Every changed line is an atom that can be committed on its own. A block is the atoms of one
//! symbol (function, method, class, Vue block, CSS rule, top-level JSON key), the imports that
//! serve the same blocks, or the rest of a file's top level. Blocks only go into a group when a
//! strong link ties them together; blocks without one are left for the user to place.

use std::collections::{BTreeMap, BTreeSet, HashMap, HashSet};
use std::path::Path;

use serde::Serialize;

use crate::changes::{DiffLine, Hunk};
use crate::suggest::{
    self, FileChange, FileSummary, Groups, Status, Suggestion, Touched, and_list, dir_of,
    file_name, is_docs, is_test, tested_stem, topic,
};
use crate::symbols;

/// Blocks of files with more changed lines than this move only as a whole.
const MAX_LINES: usize = 2000;
/// Lines of a whole-file block sent for display.
const PREVIEW_LINES: usize = 60;
const SUMMARY_MAX: usize = 72;
/// Lines listed in a group's description.
const DESCRIBE_MAX: usize = 25;

/// What kind of change a block is, decided before grouping.
#[derive(Serialize, Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
#[serde(rename_all = "lowercase")]
pub enum Kind {
    Dependency,
    Code,
    Config,
    Test,
    Format,
    Comment,
    Docs,
}

/// One changed line.
#[derive(Debug, Clone)]
pub struct Atom {
    pub id: String,
    pub file: usize,
    pub removal: bool,
    /// Old lines before the place this line applies: a removal takes out old line `at + 1`,
    /// an addition is inserted after old line `at`.
    pub at: usize,
    /// Order of additions at the same place.
    pub seq: usize,
    pub text: String,
    pub no_newline: bool,
    pub old_no: Option<u32>,
    pub new_no: Option<u32>,
}

#[derive(Debug, Clone)]
pub struct Block {
    pub id: String,
    pub file: usize,
    pub path: String,
    /// Whether the block covers a whole added, deleted or binary file.
    pub file_block: bool,
    /// Committed only as the whole file: binary, mode changes, lock files, huge diffs.
    pub whole: bool,
    /// Header: the symbol, "imports", "top level", "new file".
    pub symbol: String,
    /// What happened: "highlightMatch (new)", "lines 12-18".
    pub label: String,
    pub kind: Kind,
    pub atoms: Vec<usize>,
    /// Lines shown for whole blocks.
    pub preview: Vec<DiffLine>,
    pub more_lines: usize,
    pub added: usize,
    pub removed: usize,
    pub touched: Touched,
    /// Identifiers on added and on removed lines, keywords left out.
    pub plus: BTreeSet<String>,
    pub minus: BTreeSet<String>,
    /// Names this block adds that others can use.
    pub defines: Vec<String>,
    /// Symbols whose first line (the signature) this block changes.
    pub signature: BTreeSet<String>,
    /// One identifier replaced by another throughout the block.
    pub rename: Option<(String, String)>,
    /// For import blocks: the blocks of the same file the imports serve.
    pub import_for: Option<Vec<usize>>,
}

pub struct Changes {
    pub files: Vec<FileChange>,
    pub atoms: Vec<Atom>,
    pub blocks: Vec<Block>,
}

pub fn hash_id(parts: &[&str]) -> String {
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

fn last_part(name: &str) -> &str {
    name.rsplit(['.', ':']).next().unwrap_or(name)
}

const KEYWORDS: &[&str] = &[
    "abstract",
    "and",
    "any",
    "as",
    "async",
    "await",
    "bool",
    "boolean",
    "break",
    "case",
    "catch",
    "class",
    "const",
    "continue",
    "crate",
    "def",
    "default",
    "defineProps",
    "del",
    "elif",
    "else",
    "enum",
    "export",
    "extends",
    "false",
    "final",
    "finally",
    "for",
    "from",
    "function",
    "impl",
    "import",
    "interface",
    "lambda",
    "let",
    "loop",
    "match",
    "mod",
    "mut",
    "new",
    "None",
    "not",
    "null",
    "number",
    "object",
    "pass",
    "private",
    "protected",
    "pub",
    "public",
    "raise",
    "readonly",
    "ref",
    "require",
    "return",
    "self",
    "Self",
    "static",
    "str",
    "string",
    "struct",
    "super",
    "switch",
    "this",
    "throw",
    "trait",
    "True",
    "False",
    "true",
    "try",
    "type",
    "typeof",
    "undefined",
    "use",
    "usize",
    "var",
    "void",
    "where",
    "while",
    "with",
    "yield",
    "String",
    "Vec",
    "Option",
    "Some",
    "Result",
    "Err",
    "u32",
    "u64",
    "i32",
    "i64",
    "f64",
    "div",
    "span",
    "template",
    "script",
    "style",
    "class",
    "lang",
    "setup",
];

fn idents(text: &str, out: &mut BTreeSet<String>) {
    let mut found = BTreeSet::new();
    suggest::identifiers(text, &mut found);
    out.extend(
        found
            .into_iter()
            .filter(|w| !KEYWORDS.contains(&w.as_str())),
    );
}

fn without_strings(line: &str) -> String {
    let mut out = String::new();
    let mut quote: Option<char> = None;
    for c in line.chars() {
        match quote {
            Some(q) if c == q => quote = None,
            Some(_) => {}
            None if matches!(c, '"' | '\'' | '`') => quote = Some(c),
            None => out.push(c),
        }
    }
    out
}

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

fn comment_markers(path: &str) -> &'static [&'static str] {
    let ext = path.rsplit('.').next().unwrap_or("").to_ascii_lowercase();
    match ext.as_str() {
        "py" | "sh" | "bash" | "yaml" | "yml" | "toml" | "rb" | "ps1" | "conf" | "ini" | "r" => {
            &["#"]
        }
        "css" | "scss" | "less" => &["/*", "*", "*/", "//"],
        "html" | "xml" | "svg" => &["<!--", "-->"],
        "vue" => &["//", "/*", "*", "*/", "<!--", "-->"],
        "sql" | "lua" => &["--"],
        _ => &["//", "/*", "*", "*/", "///", "//!"],
    }
}

fn is_comment(path: &str, text: &str) -> bool {
    let t = text.trim_start();
    !t.is_empty() && comment_markers(path).iter().any(|m| t.starts_with(m))
}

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

pub fn is_lockfile(path: &str) -> bool {
    let name = file_name(path);
    LOCKFILES.iter().any(|(_, locks)| locks.contains(&name))
}

fn is_manifest(path: &str) -> bool {
    let name = file_name(path);
    LOCKFILES.iter().any(|(m, _)| *m == name)
}

/// Whether `lock` is the lock file of the manifest at `manifest`: same folder or a parent
/// (workspaces keep one lock file at the root).
fn locks(manifest: &str, lock: &str) -> bool {
    let (m, l) = (file_name(manifest), file_name(lock));
    let pair = LOCKFILES.iter().any(|(mm, ls)| *mm == m && ls.contains(&l));
    let (md, ld) = (dir_of(manifest), dir_of(lock));
    pair && (ld.is_empty() || md == ld || md.starts_with(&format!("{ld}/")))
}

/// Files whose content is configuration rather than code.
fn plain(path: &str) -> bool {
    !symbols::supported(path) || path.to_ascii_lowercase().ends_with(".json")
}

fn counts(lines: &[DiffLine]) -> (usize, usize) {
    (
        lines.iter().filter(|l| l.kind == '+').count(),
        lines.iter().filter(|l| l.kind == '-').count(),
    )
}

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

fn diff_line(a: &Atom) -> DiffLine {
    DiffLine {
        kind: if a.removal { '-' } else { '+' },
        text: a.text.clone(),
        old_no: a.old_no,
        new_no: a.new_no,
        no_newline: a.no_newline,
    }
}

/// What a set of lines in one file touches, from a synthetic hunk.
fn touched_by(parsed: &suggest::Parsed, lines: Vec<DiffLine>) -> Touched {
    let h = Hunk {
        id: String::new(),
        header: String::new(),
        old_start: 0,
        old_count: 0,
        new_start: 0,
        new_count: 0,
        lines,
    };
    suggest::touched(parsed, &h)
}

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
        if !meaningful.is_empty() && meaningful.iter().all(|a| is_comment(path, &a.text)) {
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

#[derive(Clone, PartialEq, Eq, Hash, PartialOrd, Ord, Debug)]
enum Key {
    Sym(String),
    Imports,
    Top,
    /// Blank or comment line outside any symbol: goes with its neighbour.
    Loose,
}

struct Keyed {
    key: Key,
    /// The symbol does not exist on the other side (added or removed).
    fresh: bool,
    hunk: usize,
}

/// Cut the changes into atoms and blocks.
pub fn build(repo: &Path, files: Vec<FileChange>) -> Changes {
    let mut atoms: Vec<Atom> = Vec::new();
    let mut blocks: Vec<Block> = Vec::new();
    for (fi, f) in files.iter().enumerate() {
        let n_lines: usize = f.hunks.iter().map(|h| h.lines.len()).sum();
        let parsed = suggest::parse(f);
        if f.whole || is_lockfile(&f.path) || n_lines > MAX_LINES {
            blocks.push(whole_block(repo, fi, f, &parsed));
            continue;
        }
        let hunks = realigned(f, &parsed);
        let first = atoms.len();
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
                });
                hunk_of.push(hi);
            }
        }
        let ids: Vec<usize> = (first..atoms.len()).collect();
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
                signature: BTreeSet::new(),
                rename: None,
                import_for: None,
            };
            fill_idents(&mut b, &atoms);
            b.kind = classify(&b, f, &atoms);
            blocks.push(b);
            continue;
        }
        blocks.extend(symbol_blocks(fi, f, &parsed, &atoms, &ids, &hunk_of));
    }
    Changes {
        files,
        atoms,
        blocks,
    }
}

fn fill_idents(b: &mut Block, atoms: &[Atom]) {
    for &i in &b.atoms {
        let a = &atoms[i];
        let set = if a.removal { &mut b.minus } else { &mut b.plus };
        idents(&a.text, set);
    }
}

fn whole_block(repo: &Path, fi: usize, f: &FileChange, parsed: &suggest::Parsed) -> Block {
    let mut t = Touched::default();
    if !is_lockfile(&f.path) {
        for h in &f.hunks {
            t.merge(&suggest::touched(parsed, h));
        }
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
    parsed: &suggest::Parsed,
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
            let c = suggest::chain(syms, line);
            if let Some(s) = c.last()
                && s.start == line
                && other.contains(&s.name)
                && !matches!(s.kind, "selector" | "key" | "template" | "style")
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
                None if a.text.trim().is_empty() || is_comment(&f.path, &a.text) => Key::Loose,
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
        let mut names = BTreeSet::new();
        idents(&without_strings(&a.text), &mut names);
        let targets: Vec<usize> = out
            .iter()
            .enumerate()
            .filter(|(_, b)| {
                let side = if a.removal { &b.minus } else { &b.plus };
                names.iter().any(|n| side.contains(n))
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

#[allow(clippy::too_many_arguments)]
fn make_block(
    fi: usize,
    f: &FileChange,
    parsed: &suggest::Parsed,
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
pub fn read(repo: &Path, files: Vec<FileChange>) -> Changes {
    let mut ch = build(repo, files);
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

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
enum Op {
    Eq(usize, usize),
    Del(usize),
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

struct Sides<'a> {
    old: &'a [&'a str],
    new: &'a [&'a str],
    fresh_old: Vec<bool>,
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
            })
            .collect();
        lines.extend(ins.iter().map(|&n| DiffLine {
            kind: '+',
            text: new[n - 1].to_string(),
            old_no: None,
            new_no: Some(n as u32),
            no_newline: n == new.len() && !new_ends,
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

/// The file's hunks, realigned so added and removed symbols are complete.
fn realigned(f: &FileChange, parsed: &suggest::Parsed) -> Vec<Hunk> {
    if f.status != Status::Modified || (parsed.old.is_empty() && parsed.new.is_empty()) {
        return f.hunks.clone();
    }
    let (old, old_ends) = suggest::split_lines(&f.old_text);
    let (new, new_ends) = suggest::split_lines(&f.new_text);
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
// Evidence

#[derive(Debug, Clone, PartialEq)]
pub enum Why {
    /// `from` uses a name `to` adds.
    Uses(String),
    /// `from` updates calls to a symbol whose signature `to` changes.
    Calls(String),
    /// `from` is a test calling a symbol `to` adds or changes.
    Tests(String),
    /// `from` holds imports that `to` uses.
    ImportsFor,
    Rename(String, String),
    /// Lines removed in `from` reappear in `to`.
    Moved,
    Lockfile,
    Kind(Kind),
}

impl Why {
    /// Directed links pull the user into the group of what it uses; the others are mutual.
    fn directed(&self) -> bool {
        matches!(
            self,
            Why::Uses(_) | Why::Calls(_) | Why::Tests(_) | Why::ImportsFor
        )
    }
}

#[derive(Debug, Clone)]
pub struct Edge {
    pub from: usize,
    pub to: usize,
    pub why: Why,
}

fn significant(text: &str) -> Option<&str> {
    let t = text.trim();
    (t.len() >= 8 && t.chars().any(|c| c.is_alphanumeric())).then_some(t)
}

/// The strong links between blocks.
pub fn edges(ch: &Changes) -> Vec<Edge> {
    let blocks = &ch.blocks;
    let mut out: Vec<Edge> = Vec::new();
    let mut seen: HashSet<(usize, usize)> = HashSet::new();
    let codeish = |b: &Block| matches!(b.kind, Kind::Code | Kind::Test | Kind::Config);
    let mut definers: HashMap<&str, Vec<usize>> = HashMap::new();
    for (i, b) in blocks.iter().enumerate() {
        if codeish(b) {
            for d in &b.defines {
                definers.entry(d.as_str()).or_default().push(i);
            }
        }
    }
    for (u, b) in blocks.iter().enumerate() {
        if !codeish(b) || b.import_for.is_some() {
            continue;
        }
        let test = b.kind == Kind::Test;
        // Names this block uses that another adds.
        for name in &b.plus {
            for &d in definers.get(name.as_str()).into_iter().flatten() {
                let def = &blocks[d];
                if d == u
                    || !suggest::reaches(&b.path, &def.path, def.touched.public.contains(name))
                    || !seen.insert((u, d))
                {
                    continue;
                }
                let why = if test && blocks[d].kind != Kind::Test {
                    Why::Tests(name.clone())
                } else {
                    Why::Uses(name.clone())
                };
                out.push(Edge {
                    from: u,
                    to: d,
                    why,
                });
            }
        }
        for (d, other) in blocks.iter().enumerate() {
            if d == u || !codeish(other) || seen.contains(&(u, d)) {
                continue;
            }
            // Call sites of a symbol whose signature changed.
            let reach =
                |n: &str| suggest::reaches(&b.path, &other.path, other.touched.public.contains(n));
            if let Some(n) = other
                .signature
                .iter()
                .find(|n| b.plus.contains(*n) && b.minus.contains(*n) && reach(n))
            {
                seen.insert((u, d));
                out.push(Edge {
                    from: u,
                    to: d,
                    why: Why::Calls(n.clone()),
                });
                continue;
            }
            // Tests of a symbol that changed.
            if test && other.kind != Kind::Test {
                let changed = other.touched.changed.iter().map(|(_, n)| last_part(n));
                if let Some(n) = changed
                    .into_iter()
                    .find(|n| b.plus.contains(*n) && reach(n))
                {
                    seen.insert((u, d));
                    out.push(Edge {
                        from: u,
                        to: d,
                        why: Why::Tests(n.to_string()),
                    });
                }
            }
        }
    }
    for (i, b) in blocks.iter().enumerate() {
        for &t in b.import_for.iter().flatten() {
            out.push(Edge {
                from: i,
                to: t,
                why: Why::ImportsFor,
            });
        }
    }
    // The same rename in several blocks.
    let mut renames: BTreeMap<(String, String), Vec<usize>> = BTreeMap::new();
    for (i, b) in blocks.iter().enumerate() {
        if let Some(r) = &b.rename {
            renames.entry(r.clone()).or_default().push(i);
        }
    }
    for ((r, a), list) in renames {
        for w in list.windows(2) {
            out.push(Edge {
                from: w[0],
                to: w[1],
                why: Why::Rename(r.clone(), a.clone()),
            });
        }
    }
    // Moves: removed lines that reappear elsewhere.
    for (i, a) in blocks.iter().enumerate() {
        if a.kind == Kind::Format {
            continue;
        }
        let gone: HashSet<&str> = a
            .atoms
            .iter()
            .filter(|&&x| ch.atoms[x].removal)
            .filter_map(|&x| significant(&ch.atoms[x].text))
            .collect();
        if gone.is_empty() {
            continue;
        }
        for (j, b) in blocks.iter().enumerate() {
            if i == j || b.kind == Kind::Format {
                continue;
            }
            let hits = b
                .atoms
                .iter()
                .filter(|&&x| !ch.atoms[x].removal)
                .filter_map(|&x| significant(&ch.atoms[x].text))
                .filter(|t| gone.contains(t))
                .count();
            if hits >= 3 || (hits >= 2 && hits * 2 >= gone.len()) {
                out.push(Edge {
                    from: i,
                    to: j,
                    why: Why::Moved,
                });
            }
        }
    }
    // Manifests and their lock files.
    for (i, m) in blocks.iter().enumerate() {
        if m.kind != Kind::Dependency || !is_manifest(&m.path) {
            continue;
        }
        for (j, l) in blocks.iter().enumerate() {
            if is_lockfile(&l.path) && locks(&m.path, &l.path) {
                out.push(Edge {
                    from: i,
                    to: j,
                    why: Why::Lockfile,
                });
            }
        }
    }
    // Formatting, comments and docs gather in their own groups.
    for kind in [Kind::Format, Kind::Comment, Kind::Docs] {
        let list: Vec<usize> = (0..blocks.len())
            .filter(|&i| blocks[i].kind == kind)
            .collect();
        for w in list.windows(2) {
            out.push(Edge {
                from: w[0],
                to: w[1],
                why: Why::Kind(kind),
            });
        }
    }
    out
}

// ---------------------------------------------------------------------------------------------
// Grouping

#[derive(Debug, Clone, PartialEq)]
pub enum Place {
    Group(usize),
    Unsure,
}

pub struct Grouping {
    pub groups: Vec<Vec<usize>>,
    pub place: Vec<Place>,
    /// Blocks whose links point into more than one group.
    pub torn: HashSet<usize>,
    /// Blocks grouped only because their file is the only change in its folder.
    pub lone: HashSet<usize>,
    /// Blocks without links that joined the one group their file's other changes are in.
    pub by_file: HashSet<usize>,
}

fn rank(kinds: &BTreeSet<Kind>) -> u8 {
    match kinds.iter().collect::<Vec<_>>().as_slice() {
        [Kind::Dependency] => 0,
        [Kind::Test] => 2,
        [Kind::Format] => 3,
        [Kind::Comment] => 4,
        [Kind::Docs] => 5,
        _ => 1,
    }
}

pub fn group(ch: &Changes, edges: &[Edge]) -> Grouping {
    let n = ch.blocks.len();
    let mut g = Groups::new(n);
    // Formatting, comments and docs form their own group even when alone.
    let mut linked: Vec<bool> = ch
        .blocks
        .iter()
        .map(|b| matches!(b.kind, Kind::Format | Kind::Comment | Kind::Docs))
        .collect();
    // A Vue component's code stays in one commit: its template uses script names in ways the
    // parser does not link, so a component cut across commits rarely builds.
    for (fi, f) in ch.files.iter().enumerate() {
        if !f.path.ends_with(".vue") {
            continue;
        }
        let code: Vec<usize> = (0..n)
            .filter(|&i| {
                ch.blocks[i].file == fi
                    && matches!(ch.blocks[i].kind, Kind::Code | Kind::Test | Kind::Config)
            })
            .collect();
        if code.len() > 1 {
            for &i in &code {
                g.union(code[0], i);
                linked[i] = true;
            }
        }
    }
    let mut users: BTreeMap<usize, Vec<usize>> = BTreeMap::new();
    for e in edges {
        linked[e.from] = true;
        linked[e.to] = true;
        if e.why.directed() {
            users.entry(e.from).or_default().push(e.to);
        } else {
            g.union(e.from, e.to);
        }
    }
    // A user joins the group of what it uses. Helpers that are a block on their own come along
    // ("Add X and use it"), however many. When it uses two or more larger groups, it stays a
    // commit of its own, ordered after them (below), so each of those keeps its commit.
    let mut placed: HashSet<usize> = HashSet::new();
    loop {
        let mut changed = false;
        for (&u, targets) in &users {
            if placed.contains(&u) {
                continue;
            }
            let own = g.find(u);
            let comps: BTreeSet<usize> = targets
                .iter()
                .map(|&t| g.find(t))
                .filter(|&c| c != own)
                .collect();
            let mut sizes: HashMap<usize, usize> = HashMap::new();
            for i in 0..n {
                *sizes.entry(g.find(i)).or_default() += 1;
            }
            let big: Vec<usize> = comps.iter().copied().filter(|c| sizes[c] > 1).collect();
            for c in comps.iter().filter(|c| sizes[*c] == 1) {
                g.union(u, *c);
                changed = true;
            }
            if let [one] = big[..] {
                g.union(u, one);
                changed = true;
            }
            placed.insert(u);
        }
        if !changed {
            break;
        }
    }
    let mut size: HashMap<usize, usize> = HashMap::new();
    for i in 0..n {
        *size.entry(g.find(i)).or_default() += 1;
    }
    let torn: HashSet<usize> = users
        .keys()
        .copied()
        .filter(|u| !placed.contains(u) && size[&g.find(*u)] == 1)
        .collect();
    let alone =
        |g: &mut Groups, i: usize| size[&g.find(i)] == 1 && (!linked[i] || torn.contains(&i));

    // A block without links joins the group its file's other changes are in, when there is
    // exactly one: a struct field, an import or a constant usually belongs to the code next to
    // it, and left behind it makes that commit fail to build.
    let mut by_file: HashSet<usize> = HashSet::new();
    for i in 0..n {
        if linked[i]
            || !alone(&mut g, i)
            || !matches!(ch.blocks[i].kind, Kind::Code | Kind::Test | Kind::Config)
        {
            continue;
        }
        let mut homes: BTreeSet<usize> = BTreeSet::new();
        for j in 0..n {
            if j != i && ch.blocks[j].file == ch.blocks[i].file && !alone(&mut g, j) {
                homes.insert(g.find(j));
            }
        }
        if let [home] = homes.iter().copied().collect::<Vec<_>>()[..] {
            g.union(i, home);
            by_file.insert(i);
        }
    }
    // Sizes changed; the lone-file rule below looks only at blocks still on their own.
    let mut size: HashMap<usize, usize> = HashMap::new();
    for i in 0..n {
        *size.entry(g.find(i)).or_default() += 1;
    }
    let alone =
        |g: &mut Groups, i: usize| size[&g.find(i)] == 1 && (!linked[i] || torn.contains(&i));

    // A file with no links at all that is the only change in its folder forms its own group.
    let mut lone: HashSet<usize> = HashSet::new();
    let mut dirs: HashMap<&str, usize> = HashMap::new();
    for f in &ch.files {
        *dirs.entry(dir_of(&f.path)).or_default() += 1;
    }
    for (fi, f) in ch.files.iter().enumerate() {
        let of_file: Vec<usize> = (0..n).filter(|&i| ch.blocks[i].file == fi).collect();
        if of_file.is_empty() || dirs[dir_of(&f.path)] != 1 {
            continue;
        }
        if of_file.iter().all(|&i| !linked[i] && alone(&mut g, i)) {
            for w in of_file.windows(2) {
                g.union(w[0], w[1]);
            }
            lone.extend(of_file);
        }
    }
    let mut sets: Vec<Vec<usize>> = g
        .sets()
        .into_iter()
        .filter(|s| {
            !(s.len() == 1 && !lone.contains(&s[0]) && (!linked[s[0]] || torn.contains(&s[0])))
        })
        .collect();
    sets.sort_by_key(|s| {
        let kinds: BTreeSet<Kind> = s.iter().map(|&i| ch.blocks[i].kind).collect();
        (rank(&kinds), s[0])
    });
    let sets = after_what_they_use(sets, n, edges);
    let mut place = vec![Place::Unsure; n];
    for (gi, s) in sets.iter().enumerate() {
        for &i in s {
            place[i] = Place::Group(gi);
        }
    }
    Grouping {
        groups: sets,
        place,
        torn,
        lone,
        by_file,
    }
}

/// Order the groups so that a group comes after every group whose names it uses, keeping the
/// given order otherwise. In a cycle the earliest group goes first.
fn after_what_they_use(sets: Vec<Vec<usize>>, n: usize, edges: &[Edge]) -> Vec<Vec<usize>> {
    let mut group_of: Vec<Option<usize>> = vec![None; n];
    for (gi, s) in sets.iter().enumerate() {
        for &i in s {
            group_of[i] = Some(gi);
        }
    }
    let mut needs: Vec<BTreeSet<usize>> = vec![BTreeSet::new(); sets.len()];
    for e in edges.iter().filter(|e| e.why.directed()) {
        if let (Some(user), Some(def)) = (group_of[e.from], group_of[e.to])
            && user != def
        {
            needs[user].insert(def);
        }
    }
    let mut done = vec![false; sets.len()];
    let mut order = Vec::with_capacity(sets.len());
    while order.len() < sets.len() {
        let next = (0..sets.len())
            .find(|&gi| !done[gi] && needs[gi].iter().all(|&d| done[d]))
            .or_else(|| (0..sets.len()).find(|&gi| !done[gi]))
            .unwrap_or_default();
        done[next] = true;
        order.push(next);
    }
    let mut sets: Vec<Option<Vec<usize>>> = sets.into_iter().map(Some).collect();
    order.into_iter().filter_map(|gi| sets[gi].take()).collect()
}

// ---------------------------------------------------------------------------------------------
// Reasons

fn short(path: &str) -> &str {
    file_name(path)
}

/// Why each block is where it is.
pub fn reasons(ch: &Changes, edges: &[Edge], grouping: &Grouping) -> Vec<String> {
    let blocks = &ch.blocks;
    (0..blocks.len())
        .map(|i| {
            let here = &grouping.place[i];
            if *here == Place::Unsure {
                if grouping.torn.contains(&i) {
                    let mut seen: Vec<Place> = Vec::new();
                    let mut parts: Vec<String> = Vec::new();
                    for e in edges.iter().filter(|e| e.from == i && e.why.directed()) {
                        let p = grouping.place[e.to].clone();
                        if seen.contains(&p) {
                            continue;
                        }
                        seen.push(p);
                        let what = match &e.why {
                            Why::Uses(n) | Why::Calls(n) | Why::Tests(n) => n.clone(),
                            _ => blocks[e.to].symbol.clone(),
                        };
                        parts.push(format!("{what} ({})", short(&blocks[e.to].path)));
                    }
                    parts.truncate(3);
                    return format!(
                        "Needs {}, which are in different commits.",
                        and_list(&parts)
                    );
                }
                let mut text = "No link to other changes found.".to_string();
                let grouped = |j: usize| j != i && grouping.place[j] != Place::Unsure;
                let path = &blocks[i].path;
                let tested = is_test(path).then(|| tested_stem(path));
                if let Some(j) =
                    (0..blocks.len()).find(|&j| grouped(j) && blocks[j].file == blocks[i].file)
                {
                    text.push_str(&format!(" Same file as {}.", blocks[j].symbol));
                } else if let Some(j) = (0..blocks.len()).find(|&j| {
                    grouped(j)
                        && tested
                            .as_deref()
                            .is_some_and(|t| symbols::stem(&blocks[j].path).eq_ignore_ascii_case(t))
                }) {
                    text.push_str(&format!(" Its name matches {}.", short(&blocks[j].path)));
                } else if let Some(j) = (0..blocks.len())
                    .find(|&j| grouped(j) && dir_of(&blocks[j].path) == dir_of(path))
                {
                    text.push_str(&format!(" Same folder as {}.", short(&blocks[j].path)));
                }
                return text;
            }
            if grouping.lone.contains(&i) {
                return "Only change in its folder.".into();
            }
            if grouping.by_file.contains(&i) {
                return "No link found; every other change in this file is in this commit.".into();
            }
            let mut mine: Vec<&Edge> = edges
                .iter()
                .filter(|e| {
                    (e.from == i && grouping.place[e.to] == *here)
                        || (e.to == i && grouping.place[e.from] == *here)
                })
                .collect();
            // A commit of its own after the groups it uses.
            let before: Vec<&Edge> = edges
                .iter()
                .filter(|e| e.from == i && e.why.directed() && grouping.place[e.to] != *here)
                .collect();
            if mine.is_empty() && before.len() > 1 {
                let mut seen: Vec<Place> = Vec::new();
                let mut parts: Vec<String> = Vec::new();
                for e in before {
                    let p = grouping.place[e.to].clone();
                    if seen.contains(&p) {
                        continue;
                    }
                    seen.push(p);
                    let what = match &e.why {
                        Why::Uses(n) | Why::Calls(n) | Why::Tests(n) => n.clone(),
                        _ => blocks[e.to].symbol.clone(),
                    };
                    parts.push(format!("{what} ({})", short(&blocks[e.to].path)));
                }
                if parts.len() > 1 {
                    parts.truncate(3);
                    return format!("Uses {}, which are committed before it.", and_list(&parts));
                }
            }
            if mine.is_empty() {
                mine = edges.iter().filter(|e| e.from == i || e.to == i).collect();
            }
            if mine.is_empty() {
                return match blocks[i].kind {
                    Kind::Format => "Formatting only.".into(),
                    Kind::Comment => "Comments only.".into(),
                    Kind::Docs => "Documentation.".into(),
                    _ => String::new(),
                };
            }
            mine.sort_by_key(|e| (matches!(e.why, Why::Kind(_)), e.to == i));
            let Some(e) = mine.first() else {
                return String::new();
            };
            let other = if e.from == i { e.to } else { e.from };
            let op = short(&blocks[other].path);
            let outgoing = e.from == i;
            match (&e.why, outgoing) {
                (Why::Uses(n), true) => format!("Uses {n} from {op}."),
                (Why::Uses(n), false) => format!("Adds {n}, used in {op}."),
                (Why::Calls(n), true) => format!("Updates calls to {n}."),
                (Why::Calls(n), false) => format!("Changes {n}, called in {op}."),
                (Why::Tests(n), true) => format!("Tests {n}."),
                (Why::Tests(_), false) => format!("Tested in {op}."),
                (Why::ImportsFor, true) => format!("Imports for {}.", blocks[other].symbol),
                (Why::ImportsFor, false) => "Its imports come with it.".into(),
                (Why::Rename(r, a), _) => format!("Same rename: {r} to {a}."),
                (Why::Moved, true) => format!("Moved to {op}."),
                (Why::Moved, false) => format!("Moved from {op}."),
                (Why::Lockfile, _) => "Manifest and lock file change together.".into(),
                (Why::Kind(Kind::Format), _) => "Formatting only.".into(),
                (Why::Kind(Kind::Comment), _) => "Comments only.".into(),
                (Why::Kind(_), _) => "Documentation.".into(),
            }
        })
        .collect()
}

// ---------------------------------------------------------------------------------------------
// Messages

fn fits(s: String) -> Option<String> {
    (s.len() <= SUMMARY_MAX).then_some(s)
}

fn files_phrase(paths: &[&str]) -> String {
    let names: Vec<String> = dedup(paths.iter().map(|p| file_name(p).to_string()));
    if names.len() > 3 {
        format!("{} files", names.len())
    } else {
        and_list(&names)
    }
}

fn dedup(items: impl Iterator<Item = String>) -> Vec<String> {
    let mut out: Vec<String> = Vec::new();
    for i in items {
        if !out.contains(&i) {
            out.push(i);
        }
    }
    out
}

fn clean_version(v: &str) -> &str {
    v.trim_start_matches(['^', '~', '=', '>', '<', ' ', 'v'])
}

/// `"vue": "^3.5.13"` or `vue = "3.5"` or `vue = { version = "3.5" }`.
fn dependency_line(text: &str) -> Option<(String, String)> {
    let t = text.trim().trim_end_matches(',');
    let looks_like_version = |v: &str| {
        v.chars()
            .next()
            .is_some_and(|c| c.is_ascii_digit() || "^~=<>*".contains(c))
            || v.starts_with("workspace:")
    };
    if let Some(rest) = t.strip_prefix('"') {
        let (name, rest) = rest.split_once('"')?;
        let v = rest.trim_start().strip_prefix(':')?.trim();
        let v = v.strip_prefix('"')?.split('"').next()?;
        return looks_like_version(v).then(|| (name.to_string(), v.to_string()));
    }
    let (name, rest) = t.split_once('=')?;
    let name = name.trim();
    if name.is_empty() || name.contains(' ') || name.starts_with('[') {
        return None;
    }
    let rest = rest.trim();
    let v = if let Some(inner) = rest.strip_prefix('{') {
        let at = inner.find("version")?;
        inner[at..].split('"').nth(1)?
    } else {
        rest.strip_prefix('"')?.split('"').next()?
    };
    looks_like_version(v).then(|| (name.to_string(), v.to_string()))
}

fn dependency_summary(ch: &Changes, blocks: &[&Block]) -> Option<String> {
    let mut plus: BTreeMap<String, String> = BTreeMap::new();
    let mut minus: BTreeMap<String, String> = BTreeMap::new();
    for b in blocks.iter().filter(|b| is_manifest(&b.path)) {
        for &a in &b.atoms {
            let atom = &ch.atoms[a];
            if let Some((n, v)) = dependency_line(&atom.text) {
                if atom.removal {
                    minus.insert(n, v);
                } else {
                    plus.insert(n, v);
                }
            }
        }
    }
    let mut updated: Vec<(String, String)> = Vec::new();
    let mut added: Vec<String> = Vec::new();
    for (n, v) in &plus {
        match minus.get(n) {
            Some(old) if old != v => updated.push((n.clone(), clean_version(v).to_string())),
            Some(_) => {}
            None => added.push(n.clone()),
        }
    }
    let removed: Vec<String> = minus
        .keys()
        .filter(|n| !plus.contains_key(*n))
        .cloned()
        .collect();
    let total = updated.len() + added.len() + removed.len();
    let names: Vec<String> = updated
        .iter()
        .map(|(n, _)| n.clone())
        .chain(added.iter().cloned())
        .chain(removed.iter().cloned())
        .collect();
    let s = match (updated.as_slice(), added.as_slice(), removed.as_slice()) {
        (_, _, _) if total == 0 => return None,
        ([(n, v)], [], []) => format!("Update {n} to {v}"),
        ([], [n], []) => format!("Add dependency {n}"),
        ([], [], [n]) => format!("Remove dependency {n}"),
        (_, [], []) if total <= 3 => format!("Update {}", and_list(&names)),
        ([], _, []) if total <= 3 => format!("Add dependencies {}", and_list(&names)),
        ([], [], _) if total <= 3 => format!("Remove dependencies {}", and_list(&names)),
        _ if total <= 3 => format!("Update dependencies ({})", names.join(", ")),
        _ => format!("Update {total} dependencies"),
    };
    fits(s)
}

/// The message for a set of blocks.
pub fn message(ch: &Changes, members: &[usize]) -> Suggestion {
    let blocks: Vec<&Block> = members.iter().map(|&i| &ch.blocks[i]).collect();
    if blocks.is_empty() {
        return Suggestion {
            summary: String::new(),
            description: String::new(),
        };
    }
    let paths: Vec<&str> = blocks.iter().map(|b| b.path.as_str()).collect();
    let kinds: BTreeSet<Kind> = blocks.iter().map(|b| b.kind).collect();
    let only = |k: Kind| kinds.len() == 1 && kinds.contains(&k);
    let summary = if only(Kind::Format) {
        fits(format!("Format {}", files_phrase(&paths)))
    } else if only(Kind::Comment) {
        fits(format!("Update comments in {}", files_phrase(&paths)))
    } else if kinds.iter().all(|k| *k == Kind::Dependency) {
        dependency_summary(ch, &blocks)
    } else {
        None
    };
    let summary = summary
        .or_else(|| move_summary(&blocks))
        .or_else(|| rename_summary(&blocks))
        .or_else(|| definer_summary(&blocks));
    let summary = summary.unwrap_or_else(|| suggest::message(&file_summaries(ch, &blocks)).summary);
    let description = if blocks.len() == 1 {
        String::new()
    } else {
        let mut lines: Vec<String> = blocks
            .iter()
            .map(|b| {
                if b.file_block || b.symbol == b.label || b.label.contains(&b.symbol) {
                    format!("- {}: {}", b.path, b.label)
                } else {
                    format!("- {}, {}: {}", b.path, b.symbol, b.label)
                }
            })
            .collect();
        lines = dedup(lines.into_iter());
        if lines.len() > DESCRIBE_MAX {
            let more = lines.len() - DESCRIBE_MAX + 1;
            lines.truncate(DESCRIBE_MAX - 1);
            lines.push(format!("- and {more} more"));
        }
        lines.join("\n")
    };
    Suggestion {
        summary,
        description,
    }
}

/// "Move slugify to text.ts": definitions removed in some blocks and added in others.
fn move_summary(blocks: &[&Block]) -> Option<String> {
    let names = |list: &[(&'static str, String)]| -> BTreeSet<String> {
        list.iter().map(|(_, n)| last_part(n).to_string()).collect()
    };
    let gone: BTreeSet<String> = blocks
        .iter()
        .flat_map(|b| names(&b.touched.removed))
        .collect();
    let new: BTreeSet<String> = blocks
        .iter()
        .flat_map(|b| names(&b.touched.added))
        .collect();
    let moved: Vec<String> = gone.intersection(&new).cloned().collect();
    if moved.is_empty() {
        return None;
    }
    let part = |b: &Block| {
        names(&b.touched.removed)
            .iter()
            .chain(&names(&b.touched.added))
            .any(|n| moved.contains(n))
    };
    if !blocks.iter().all(|b| b.import_for.is_some() || part(b)) {
        return None;
    }
    let targets: Vec<String> = dedup(
        blocks
            .iter()
            .filter(|b| names(&b.touched.added).iter().any(|n| moved.contains(n)))
            .map(|b| file_name(&b.path).to_string()),
    );
    let mut shown = moved.clone();
    shown.truncate(2);
    let what = if moved.len() > 2 {
        format!("{} and {} more", shown.join(", "), moved.len() - 2)
    } else {
        and_list(&shown)
    };
    fits(format!("Move {what} to {}", and_list(&targets))).or_else(|| fits(format!("Move {what}")))
}

fn rename_summary(blocks: &[&Block]) -> Option<String> {
    let code: Vec<&&Block> = blocks
        .iter()
        .filter(|b| matches!(b.kind, Kind::Code | Kind::Test) && b.import_for.is_none())
        .collect();
    let pairs: Vec<&(String, String)> = code.iter().filter_map(|b| b.rename.as_ref()).collect();
    let first = pairs.first()?;
    if pairs.len() < 2 || pairs.iter().any(|p| p != first) || pairs.len() * 2 < code.len() {
        return None;
    }
    let files = dedup(blocks.iter().map(|b| b.path.clone())).len();
    let base = format!("Rename {} to {}", first.0, first.1);
    fits(if files > 1 {
        format!("{base} ({files} files)")
    } else {
        base
    })
}

/// Whether block `user` uses the name `n` that block `def` adds.
fn uses_from(user: &Block, def: &Block, n: &str) -> bool {
    user.plus.contains(n) && suggest::reaches(&user.path, &def.path, def.touched.public.contains(n))
}

/// "Add highlightMatch and use it in search and results": one block adds names that the
/// others use.
fn definer_summary(blocks: &[&Block]) -> Option<String> {
    let defining: Vec<(usize, Vec<String>)> = blocks
        .iter()
        .enumerate()
        .filter_map(|(i, d)| {
            let used: Vec<String> = d
                .defines
                .iter()
                .filter(|n| {
                    blocks
                        .iter()
                        .enumerate()
                        .any(|(j, u)| j != i && uses_from(u, d, n))
                })
                .cloned()
                .collect();
            (!used.is_empty()).then_some((i, used))
        })
        .collect();
    let [(d, names)] = defining.as_slice() else {
        return None;
    };
    let users: Vec<String> = dedup(
        blocks
            .iter()
            .enumerate()
            .filter(|(j, u)| *j != *d && names.iter().any(|n| uses_from(u, blocks[*d], n)))
            .map(|(_, u)| topic(&u.path)),
    );
    let mut names = names.clone();
    names.truncate(2);
    let what = and_list(&names);
    let it = if names.len() == 1 { "it" } else { "them" };
    fits(format!("Add {what} and use {it} in {}", and_list(&users)))
        .or_else(|| fits(format!("Add {what} and use {it} in {} files", users.len())))
}

fn file_summaries(ch: &Changes, blocks: &[&Block]) -> Vec<FileSummary> {
    let mut by_file: Vec<(usize, Touched, bool)> = Vec::new();
    for b in blocks {
        match by_file.iter_mut().find(|(f, _, _)| *f == b.file) {
            Some((_, t, whole)) => {
                t.merge(&b.touched);
                *whole |= b.file_block;
            }
            None => by_file.push((b.file, b.touched.clone(), b.file_block)),
        }
    }
    by_file.sort_by_key(|(f, _, _)| *f);
    by_file
        .into_iter()
        .map(|(f, touched, whole)| {
            let file = &ch.files[f];
            FileSummary {
                path: file.path.clone(),
                old_path: file.old_path.clone(),
                status: if whole { file.status } else { Status::Modified },
                touched,
            }
        })
        .collect()
}

// ---------------------------------------------------------------------------------------------
// Applying atoms

/// The old text with the given atoms (all of one file) applied. Any subset can be applied.
pub fn apply(old: &str, atoms: &[&Atom]) -> String {
    let (lines, ends) = suggest::split_lines(old);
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
    fn dependency_lines_from_json_and_toml() {
        assert_eq!(
            dependency_line(r#"    "vue": "^3.5.13","#),
            Some(("vue".into(), "^3.5.13".into()))
        );
        assert_eq!(dependency_line(r#"  "name": "card","#), None);
        assert_eq!(
            dependency_line(r#"serde = { version = "1.0", features = ["derive"] }"#),
            Some(("serde".into(), "1.0".into()))
        );
        assert_eq!(
            dependency_line(r#"notify-rust = "4.19.0""#),
            Some(("notify-rust".into(), "4.19.0".into()))
        );
        assert_eq!(
            dependency_line("edition = \"2024\""),
            Some(("edition".into(), "2024".into()))
        );
    }

    #[test]
    fn lock_files_pair_with_their_manifests() {
        assert!(locks("package.json", "pnpm-lock.yaml"));
        assert!(locks("web/package.json", "pnpm-lock.yaml"));
        assert!(locks("src-tauri/Cargo.toml", "src-tauri/Cargo.lock"));
        assert!(!locks("src-tauri/Cargo.toml", "pnpm-lock.yaml"));
        assert!(!locks("package.json", "web/pnpm-lock.yaml"));
    }

    #[test]
    fn imports_and_comments_by_language() {
        assert!(is_import_line("a.ts", "import { x } from './x';"));
        assert!(is_import_line("a.rs", "use crate::git;"));
        assert!(is_import_line("a.py", "from x import y"));
        assert!(!is_import_line("a.ts", "const important = 1;"));
        assert!(is_comment("a.py", "  # note"));
        assert!(!is_comment("a.css", "#main {"));
        assert!(is_comment("a.rs", "/// docs"));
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
        let parsed = suggest::parse(&f);
        let hunks = realigned(&f, &parsed);
        let shape: Vec<(u32, u32, u32, u32)> = hunks
            .iter()
            .map(|h| (h.old_start, h.old_count, h.new_start, h.new_count))
            .collect();
        assert_eq!(shape, [(2, 1, 2, 1), (3, 0, 4, 4)]);
        assert_eq!(hunks[1].lines.last().unwrap().text, "}");
        let all: Vec<&Hunk> = hunks.iter().collect();
        assert_eq!(suggest::apply_hunks(old, &all), new);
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
