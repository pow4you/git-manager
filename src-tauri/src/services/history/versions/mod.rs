//! Change IDs (M50): one name for a commit that stays when it is amended, reworded, rebased, moved
//! or split, and every version it has had.
//!
//! The IDs are the app's own, in `app.db` ([`table`]); nothing is written into commits. A commit
//! that was never rewritten needs no row: its ID is worked out from its hash. [`follow`] adds the
//! rows, called by the timeline for every ref that moved, by whichever program. The graph never
//! asks for an ID, so a large repository costs nothing.
//!
//! The commits of older versions are kept by the timeline's refs, as long as it keeps its points.

pub mod follow;
pub mod table;

use std::collections::{BTreeMap, HashMap, HashSet};
use std::sync::{Mutex, MutexGuard, PoisonError};

use serde::Serialize;

use crate::core::lanes::shared_git_dir;
use crate::core::repo_ctx::RepoCtx;
use crate::core::store::{Db, repo_key};
use crate::services::rewrite::patches;
use crate::services::undo::timeline::recorder;
use table::{Row, Table, first_id};

/// At most this many changes with more than one end are looked at for [`diverged`].
const MOST_FORKED: usize = 200;
/// The lines of a patch that are shown; the rest is only counted.
const MOST_LINES: usize = 2000;

/// What is shared by the app's contexts.
#[derive(Default)]
struct Known {
    /// `app.db`; a context on its own has one in memory.
    db: Mutex<Option<Db>>,
    told: Mutex<Told>,
}

/// What operations said about the commits they are about to make (see [`follow::copying`]).
#[derive(Default)]
struct Told {
    /// By repository: the commits being copied, and whether a copy keeps the ID.
    copies: HashMap<String, (Vec<String>, bool)>,
    /// The old commit by the new one.
    pairs: HashMap<String, String>,
}

impl Known {
    fn told(&self) -> MutexGuard<'_, Told> {
        self.told.lock().unwrap_or_else(PoisonError::into_inner)
    }
}

/// Keep the IDs in `db` from now on, in every context that shares state with `ctx`.
pub fn install(ctx: &RepoCtx, db: Db) {
    *ctx.shared::<Known>().db.lock().unwrap_or_else(PoisonError::into_inner) = Some(db);
}

/// How the table names a repository: by its shared git dir, the same from all its worktrees.
fn key(ctx: &RepoCtx) -> String {
    repo_key(&shared_git_dir(ctx.path()).unwrap_or_else(|| ctx.path().to_path_buf()))
}

fn table(ctx: &RepoCtx) -> Table {
    let known = ctx.shared::<Known>();
    let mut db = known.db.lock().unwrap_or_else(PoisonError::into_inner);
    Table { db: db.get_or_insert_with(Db::app_in_memory).clone(), repo: key(ctx) }
}

/// The change a commit is a version of, for the commit panel.
#[derive(Serialize, Debug, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct ChangeId {
    /// The ID.
    pub id: String,
    /// Which version this commit is, from 1.
    pub number: i64,
    /// How many there are.
    pub versions: usize,
    /// Two versions that did not come from each other are on branches.
    pub diverged: bool,
    /// It was split, copied or squashed, or came from that.
    pub linked: bool,
}

/// The change `hash` is a version of. What moved a moment ago is followed first.
pub fn change_of(ctx: &RepoCtx, hash: &str) -> Result<ChangeId, String> {
    recorder::catch_up(ctx);
    let table = table(ctx);
    let Some(id) = table.change_of(hash)? else {
        return Ok(ChangeId { id: first_id(hash), number: 1, versions: 1, diverged: false, linked: false });
    };
    let rows = table.versions(&id)?;
    let live = if rows.len() > 1 { live(ctx, rows.iter().map(|r| &r.hash))? } else { HashSet::new() };
    Ok(ChangeId {
        number: rows.iter().find(|r| r.hash == hash).map_or(1, |r| r.number),
        versions: rows.len(),
        diverged: ends(&rows, &live).len() > 1,
        linked: !table.links(&id)?.is_empty(),
        id,
    })
}

/// The commits among `hashes` that a branch has. One git call, which walks only what no branch has.
fn live<'a>(ctx: &RepoCtx, hashes: impl Iterator<Item = &'a String>) -> Result<HashSet<String>, String> {
    let there = existing(ctx, hashes)?;
    if there.is_empty() {
        return Ok(there);
    }
    let input: String = there.iter().map(|h| format!("{h}\n")).collect();
    let out = ctx.run_with_input(&["rev-list", "--stdin", "--not", "--branches", "--remotes"], input.as_bytes())?;
    let gone: HashSet<&str> = out.lines().collect();
    Ok(there.iter().filter(|h| !gone.contains(h.as_str())).cloned().collect())
}

