//! Evidence: why one change belongs with, or after, another.
//!
//! Two layers share this module. Between the blocks of the uncommitted changes, `edges` finds
//! the strong links (a name used, a call updated, a test, imports, the same rename, a move, a
//! manifest and its lock file). Between whole changes (a planned commit, or a commit that already
//! exists on a branch), `builds_on` answers the one question the brancher asks: does the later
//! change need the earlier one? Both read names from the grammar, never from plain words.

use std::collections::{BTreeMap, BTreeSet, HashMap, HashSet};

use rayon::prelude::*;

use crate::core::repo_ctx::RepoCtx;
use super::units::{Block, Changes, Kind, is_lockfile, is_manifest, last_part, locks};
use crate::services::changes::imports;
use crate::services::changes::reading::{self, FileChange, Status, Touched};
use crate::services::changes::symbols;


/// Why one block of changes needs another, or belongs with it.
#[derive(Debug, Clone, PartialEq)]
pub enum Why {
    /// `from` uses a name `to` adds.
    Uses(String),
    /// `from` updates calls to a symbol whose signature `to` changes.
    Calls(String),
    /// `from` is a test calling a symbol `to` adds or changes.
    Tests(String),
    /// `from` is a test that ran a definition `to` changes, by its coverage.
    Runs(String),
    /// `from` uses a name whose definition `to` changes.
    Follows(String),
    /// `from` removes a definition and `to` removes a use of it.
    Drops(String),
    /// `from` is markup with a class that a style rule in `to` is for.
    Styles(String),
    /// `from` names a key of a data file, which `to` adds or changes (`t('dialogs.review.title')`).
    Key(String),
    /// `from` holds imports that `to` uses.
    ImportsFor,
    /// Both blocks make the same rename (old name, new name).
    Rename(String, String),
    /// `from` imports a file from where `to` moved it (the file's new name).
    Path(String),
    /// Lines removed in `from` reappear in `to`.
    Moved,
    /// `from` changes dependencies in a manifest and `to` is its lock file.
    Lockfile,
    /// Both blocks are formatting, comments or docs, which gather in groups of their own.
    Kind(Kind),
}

impl Why {
    /// Directed links pull the user into the group of what it uses; the others are mutual.
    pub(super) fn directed(&self) -> bool {
        matches!(
            self,
            Why::Uses(_)
                | Why::Calls(_)
                | Why::Tests(_)
                | Why::Runs(_)
                | Why::Follows(_)
                | Why::Drops(_)
                | Why::Styles(_)
                | Why::Key(_)
                | Why::ImportsFor
        )
    }
}

/// A link between two blocks of the changes.
#[derive(Debug, Clone)]
pub struct Edge {
    /// The block that has the link.
    pub from: usize,
    /// The block it links to.
    pub to: usize,
    /// Why they are linked.
    pub why: Why,
}

/// A trimmed line long enough (8+ chars, some alphanumeric) to count as moved when it
/// reappears.
fn significant(text: &str) -> Option<&str> {
    let t = text.trim();
    (t.len() >= 8 && t.chars().any(|c| c.is_alphanumeric())).then_some(t)
}

/// Words that may be classes in some text: letters, digits, `-` and `_`, four or more.
fn class_words(text: &str) -> impl Iterator<Item = &str> {
    text.split(|c: char| !c.is_alphanumeric() && c != '-' && c != '_').filter(|w| w.len() >= 4)
}

/// Links from markup to the style rules for its classes: in the same file, or in a style sheet.
fn styled(ch: &Changes) -> Vec<Edge> {
    let sheet = |p: &str| [".css", ".scss", ".less"].iter().any(|e| p.ends_with(e));
    // The classes each style rule is for, from its selector.
    let mut rules: HashMap<&str, Vec<usize>> = HashMap::new();
    for (i, b) in ch.blocks.iter().enumerate() {
        let selectors = b.touched.added.iter().chain(&b.touched.changed).chain(&b.touched.removed);
        for (_, n) in selectors.filter(|(k, _)| *k == "rule") {
            for part in n.split('.').skip(1) {
                if let Some(class) = class_words(part).next().filter(|c| part.starts_with(*c)) {
                    let list = rules.entry(class).or_default();
                    if list.last() != Some(&i) {
                        list.push(i);
                    }
                }
            }
        }
    }
    let mut out = Vec::new();
    let mut seen = HashSet::new();
    for (u, b) in ch.blocks.iter().enumerate() {
        if rules.is_empty() || sheet(&b.path) || is_aside(b.kind) {
            continue;
        }
        for a in b.atoms.iter().map(|&a| &ch.atoms[a]).filter(|a| a.text.contains("class")) {
            for w in class_words(&a.text) {
                for &d in rules.get(w).into_iter().flatten() {
                    let def = &ch.blocks[d];
                    if d != u && (def.file == b.file || sheet(&def.path)) && seen.insert((u, d)) {
                        out.push(Edge {
                            from: u,
                            to: d,
                            why: Why::Styles(w.to_string()),
                        });
                    }
                }
            }
        }
    }
    out
}

