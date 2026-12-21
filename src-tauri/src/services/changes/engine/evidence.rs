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
use crate::services::changes::suggest::{self, FileChange, Status, Touched};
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
    /// `from` holds imports that `to` uses.
    ImportsFor,
    /// Both blocks make the same rename (old name, new name).
    Rename(String, String),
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
            Why::Uses(_) | Why::Calls(_) | Why::Tests(_) | Why::ImportsFor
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
    let parsed = suggest::parse(f);
    let mut t = Touched::default();
    for h in &f.hunks {
        t.merge(&suggest::touched(&parsed, h));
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
                _ => suggest::identifiers(&l.text, &mut x.uses),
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

/// Read the footprints of existing commits (each against its first parent), in the given order.
pub fn of_commits(ctx: &RepoCtx, commits: &[String]) -> Result<Vec<CommitFoot>, String> {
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
    let out = ctx.run(&args)?;
    let mut found: HashMap<String, CommitFoot> = HashMap::new();
    for rec in out.split('\u{1}').filter(|r| !r.trim().is_empty()) {
        let (head, patch) = rec.split_once('\n').unwrap_or((rec, ""));
        let (hash, subject) = head.split_once('\u{2}').unwrap_or((head, ""));
        let hash = hash.trim().to_string();
        let files = suggest::read_patch(ctx, patch, &format!("{hash}^"))?;
        let mut feet: Vec<FileFoot> = ctx.compute(|| files.par_iter().map(of_file).collect());
        finish(&mut feet);
        found.insert(
            hash.clone(),
            CommitFoot {
                hash,
                subject: subject.to_string(),
                foot: Footprint { files: feet },
            },
        );
    }
    Ok(commits.iter().filter_map(|h| found.remove(h)).collect())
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
                ef.defines.contains(u) && suggest::reaches(&lf.path, &ef.path, ef.public.contains(u))
            });
            if hit {
                return Some(format!("uses {u}"));
            }
        }
    }
    for lf in &later.files {
        for ef in earlier.files.iter().filter(|ef| ef.path == lf.old_path) {
            let name = suggest::file_name(&ef.path);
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
    let mut g = suggest::Groups::new(feet.len());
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
