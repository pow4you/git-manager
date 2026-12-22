//! The one place that writes commit messages. [`message`] is behind Suggest, the split sheet and
//! every commit without a summary, so the same changes always get the same text.
//!
//! The summary says what the commit is about: dependency updates, moves, renames, "Add X and use it
//! in Y", formatting and comments, and otherwise what happened to the files. The description has a
//! line for each definition, with what changed inside it (see `facts`).

use std::collections::{BTreeMap, BTreeSet};

use rayon::prelude::*;
use serde::Serialize;

use super::units::{Block, Changes, Kind, is_lockfile, is_manifest, last_part};
use crate::core::repo_ctx::RepoCtx;
use crate::services::changes::facts::{self, Fact};
use crate::services::changes::reading::{self, FileChange, Parsed, Status, Touched, and_list, dir_of, file_name};
use crate::services::changes::symbols;

/// The longest summary line a suggestion uses.
const SUMMARY_MAX: usize = 72;
/// The most lines in a description.
const DESCRIBE_MAX: usize = 25;

/// A suggested commit message.
#[derive(Serialize, Debug, Clone, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct Suggestion {
    /// The summary line.
    pub summary: String,
    /// The description; may be empty.
    pub description: String,
}

impl Suggestion {
    /// As git takes it: the summary, a blank line, the description.
    pub fn text(&self) -> String {
        if self.description.is_empty() {
            self.summary.clone()
        } else {
            format!("{}\n\n{}", self.summary, self.description)
        }
    }
}

/// The first line of a typed message is empty: nothing was typed, or only a description.
pub fn lacks_summary(typed: &str) -> bool {
    typed.lines().next().is_none_or(|l| l.trim().is_empty())
}

/// The message a commit gets: what was typed stays, and a missing summary comes from `written`.
/// Its description comes along only when none was typed either.
pub fn complete(typed: &str, written: Suggestion) -> Suggestion {
    let (summary, description) = typed.split_once('\n').unwrap_or((typed, ""));
    let (summary, description) = (summary.trim(), description.trim());
    match (summary.is_empty(), description.is_empty()) {
        (true, true) => written,
        (true, false) => Suggestion { summary: written.summary, description: description.into() },
        (false, _) => Suggestion { summary: summary.into(), description: description.into() },
    }
}

/// What a commit does to one file, the input of the templates.
#[derive(Debug, Clone)]
struct FileSummary {
    /// The path after the change.
    path: String,
    /// The path before a rename.
    old_path: Option<String>,
    /// Added, deleted, modified or renamed.
    status: Status,
    /// What it does to definitions.
    touched: Touched,
    /// What changed inside the definitions it changes in place, by name.
    facts: Vec<(String, Vec<Fact>)>,
    /// Said instead of the definitions.
    note: Option<Note>,
}

/// A change to a file whose definitions are not worth listing.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Note {
    /// Only whitespace.
    Formatting,
    /// Only comments.
    Comments,
    /// Only imports.
    Imports,
    /// A lock file, written by a package manager.
    LockFile,
}

impl Note {
    /// As it stands in the description.
    fn word(self) -> &'static str {
        match self {
            Note::Formatting => "formatting only",
            Note::Comments => "comments only",
            Note::Imports => "imports only",
            Note::LockFile => "lock file",
        }
    }
}

/// The message for a set of blocks.
pub fn message(ctx: &RepoCtx, ch: &Changes, members: &[usize]) -> Suggestion {
    let blocks: Vec<&Block> = members.iter().map(|&i| &ch.blocks[i]).collect();
    let files = ctx.compute(|| file_summaries(ch, &blocks));
    let about = if files.iter().any(|f| f.status == Status::Renamed) {
        // The deleted and the new half of a renamed file would look like code that moved.
        None
    } else {
        about(ch, &blocks)
    };
    write(&files, about)
}

/// What a commit is about, when its blocks have something in common.
fn about(ch: &Changes, blocks: &[&Block]) -> Option<String> {
    let kinds: BTreeSet<Kind> = blocks.iter().map(|b| b.kind).collect();
    let only = |k: Kind| kinds.len() == 1 && kinds.contains(&k);
    let paths: Vec<&str> = blocks.iter().map(|b| b.path.as_str()).collect();
    if only(Kind::Format) {
        return fits(format!("Format {}", files_phrase(&paths)));
    }
    if only(Kind::Comment) {
        return fits(format!("Update comments in {}", files_phrase(&paths)));
    }
    if only(Kind::Dependency)
        && let Some(s) = dependency_summary(ch, blocks)
    {
        return Some(s);
    }
    move_summary(blocks)
        .or_else(|| rename_summary(blocks))
        .or_else(|| definer_summary(blocks))
}