/// The paths of the changed files.
fn paths(ch: &Changes) -> Vec<&str> {
    ch.files.iter().map(|f| f.path.as_str()).collect()
}

/// A test that ran more changed blocks than this says little about any of them.
const MAX_COVERED: usize = 3;

/// Links from a test to the changed code it runs, for tests that no name links to any code.
fn covered(ch: &Changes, found: &[Edge]) -> Vec<Edge> {
    let mut out = Vec::new();
    for (path, ran) in &ch.covered {
        let mine: Vec<usize> = (0..ch.blocks.len())
            .filter(|&i| ch.blocks[i].path == *path && ch.blocks[i].kind == Kind::Test)
            .filter(|&i| ch.blocks[i].import_for.is_none())
            .filter(|&i| !found.iter().any(|e| e.from == i && ch.blocks[e.to].kind != Kind::Test))
            .collect();
        let code: Vec<(usize, &str)> = ch
            .blocks
            .iter()
            .enumerate()
            .filter(|(_, b)| b.kind == Kind::Code)
            .filter_map(|(i, b)| {
                let names = ran.get(&b.path)?;
                let changed = b.touched.changed.iter().find(|(_, n)| names.contains(n))?;
                Some((i, last_part(&changed.1)))
            })
            .collect();
        if code.len() > MAX_COVERED {
            continue;
        }
        for &from in &mine {
            for &(to, name) in &code {
                out.push(Edge { from, to, why: Why::Runs(name.to_string()) });
            }
        }
    }
    out.sort_by_key(|e| (e.from, e.to));
    out
}

/// Links from code to the keys of data files it names with a dotted path: the key itself and what
/// is around it, a key or the file's name.
fn keyed(ch: &Changes) -> Vec<Edge> {
    // The last two parts of each key's path, with the file's name in front.
    let mut keys: HashMap<(&str, &str), Vec<usize>> = HashMap::new();
    for (i, b) in ch.blocks.iter().enumerate().filter(|(_, b)| b.kind == Kind::Config) {
        for (_, name) in b.touched.added.iter().chain(&b.touched.changed).chain(&b.touched.removed) {
            let mut parts = name.rsplit('.');
            if let Some(key) = parts.next().filter(|k| k.len() >= 3) {
                keys.entry((parts.next().unwrap_or(symbols::stem(&b.path)), key)).or_default().push(i);
            }
        }
    }
    let mut out = Vec::new();
    let mut seen = HashSet::new();
    for (u, b) in ch.blocks.iter().enumerate() {
        if keys.is_empty() || !matches!(b.kind, Kind::Code | Kind::Test) {
            continue;
        }
        for a in b.atoms.iter().map(|&a| &ch.atoms[a]) {
            for quoted in a.text.split(['\'', '"', '`']).skip(1).step_by(2).filter(|q| q.contains('.')) {
                let mut parts = quoted.split('.').peekable();
                while let (Some(around), Some(&key)) = (parts.next(), parts.peek()) {
                    for &d in keys.get(&(around, key)).into_iter().flatten() {
                        if seen.insert((u, d)) {
                            out.push(Edge { from: u, to: d, why: Why::Key(key.to_string()) });
                        }
                    }
                }
            }
        }
    }
    out
}