/// The commits among `hashes` that git still has.
fn existing<'a>(ctx: &RepoCtx, hashes: impl Iterator<Item = &'a String>) -> Result<HashSet<String>, String> {
    let input: String = hashes.map(|h| format!("{h}\n")).collect();
    let out = ctx.run_with_input(&["cat-file", "--batch-check=%(objectname) %(objecttype)"], input.as_bytes())?;
    Ok(out.lines().filter_map(|l| l.strip_suffix(" commit")).map(str::to_string).collect())
}

/// The versions on a branch that no other one on a branch came from: more than one means that the
/// change went two ways.
fn ends(rows: &[Row], live: &HashSet<String>) -> Vec<String> {
    let from: HashMap<&str, &str> =
        rows.iter().filter_map(|r| Some((r.hash.as_str(), r.from.as_deref()?))).collect();
    let mut older = HashSet::new();
    for r in rows.iter().filter(|r| live.contains(&r.hash)) {
        let mut at = r.hash.as_str();
        while let Some(before) = from.get(at) {
            if !older.insert(*before) {
                break;
            }
            at = before;
        }
    }
    rows.iter()
        .filter(|r| live.contains(&r.hash) && !older.contains(r.hash.as_str()))
        .map(|r| r.hash.clone())
        .collect()
}

/// The commits that are one of several versions of a change that went different ways, for the
/// graph. A repository where nothing did costs one query.
pub fn diverged(ctx: &RepoCtx) -> Result<Vec<String>, String> {
    let forked = table(ctx).forked(MOST_FORKED)?;
    if forked.is_empty() {
        return Ok(Vec::new());
    }
    let live = live(ctx, forked.iter().map(|(_, r)| &r.hash))?;
    let mut changes: BTreeMap<String, Vec<Row>> = BTreeMap::new();
    for (change, row) in forked {
        changes.entry(change).or_default().push(row);
    }
    Ok(changes.values().map(|rows| ends(rows, &live)).filter(|e| e.len() > 1).flatten().collect())
}

/// One version of a change, for its history.
#[derive(Serialize, Debug, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct Version {
    pub hash: String,
    /// Counted from 1.
    pub number: i64,
    /// The version it was rewritten from.
    pub from: Option<String>,
    /// What made it, as the undo log or the reflog calls it; empty for the first.
    pub how: String,
    /// When the app saw it, unix seconds.
    pub at: i64,
    /// The subject line; empty when git has no such commit any more.
    pub subject: String,
    /// The branches that have it, by their full ref names.
    pub on: Vec<String>,
    /// Git no longer has the commit.
    pub gone: bool,
    /// It changes something else than the version it came from.
    pub patch_changed: bool,
    /// It has another message than that version.
    pub message_changed: bool,
    /// One of several versions that went different ways.
    pub diverged: bool,
}

/// Another change this one came from or went into.
#[derive(Serialize, Debug, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct Linked {
    /// `split`, `copied` or `squashed`.
    pub kind: String,
    /// This change came from the other one.
    pub came_from: bool,
    /// The other one's ID.
    pub id: String,
    /// Its newest version, one on a branch when there is one.
    pub hash: String,
    pub subject: String,
}

/// Every version of a change.
#[derive(Serialize, Debug, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct History {
    pub id: String,
    /// Newest first.
    pub versions: Vec<Version>,
    pub links: Vec<Linked>,
}