/// The message for some files, with `about` as the summary when there is one.
fn write(files: &[FileSummary], about: Option<String>) -> Suggestion {
    let summary = about.unwrap_or_else(|| match files {
        [] => String::new(),
        [f] => single_summary(f),
        _ => multi_summary(files),
    });
    // One file whose summary says it all needs no description.
    let told = match files {
        [] => true,
        [f] => match (f.status, f.note) {
            (Status::Renamed, _) | (_, Some(Note::Imports)) => false,
            (_, Some(_)) => true,
            (status, None) => {
                let t = &f.touched;
                let named = t
                    .added
                    .iter()
                    .chain(&t.changed)
                    .chain(&t.removed)
                    .all(|(_, n)| summary.contains(n.as_str()));
                let whole = matches!(status, Status::Added | Status::Deleted) && t.added.is_empty();
                f.facts.is_empty() && (named || whole)
            }
        },
        _ => false,
    };
    Suggestion {
        summary,
        description: if told { String::new() } else { description(files) },
    }
}

/// What the blocks do to each file, in the order of the files. The two halves of a renamed file
/// are one.
fn file_summaries(ch: &Changes, blocks: &[&Block]) -> Vec<FileSummary> {
    let mut by_file: BTreeMap<usize, Vec<&Block>> = BTreeMap::new();
    for b in blocks {
        by_file.entry(b.file).or_default().push(b);
    }
    let renames: Vec<_> = ch
        .renames
        .iter()
        .filter(|r| by_file.contains_key(&r.from) && by_file.contains_key(&r.to))
        .collect();
    for r in &renames {
        by_file.remove(&r.from);
    }
    let list: Vec<(usize, Vec<&Block>)> = by_file.into_iter().collect();
    list.par_iter()
        .map(|(f, blocks)| match renames.iter().find(|r| r.to == *f) {
            Some(r) => {
                let parsed = reading::parse(&r.change);
                let mut t = Touched::default();
                for h in &r.change.hunks {
                    t.merge(&reading::touched(&parsed, h));
                }
                file_summary(&r.change, &parsed, Status::Renamed, t, None)
            }
            None => {
                let file = &ch.files[*f];
                let mut t = Touched::default();
                blocks.iter().for_each(|b| t.merge(&b.touched));
                let whole = blocks.iter().any(|b| b.file_block);
                let status = if whole { file.status } else { Status::Modified };
                let all = |what: &dyn Fn(&Block) -> bool| blocks.iter().all(|b| what(b));
                let note = if status != Status::Modified {
                    None
                } else if is_lockfile(&file.path) {
                    Some(Note::LockFile)
                } else if all(&|b| b.kind == Kind::Format) {
                    Some(Note::Formatting)
                } else if all(&|b| b.kind == Kind::Comment) {
                    Some(Note::Comments)
                } else if all(&|b| b.import_for.is_some()) {
                    Some(Note::Imports)
                } else {
                    None
                };
                file_summary(file, &ch.parsed[*f], status, t, note)
            }
        })
        .collect()
}

/// The summary of one file, with the facts about the definitions it changes in place.
fn file_summary(f: &FileChange, p: &Parsed, status: Status, touched: Touched, note: Option<Note>) -> FileSummary {
    let names: Vec<String> = match note {
        Some(_) => Vec::new(),
        None => touched.changed.iter().map(|(_, n)| n.clone()).collect(),
    };
    let facts = facts::changed(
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
        status,
        touched,
        facts,
        note,
    }
}

// ---------------------------------------------------------------------------------------------
// What the commit is about

/// `s` when it fits in a summary line.
fn fits(s: String) -> Option<String> {
    (s.len() <= SUMMARY_MAX).then_some(s)
}

/// The files of some paths by name (`a.ts, b.ts and c.ts`), or a count past three.
fn files_phrase(paths: &[&str]) -> String {
    let names: Vec<String> = dedup(paths.iter().map(|p| file_name(p).to_string()));
    if names.len() > 3 {
        format!("{} files", names.len())
    } else {
        and_list(&names)
    }
}

/// Items in first-seen order without repeats.
fn dedup(items: impl Iterator<Item = String>) -> Vec<String> {
    let mut out: Vec<String> = Vec::new();
    for i in items {
        if !out.contains(&i) {
            out.push(i);
        }
    }
    out
}

/// A version without range operators or a `v` prefix (`^3.5` → `3.5`).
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

/// `Bump vue to 3.5` style summaries when the blocks are dependency changes in manifests.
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
    // Keys of a settings file are often called the same without being the same.
    if moved.is_empty() || blocks.iter().any(|b| b.kind == Kind::Config) {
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
    let to = if blocks.iter().all(|b| b.file == blocks[0].file) { "in" } else { "to" };
    fits(format!("Move {what} {to} {}", and_list(&targets))).or_else(|| fits(format!("Move {what}")))
}