/// Links from the imports that follow a renamed file to the file's new and old side.
fn renamed(ch: &Changes) -> Vec<Edge> {
    let mut out = Vec::new();
    for r in &ch.renames {
        let block = |file: usize| ch.blocks.iter().position(|b| b.file == file);
        let (Some(from), Some(to)) = (block(r.from), block(r.to)) else { continue };
        out.push(Edge { from, to, why: Why::Moved });
        let (old, new) = (&ch.files[r.from].path, &ch.files[r.to].path);
        for (i, b) in ch.blocks.iter().enumerate() {
            if i == from || i == to || b.atoms.is_empty() {
                continue;
            }
            let side = |removal: bool, file: &str| {
                let lines: Vec<&str> =
                    b.atoms.iter().map(|&a| &ch.atoms[a]).filter(|a| a.removal == removal).map(|a| a.text.as_str()).collect();
                imports::any_from(&b.path, &lines.join("\n"), file)
            };
            if side(true, old) && side(false, new) {
                out.push(Edge { from: i, to, why: Why::Path(reading::file_name(new).to_string()) });
            }
        }
    }
    out
}

/// Whether `name` in block `user` can be the one block `def` defines: by language and visibility,
/// by scope (a local variable is not), and by where the file imports the name from.
pub(super) fn refers(ch: &Changes, user: &Block, def: &Block, name: &str, public: bool) -> bool {
    reading::reaches(&user.path, &def.path, public)
        && (user.file == def.file
            || (!user.local.contains(name)
                && imports::allow(&paths(ch), &ch.imports, user.file, def.file, name)))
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
                    || !refers(ch, b, def, name, def.touched.public.contains(name))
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
                |n: &str| refers(ch, b, other, n, other.touched.public.contains(n));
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
                    continue;
                }
            }
            // A new use of a definition that changed.
            let changed = other.touched.changed.iter().map(|(_, n)| last_part(n));
            if let Some(n) = changed
                .into_iter()
                .find(|n| b.plus.contains(*n) && !b.minus.contains(*n) && reach(n))
            {
                seen.insert((u, d));
                out.push(Edge {
                    from: u,
                    to: d,
                    why: Why::Follows(n.to_string()),
                });
                continue;
            }
            // A use removed along with the definition.
            let removed = other.touched.removed.iter().map(|(_, n)| n);
            if let Some(n) = removed.into_iter().find(|full| {
                let n = last_part(full);
                let public = || ch.parsed[other.file].old.iter().any(|s| s.name == **full && s.public);
                b.minus.contains(n) && !b.plus.contains(n) && refers(ch, b, other, n, public())
            }) {
                seen.insert((u, d));
                out.push(Edge {
                    from: d,
                    to: u,
                    why: Why::Drops(last_part(n).to_string()),
                });
            }
        }
    }
    out.extend(covered(ch, &out));
    out.extend(styled(ch));
    out.extend(keyed(ch));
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
    out.extend(renamed(ch));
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
// Whole changes

/// What a change does to one file: enough to tell whether another change builds on it.
#[derive(Debug, Clone)]
pub struct FileFoot {
    /// The file's path.
    pub path: String,
    /// The path before a rename; the same as `path` otherwise.
    pub old_path: String,
    /// Added, deleted, modified or renamed.
    pub status: Status,
    /// Plain names of the definitions it adds, and those of them other files can use.
    pub defines: BTreeSet<String>,
    /// Those of `defines` that other files can use.
    pub public: BTreeSet<String>,
    /// Qualified names of definitions it adds or changes.
    pub made: BTreeSet<String>,
    /// Qualified names of definitions it changes or removes.
    pub edits: BTreeSet<String>,
    /// Names its added lines refer to.
    pub uses: BTreeSet<String>,
    /// `(start, count)` of its changes on the old and on the new side.
    pub old_ranges: Vec<(u32, u32)>,
    /// `(start, count)` of its changes on the new side.
    pub new_ranges: Vec<(u32, u32)>,
}

/// What a change does, file by file: a planned commit, or a commit on a branch.
#[derive(Debug, Clone, Default)]
pub struct Footprint {
    /// One entry per changed file.
    pub files: Vec<FileFoot>,
}

impl Footprint {
    /// Whether any file of the change adds a definition named `name`.
    fn defines_anywhere(&self, name: &str) -> bool {
        self.files.iter().any(|f| f.defines.contains(name))
    }
}