/// The history of the change that `hash` is a version of.
pub fn history(ctx: &RepoCtx, hash: &str) -> Result<History, String> {
    recorder::catch_up(ctx);
    let table = table(ctx);
    let id = table.change_of(hash)?.unwrap_or_else(|| first_id(hash));
    let mut rows = table.versions(&id)?;
    if rows.is_empty() {
        rows.push(Row { hash: hash.to_string(), number: 1, from: None, how: String::new(), at: 0 });
    }
    let mut links = Vec::new();
    for (kind, came_from, other) in table.links(&id)? {
        links.push((kind, came_from, table.versions(&other)?, other));
    }

    let all: Vec<&String> = rows.iter().chain(links.iter().flat_map(|(_, _, v, _)| v)).map(|r| &r.hash).collect();
    let there = existing(ctx, all.iter().copied())?;
    let live = live(ctx, all.iter().copied())?;
    let messages = messages(ctx, &there)?;
    let subject = |h: &str| messages.get(h).map(|m| m.1.lines().next().unwrap_or_default().to_string());
    let ours: Vec<&str> = rows.iter().map(|r| r.hash.as_str()).filter(|h| there.contains(*h)).collect();
    let patches = follow::patches_of(ctx, &ours);
    let ends = ends(&rows, &live);

    let mut versions = Vec::new();
    for r in rows.iter().rev() {
        let gone = !there.contains(&r.hash);
        let before = r.from.as_ref().filter(|f| !gone && there.contains(*f));
        let patch = |h: &str| patches.get(h).map(|p| &p.id);
        versions.push(Version {
            on: if live.contains(&r.hash) { branches_with(ctx, &r.hash)? } else { Vec::new() },
            subject: subject(&r.hash).unwrap_or_default(),
            patch_changed: before.is_some_and(|b| patch(b) != patch(&r.hash)),
            message_changed: before.is_some_and(|b| messages.get(b).map(|m| &m.1) != messages.get(&r.hash).map(|m| &m.1)),
            diverged: ends.len() > 1 && ends.contains(&r.hash),
            gone,
            hash: r.hash.clone(),
            number: r.number,
            from: r.from.clone(),
            how: r.how.clone(),
            at: if r.from.is_none() { messages.get(&r.hash).map_or(r.at, |m| m.0) } else { r.at },
        });
    }
    let links = links
        .into_iter()
        .filter_map(|(kind, came_from, versions, id)| {
            let newest = versions.iter().rev().find(|r| live.contains(&r.hash)).or(versions.last())?;
            let subject = subject(&newest.hash).unwrap_or_default();
            Some(Linked { kind, came_from, id, hash: newest.hash.clone(), subject })
        })
        .collect();
    Ok(History { id, versions, links })
}

/// The commit date and the message of each of `hashes`.
fn messages(ctx: &RepoCtx, hashes: &HashSet<String>) -> Result<HashMap<String, (i64, String)>, String> {
    if hashes.is_empty() {
        return Ok(HashMap::new());
    }
    let input: String = hashes.iter().map(|h| format!("{h}\n")).collect();
    let args = ["log", "--no-walk=unsorted", "--stdin", "--format=%H%x1f%ct%x1f%B%x1e"];
    let out = ctx.run_with_input(&args, input.as_bytes())?;
    Ok(crate::core::git::records(&out, '\x1e')
        .filter_map(|r| {
            let mut f = r.trim_start().splitn(3, '\x1f');
            Some((f.next()?.to_string(), (f.next()?.parse().ok()?, f.next()?.trim_end().to_string())))
        })
        .collect())
}

/// The local and remote branches that have a commit, by their full ref names, local ones first.
pub fn branches_with(ctx: &RepoCtx, hash: &str) -> Result<Vec<String>, String> {
    let contains = format!("--contains={hash}");
    let out = ctx.run(&["for-each-ref", "--format=%(refname)", &contains, "refs/heads", "refs/remotes"])?;
    Ok(out.lines().filter(|r| !r.ends_with("/HEAD")).map(str::to_string).collect())
}

/// Text of git's, cut where it gets long.
#[derive(Serialize, Debug, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct Shown {
    pub text: String,
    /// Lines left out at the end.
    pub more_lines: usize,
}

impl Shown {
    fn new(text: &str) -> Self {
        let lines = text.lines().count();
        let text: Vec<&str> = text.lines().take(MOST_LINES).collect();
        Shown { more_lines: lines - text.len(), text: text.join("\n") }
    }
}

/// What is different between two versions: `git range-diff`'s difference between the two patches,
/// messages too; empty when only their place in history is.
pub fn difference(ctx: &RepoCtx, old: &str, new: &str) -> Result<Shown, String> {
    Ok(Shown::new(&patches::between(ctx, old, new)?))
}

/// What one version changes.
pub fn patch(ctx: &RepoCtx, hash: &str) -> Result<Shown, String> {
    let commit = ctx.commit_of(hash).ok_or("Git no longer has this version.")?;
    let args = ["show", "--no-color", "--no-ext-diff", "--first-parent", "--format=", "-p", &commit, "--"];
    Ok(Shown::new(&ctx.run(&args)?))
}

/// The number of the version `hash`, for a label.
pub fn number_of(ctx: &RepoCtx, hash: &str) -> Result<Option<i64>, String> {
    let table = table(ctx);
    let Some(id) = table.change_of(hash)? else { return Ok(None) };
    Ok(table.versions(&id)?.iter().find(|r| r.hash == hash).map(|r| r.number))
}

/// Whether both commits are versions of the same change.
pub fn same_change(ctx: &RepoCtx, a: &str, b: &str) -> Result<bool, String> {
    let table = table(ctx);
    let of = |h: &str| table.change_of(h).map(|c| c.unwrap_or_else(|| first_id(h)));
    Ok(of(a)? == of(b)?)
}

#[cfg(test)]
mod tests;