/// `Rename a to b` when most code blocks make the same rename.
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
    user.plus.contains(n) && reading::reaches(&user.path, &def.path, def.touched.public.contains(n))
}

/// "Add highlightMatch and use it in search and results": one block adds names that the
/// others use. Not when files that do neither are part of it.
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
    let using: Vec<&Block> = blocks
        .iter()
        .enumerate()
        .filter(|(j, u)| *j != *d && names.iter().any(|n| uses_from(u, blocks[*d], n)))
        .map(|(_, u)| *u)
        .collect();
    let told = |b: &Block| b.file == blocks[*d].file || using.iter().any(|u| u.file == b.file);
    if !blocks.iter().all(|b| told(b)) || using.iter().all(|u| u.file == blocks[*d].file) {
        return None;
    }
    let users: Vec<String> = dedup(using.iter().map(|u| topic(&u.path)));
    let mut names = names.clone();
    names.truncate(2);
    let what = and_list(&names);
    let it = if names.len() == 1 { "it" } else { "them" };
    fits(format!("Add {what} and use {it} in {}", and_list(&users)))
        .or_else(|| fits(format!("Add {what} and use {it} in {} files", users.len())))
}

// ---------------------------------------------------------------------------------------------
// What happened to the files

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
    if all(Status::Renamed) {
        let dir = dir_of(&files[0].path);
        let moved = |f: &FileSummary| {
            dir_of(&f.path) == dir && f.old_path.as_deref().is_some_and(|o| file_name(o) == file_name(&f.path))
        };
        if !files.iter().all(moved) {
            return format!("Rename {n} files");
        }
        let dir = if dir.is_empty() { "the top folder" } else { dir };
        return fits(format!("Move {} to {dir}", and_list(&names)))
            .filter(|_| n <= 3)
            .unwrap_or_else(|| format!("Move {n} files to {dir}"));
    }
    // One file was renamed, the rest only changed (their imports, mostly).
    let (renamed, others): (Vec<&FileSummary>, Vec<&FileSummary>) =
        files.iter().partition(|f| f.status == Status::Renamed);
    if let [one] = renamed.as_slice()
        && others.iter().all(|f| f.status == Status::Modified)
    {
        let topics = dedup(others.iter().map(|f| topic(&f.path)));
        let rest = if topics.len() <= 2 {
            and_list(&topics)
        } else {
            format!("{} more files", others.len())
        };
        if let Some(s) = fits(format!("{}, update {rest}", single_summary(one))) {
            return s;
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

/// What changed inside a definition, up to three facts and how many more there are. A fact that
/// reads the same before and after (shortened to `run(…)`) says nothing and is left out, and so is
/// one said before.
fn fact_words(f: &FileSummary, name: &str) -> Option<String> {
    const SHOW: usize = 3;
    let (_, list) = f.facts.iter().find(|(n, _)| n == name)?;
    let telling = |x: &&Fact| !matches!(x, Fact::ChangesCall { old, new } if old == new);
    let mut words = dedup(list.iter().filter(telling).map(facts::word));
    if words.is_empty() {
        return None;
    }
    if words.len() > SHOW {
        let more = words.len() - SHOW;
        words.truncate(SHOW);
        words.push(format!("{more} more"));
    }
    Some(words.join(", "))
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
    if let Some(note) = f.note {
        return vec![line(note.word())];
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
        } else if let Some(words) = fact_words(f, name) {
            out.push(line(&format!("{name} {words}")));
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
            facts: Vec::new(),
            note: None,
        }
    }

    /// The message for some files that have nothing in common.
    fn say(files: &[FileSummary]) -> Suggestion {
        write(files, None)
    }

    #[test]
    fn renamed_files() {
        let moved = |from: &str, to: &str| FileSummary {
            old_path: Some(from.into()),
            ..fs(to, Status::Renamed, &[], &[], &[])
        };
        let m = say(&[moved("src/old.ts", "src/new.ts")]);
        assert_eq!(m.summary, "Rename old.ts to new.ts");
        assert_eq!(m.description, "- src/new.ts: renamed from src/old.ts");
        let user = fs("src/box.ts", Status::Modified, &[], &["box"], &[]);
        let m = say(&[user, moved("src/old.ts", "src/new.ts")]);
        assert_eq!(m.summary, "Rename old.ts to new.ts, update box");
        let m = say(&[moved("a.ts", "lib/a.ts"), moved("b.ts", "lib/b.ts")]);
        assert_eq!(m.summary, "Move a.ts and b.ts to lib");
        let m = say(&[moved("a.ts", "lib/a.ts"), moved("b.ts", "lib/c.ts")]);
        assert_eq!(m.summary, "Rename 2 files");
    }

    #[test]
    fn facts_that_say_nothing_are_left_out() {
        let call = |old: &str, new: &str| Fact::ChangesCall { old: old.into(), new: new.into() };
        let calls = || Fact::Calls { call: "f.ctx()".into(), when: None };
        let with = |facts: Vec<Fact>| FileSummary {
            facts: vec![("go".into(), facts)],
            ..fs("a.rs", Status::Modified, &[], &["go", "stop"], &["old"])
        };
        let first = |facts: Vec<Fact>| say(&[with(facts)]).description.lines().next().unwrap().to_string();
        assert_eq!(first(vec![call("run(…)", "run(…)"), calls(), calls()]), "- a.rs: go calls f.ctx()");
        assert_eq!(first(vec![call("run(…)", "run(…)")]), "- a.rs: go (changed)");
    }

    #[test]
    fn what_is_not_worth_listing_gets_a_word() {
        let with = |path: &str, note: Note| FileSummary {
            note: Some(note),
            ..fs(path, Status::Modified, &[], &["f"], &[])
        };
        assert_eq!(say(&[with("a.ts", Note::Formatting)]).description, "");
        let m = say(&[with("a.ts", Note::Formatting), with("b.ts", Note::Imports)]);
        assert_eq!(m.description, "- a.ts: formatting only\n- b.ts: imports only");
    }

    #[test]
    fn single_file_summaries() {
        let m = say(&[fs(
            "src/search.ts",
            Status::Modified,
            &["highlightMatch"],
            &[],
            &[],
        )]);
        assert_eq!(m.summary, "Add highlightMatch to search.ts");
        assert_eq!(m.description, "");
        let m = say(&[fs(
            "src/search.ts",
            Status::Modified,
            &[],
            &["search", "rank"],
            &[],
        )]);
        assert_eq!(m.summary, "Update search and rank in search.ts");
        let m = say(&[fs(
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
        let m = say(&[fs(
            "src/search.ts",
            Status::Modified,
            &["open"],
            &[],
            &["close"],
        )]);
        assert_eq!(m.summary, "Update search.ts");
        assert_eq!(m.description, "- src/search.ts: open (new)\n- src/search.ts: close (removed)");
        assert_eq!(
            say(&[fs("a/New.vue", Status::Added, &[], &[], &[])]).summary,
            "Add New.vue"
        );
        assert_eq!(
            say(&[fs("README.md", Status::Modified, &[], &[], &[])]).summary,
            "Update README.md"
        );
    }

    #[test]
    fn a_long_description_ends_with_how_many_lines_are_left() {
        let names: Vec<String> = (0..30).map(|i| format!("part{i}")).collect();
        let names: Vec<&str> = names.iter().map(String::as_str).collect();
        let m = say(&[fs("src/a.ts", Status::Modified, &names, &[], &[])]);
        let lines: Vec<&str> = m.description.lines().collect();
        assert_eq!(lines.len(), DESCRIBE_MAX);
        assert_eq!(lines[23], "- src/a.ts: part23 (new)");
        assert_eq!(lines[24], "- and 6 more");
    }

    #[test]
    fn multi_file_summaries() {
        let m = say(&[
            fs("src/search.ts", Status::Modified, &[], &["search"], &[]),
            fs("src/search.test.ts", Status::Modified, &[], &[], &[]),
            fs("src/Footer.vue", Status::Modified, &[], &["template"], &[]),
        ]);
        assert_eq!(m.summary, "Update search and Footer (3 files)");
        assert_eq!(m.description.lines().count(), 3);
        let m = say(&[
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
        let m = say(&[
            fs("a.ts", Status::Modified, &[], &[], &[]),
            fs("b.ts", Status::Modified, &[], &[], &[]),
        ]);
        assert_eq!(m.summary, "Update a.ts and b.ts");
        let m = say(&[
            fs("src/x/a.ts", Status::Added, &[], &[], &[]),
            fs("src/x/b.ts", Status::Added, &[], &[], &[]),
            fs("src/x/c.ts", Status::Added, &[], &[], &[]),
            fs("src/x/d.ts", Status::Added, &[], &[], &[]),
        ]);
        assert_eq!(m.summary, "Add 4 files in src/x");
        let m = say(&[
            fs("src/a/one.ts", Status::Modified, &[], &[], &[]),
            fs("src/b/two.ts", Status::Modified, &[], &[], &[]),
            fs("src/c/three.ts", Status::Modified, &[], &[], &[]),
        ]);
        assert_eq!(m.summary, "Update src (3 files)");
        assert_eq!(topic("src/search/index.ts"), "search");
    }
}