/// What a change does to one file, from the symbols it touched.
fn foot(path: &str, old_path: Option<&str>, status: Status, t: &Touched) -> FileFoot {
    let mut made = BTreeSet::new();
    let mut edits = BTreeSet::new();
    for (_, n) in &t.added {
        made.insert(n.clone());
    }
    for (_, n) in &t.changed {
        made.insert(n.clone());
        edits.insert(n.clone());
    }
    for (_, n) in &t.removed {
        edits.insert(n.clone());
    }
    FileFoot {
        path: path.to_string(),
        old_path: old_path.unwrap_or(path).to_string(),
        status,
        defines: if path.to_ascii_lowercase().ends_with(".json") || is_lockfile(path) {
            BTreeSet::new()
        } else {
            t.defines().into_iter().collect()
        },
        public: t.public.clone(),
        made,
        edits,
        uses: BTreeSet::new(),
        old_ranges: Vec::new(),
        new_ranges: Vec::new(),
    }
}

/// The footprint of some blocks of the uncommitted changes.
pub fn of_blocks(ch: &Changes, members: &[usize]) -> Footprint {
    let mut files: Vec<FileFoot> = Vec::new();
    for &i in members {
        let b = &ch.blocks[i];
        let f = &ch.files[b.file];
        let status = if b.file_block { f.status } else { Status::Modified };
        let at = match files.iter().position(|x| x.path == f.path) {
            Some(at) => at,
            None => {
                files.push(foot(&f.path, f.old_path.as_deref(), status, &Touched::default()));
                files.len() - 1
            }
        };
        let mine = foot(&f.path, f.old_path.as_deref(), status, &b.touched);
        let x = &mut files[at];
        if b.file_block {
            x.status = f.status;
        }
        x.defines.extend(mine.defines);
        x.public.extend(mine.public);
        x.made.extend(mine.made);
        x.edits.extend(mine.edits);
        x.uses.extend(b.plus.iter().cloned());
        if b.whole {
            for h in &f.hunks {
                x.old_ranges.push((h.old_start, h.old_count));
                x.new_ranges.push((h.new_start, h.new_count));
            }
        }
        for &a in &b.atoms {
            let atom = &ch.atoms[a];
            match (atom.removal, atom.old_no, atom.new_no) {
                (true, Some(o), _) => x.old_ranges.push((o, 1)),
                (false, _, Some(n)) => {
                    x.old_ranges.push((atom.at as u32, 0));
                    x.new_ranges.push((n, 1));
                }
                _ => {}
            }
        }
    }
    finish(&mut files);
    Footprint { files }
}

/// A change's own definitions are not uses.
fn finish(files: &mut [FileFoot]) {
    let own: BTreeSet<String> = files.iter().flat_map(|f| f.defines.iter().cloned()).collect();
    for f in files {
        f.uses.retain(|u| !own.contains(u));
    }
}

/// The footprint of a file change read from a commit's diff.
fn of_file(f: &FileChange) -> FileFoot {
    let parsed = reading::parse(f);
    let mut t = Touched::default();
    for h in &f.hunks {
        t.merge(&reading::touched(&parsed, h));
    }
    let mut x = foot(&f.path, f.old_path.as_deref(), f.status, &t);
    let refs = symbols::references(&f.path, &f.new_text);
    for h in &f.hunks {
        x.old_ranges.push((h.old_start, h.old_count));
        x.new_ranges.push((h.new_start, h.new_count));
        for l in h.lines.iter().filter(|l| l.kind == '+') {
            match (&refs, l.new_no) {
                (Some(r), Some(n)) => {
                    x.uses
                        .extend(r.get(n as usize - 1).into_iter().flatten().cloned());
                }
                _ => reading::identifiers(&l.text, &mut x.uses),
            }
        }
    }
    x
}

/// A commit that already exists, with what it does.
#[derive(Debug, Clone)]
pub struct CommitFoot {
    /// The commit's hash.
    pub hash: String,
    /// The commit's subject line.
    pub subject: String,
    /// What it does.
    pub foot: Footprint,
}

/// What existing commits change, each against its first parent: subject and files, by hash.
fn read_commits(ctx: &RepoCtx, commits: &[String]) -> Result<HashMap<String, (String, Vec<FileChange>)>, String> {
    if commits.is_empty() {
        return Ok(HashMap::new());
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
    let out = ctx.run(&args)?;
    let mut found = HashMap::new();
    for rec in out.split('\u{1}').filter(|r| !r.trim().is_empty()) {
        let (head, patch) = rec.split_once('\n').unwrap_or((rec, ""));
        let (hash, subject) = head.split_once('\u{2}').unwrap_or((head, ""));
        let hash = hash.trim().to_string();
        let files = reading::read_patch(ctx, patch, &format!("{hash}^"))?;
        found.insert(hash, (subject.to_string(), files));
    }
    Ok(found)
}

/// The files each of these commits changes, in the given order.
pub fn changes_of(ctx: &RepoCtx, commits: &[String]) -> Result<Vec<Vec<FileChange>>, String> {
    let mut found = read_commits(ctx, commits)?;
    Ok(commits.iter().map(|h| found.remove(h).map(|(_, files)| files).unwrap_or_default()).collect())
}

/// Read the footprints of existing commits (each against its first parent), in the given order.
pub fn of_commits(ctx: &RepoCtx, commits: &[String]) -> Result<Vec<CommitFoot>, String> {
    let mut found = read_commits(ctx, commits)?;
    Ok(commits
        .iter()
        .filter_map(|h| {
            let (subject, files) = found.remove(h)?;
            let mut feet: Vec<FileFoot> = ctx.compute(|| files.par_iter().map(of_file).collect());
            finish(&mut feet);
            Some(CommitFoot { hash: h.clone(), subject, foot: Footprint { files: feet } })
        })
        .collect())
}

/// Whether two `(start, count)` ranges overlap or come within `slack` lines of each other.
fn ranges_meet(a: (u32, u32), b: (u32, u32), slack: u32) -> bool {
    let (a0, a1) = (a.0.saturating_sub(slack), a.0 + a.1.max(1) + slack);
    let (b0, b1) = (b.0, b.0 + b.1.max(1));
    a0 < b1 && b0 < a1
}

/// Why the later change `later` needs the earlier change `earlier`, if it does: it uses a name
/// the earlier one adds (where its file can reach it), changes or removes a definition the
/// earlier one adds or changes, edits a file the earlier one adds, or edits lines right next to
/// the earlier one's.
pub fn builds_on(later: &Footprint, earlier: &Footprint) -> Option<String> {
    for lf in &later.files {
        for u in &lf.uses {
            if later.defines_anywhere(u) {
                continue;
            }
            let hit = earlier.files.iter().any(|ef| {
                ef.defines.contains(u) && reading::reaches(&lf.path, &ef.path, ef.public.contains(u))
            });
            if hit {
                return Some(format!("uses {u}"));
            }
        }
    }
    for lf in &later.files {
        for ef in earlier.files.iter().filter(|ef| ef.path == lf.old_path) {
            let name = reading::file_name(&ef.path);
            if ef.status == Status::Added || lf.status == Status::Deleted {
                return Some(format!("changes {name}, which it adds"));
            }
            if let Some(n) = lf.edits.iter().find(|n| ef.made.contains(*n)) {
                return Some(format!("changes {}", last_part(n)));
            }
            let near = lf.old_ranges.iter().any(|&o| {
                ef.new_ranges.iter().any(|&n| ranges_meet(n, o, 3))
            });
            if near {
                return Some(format!("edits next to its lines in {name}"));
            }
        }
    }
    None
}

/// Whether two changes cannot go to different branches: either builds on the other. (Changes
/// in the wrong order still belong together.)
pub fn related(a: &Footprint, b: &Footprint) -> bool {
    builds_on(b, a).is_some() || builds_on(a, b).is_some()
}

/// Group commits (oldest first) into sets that build on each other, oldest first within each.
pub fn group_commits(feet: &[CommitFoot]) -> Vec<Vec<usize>> {
    let mut g = reading::Groups::new(feet.len());
    for j in 0..feet.len() {
        for i in 0..j {
            if related(&feet[i].foot, &feet[j].foot) {
                g.union(i, j);
            }
        }
    }
    g.sets()
}

/// Kinds that never pull in or follow other changes.
pub fn is_aside(k: Kind) -> bool {
    matches!(k, Kind::Format | Kind::Comment | Kind::Docs)
}
