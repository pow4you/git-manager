//! The timeline (M48): a log of what this repository looked like after every operation, so that
//! any of it can come back. A [`Point`] is one moment: where HEAD was, a [`Snapshot`] of the
//! uncommitted work, and which refs moved since the point before it.
//!
//! Points are made
//! - around everything the app does ([`before`] and [`after`]; the undo log calls them too, so
//!   every step Undo and Redo take is on it),
//! - when refs moved some other way, by an IDE, a terminal or a fetch, and
//! - when uncommitted work has been left alone for a while (both in [`recorder`]).
//!
//! The log is `<git dir>/git-manager/timeline.json`: the refs as they are at the newest point, and
//! for each point only what moved, so a repository with thousands of branches stays small. Each
//! work tree has its own, since HEAD and the files are its own. What only a point needs is kept
//! from git's gc by one ref per point under [`PREFIX`], on a commit whose parents are those
//! commits. The refs are shared by the work trees and named after theirs: git does not keep what
//! another work tree's `refs/worktree/` points at.
//!
//! What it costs: points older than the days the Archive keeps things go ([`prune`]), there are at
//! most [`MOST`], and of snapshots older than a day with nothing else between them only the last of
//! each hour stays.

pub mod recorder;
pub mod restore;
pub mod snapshot;

use std::collections::{BTreeMap, BTreeSet, HashMap};
use std::sync::{Mutex, PoisonError};

use serde::{Deserialize, Serialize};

use super::{RefChange, Running};
use crate::core::lanes::git_dirs;
use crate::core::repo_ctx::RepoCtx;
use crate::core::repo_state::{kind_in_progress, now, read_json, write_json};
use crate::services::history::versions;
use snapshot::Snapshot;

/// Where the refs that keep the points' commits live.
pub const PREFIX: &str = "refs/git-manager/timeline/";
/// How many points the log keeps.
const MOST: usize = 1000;
/// After how long snapshots are thinned out, in seconds.
const THIN_AFTER: i64 = 86_400;
/// The subject of the commits that keep a point's commits.
const KEEPER: &str = "git-manager: timeline";

/// Where HEAD is.
#[derive(Serialize, Deserialize, Debug, Clone, PartialEq)]
pub struct Head {
    /// The checked-out branch, without `refs/heads/`; `None` when HEAD is detached.
    pub branch: Option<String>,
    /// The checked-out commit.
    pub hash: String,
}

/// What made a point.
#[derive(Serialize, Deserialize, Debug, Clone, Copy, PartialEq)]
#[serde(rename_all = "camelCase")]
pub enum Kind {
    /// The first one.
    Start,
    /// Something the app did.
    App,
    /// Something else moved a branch or HEAD.
    Outside,
    /// Only remote branches or tags moved: a fetch or a push, by whichever program.
    Remote,
    /// Only the uncommitted work is different.
    Work,
}

/// One moment of the repository.
#[derive(Serialize, Deserialize, Debug, Clone)]
#[serde(rename_all = "camelCase")]
pub struct Point {
    /// Unique in the log, and the last part of its ref's name.
    pub id: String,
    /// Unix seconds.
    pub time: i64,
    /// What was done, as the undo log or the reflog calls it; empty when `kind` says it all.
    pub label: String,
    pub kind: Kind,
    pub head: Head,
    /// The uncommitted work; `None` when there was none.
    pub work: Option<Snapshot>,
    /// The branches and tags that moved since the point before.
    pub changes: Vec<RefChange>,
    /// The entry of the undo log that takes this back.
    #[serde(default)]
    pub undo: Option<String>,
}

/// The log as it is saved.
#[derive(Serialize, Deserialize, Default)]
struct Log {
    /// Snapshots have the untracked files too.
    #[serde(default)]
    untracked: bool,
    /// Every branch (local and remote) and tag at the newest point.
    refs: BTreeMap<String, String>,
    /// Oldest first.
    points: Vec<Point>,
}

/// What the repository looks like now.
struct Now {
    refs: BTreeMap<String, String>,
    head: Head,
    /// The tree of the checked-out commit.
    tree: String,
    work: Option<Snapshot>,
}

/// Why a point is made.
#[derive(Clone, Copy)]
enum Why<'a> {
    /// The app did this; with its entry in the undo log.
    Did(&'a str, Option<&'a str>),
    /// The repository was looked at. `app`: because of something the app did.
    Seen { app: bool },
}

impl Log {
    fn load(ctx: &RepoCtx) -> Log {
        let read = |dir: std::path::PathBuf| read_json(&dir.join("timeline.json"));
        ctx.state_dir().ok().and_then(read).unwrap_or_default()
    }

    fn save(&self, ctx: &RepoCtx) -> Result<(), String> {
        write_json(&ctx.state_dir()?.join("timeline.json"), self)
    }

    /// The point `id` and the refs as they were at it.
    fn at(&self, id: &str) -> Result<(&Point, BTreeMap<String, String>), String> {
        let i = self
            .points
            .iter()
            .position(|p| p.id == id)
            .ok_or("That moment is no longer on the timeline.")?;
        let mut refs = self.refs.clone();
        for c in self.points[i + 1..].iter().rev().flat_map(|p| &p.changes) {
            match &c.before {
                Some(before) => refs.insert(c.name.clone(), before.clone()),
                None => refs.remove(&c.name),
            };
        }
        Ok((&self.points[i], refs))
    }

    /// Takes the points out that need not stay: all but the newest `MOST`, and the snapshots of an
    /// hour long ago that a later one of that hour follows. Gives their ids.
    fn thin(&mut self, now: i64) -> Vec<String> {
        let only_work = |p: &Point| p.kind == Kind::Work && p.changes.is_empty();
        let mut gone: Vec<bool> = self
            .points
            .iter()
            .zip(self.points.iter().skip(1).map(Some).chain([None]))
            .map(|(p, next)| {
                now - p.time > THIN_AFTER
                    && only_work(p)
                    && next.is_some_and(|n| only_work(n) && n.time / 3600 == p.time / 3600)
            })
            .collect();
        let staying = gone.iter().filter(|g| !**g).count();
        let extra = staying.saturating_sub(MOST);
        gone.iter_mut().filter(|g| !**g).take(extra).for_each(|g| *g = true);
        self.take_out(&gone)
    }

    /// Takes the points older than `oldest` out, but never the newest one. Gives their ids.
    fn forget_before(&mut self, oldest: i64) -> Vec<String> {
        let last = self.points.len().saturating_sub(1);
        // Up to the first one that stays: what a later point keeps may be from before it.
        let keep = self.points.iter().position(|p| p.time >= oldest).unwrap_or(last);
        let gone: Vec<bool> = (0..self.points.len()).map(|i| i < keep).collect();
        self.take_out(&gone)
    }

    fn take_out(&mut self, gone: &[bool]) -> Vec<String> {
        let mut flags = gone.iter();
        let mut out = Vec::new();
        self.points.retain(|p| {
            let goes = *flags.next().unwrap_or(&false);
            if goes {
                out.push(p.id.clone());
            }
            !goes
        });
        out
    }
}

/// Whether two moments have the same uncommitted work.
fn same_work(a: Option<&Snapshot>, b: Option<&Snapshot>) -> bool {
    match (a, b) {
        (None, None) => true,
        (Some(a), Some(b)) => a.same_as(b),
        _ => false,
    }
}

/// Every branch and tag, by full ref name. Not the ones that only point at another.
fn refs_now(ctx: &RepoCtx) -> Result<BTreeMap<String, String>, String> {
    let out = ctx.run(&[
        "for-each-ref",
        "--format=%(objectname) %(refname) %(symref)",
        "refs/heads",
        "refs/remotes",
        "refs/tags",
    ])?;
    Ok(out
        .lines()
        .filter_map(|l| {
            let mut f = l.splitn(3, ' ');
            let (hash, name, symref) = (f.next()?, f.next()?, f.next().unwrap_or(""));
            symref.is_empty().then(|| (name.to_string(), hash.to_string()))
        })
        .collect())
}

/// Where HEAD is, and the tree of its commit; an error in a repository without commits.
fn head_now(ctx: &RepoCtx) -> Result<(Head, String), String> {
    let out = ctx.run(&["rev-parse", "HEAD", "HEAD^{tree}", "--symbolic-full-name", "HEAD"])?;
    let mut lines = out.lines().map(str::trim);
    let (hash, tree) = (lines.next().unwrap_or_default(), lines.next().unwrap_or_default());
    let branch = lines.next().and_then(|r| r.strip_prefix("refs/heads/")).map(str::to_string);
    Ok((Head { branch, hash: hash.to_string() }, tree.to_string()))
}

impl Now {
    /// Reads it, with the uncommitted work in a snapshot (`last` when that is the same).
    fn read(ctx: &RepoCtx, untracked: bool, last: Option<&Snapshot>) -> Result<Now, String> {
        // Git takes most of its time to start, so everything that can be asked at once is.
        let bare = !ctx.path().join(".git").exists();
        let (refs, at, tracked) = std::thread::scope(|s| {
            let refs = s.spawn(|| refs_now(ctx));
            let at = s.spawn(|| head_now(ctx));
            let tracked = (!bare).then(|| snapshot::Tracked::read(ctx));
            let failed = || "reading the repository failed".to_string();
            (refs.join().unwrap_or_else(|_| Err(failed())), at.join().unwrap_or_else(|_| Err(failed())), tracked)
        });
        let (head, tree) = at?;
        let work = match tracked {
            Some(tracked) => snapshot::take(ctx, tracked?, &head, &tree, untracked, last)?,
            None => None,
        };
        Ok(Now { refs: refs?, head, tree, work })
    }
}

/// The refs that differ, from `before` to `after`.
fn moved(before: &BTreeMap<String, String>, after: &BTreeMap<String, String>) -> Vec<RefChange> {
    let names: BTreeSet<&String> = before.keys().chain(after.keys()).collect();
    names
        .into_iter()
        .filter(|n| before.get(*n) != after.get(*n))
        .map(|n| RefChange { name: n.clone(), before: before.get(n).cloned(), after: after.get(n).cloned() })
        .collect()
}

/// Make a point if anything is different from the newest one. The caller has the write lane.
fn record(ctx: &RepoCtx, why: Why) -> Result<(), String> {
    let _lane = ctx.try_write_lane().ok_or("Something else is changing the repository.")?;
    let mut log = Log::load(ctx);
    let last = log.points.last();
    let now_is = Now::read(ctx, log.untracked, last.and_then(|p| p.work.as_ref()))?;
    let changes = match last {
        Some(_) => moved(&log.refs, &now_is.refs),
        None => Vec::new(),
    };
    let head_moved = last.is_some_and(|p| p.head != now_is.head);
    let work_differs = last.is_some_and(|p| !same_work(p.work.as_ref(), now_is.work.as_ref()));
    if last.is_some() && changes.is_empty() && !head_moved && !work_differs {
        return Ok(());
    }
    let seen = matches!(why, Why::Seen { .. });
    // In the middle of a rebase HEAD goes from commit to commit; only the work done there counts.
    if seen && kind_in_progress(ctx)? != "none" && (now_is.work.is_none() || !work_differs) {
        return Ok(());
    }
    let (kind, label) = match why {
        _ if last.is_none() => (Kind::Start, String::new()),
        Why::Did(label, _) => (Kind::App, label.to_string()),
        Why::Seen { .. } if changes.is_empty() && !head_moved => (Kind::Work, String::new()),
        Why::Seen { .. } if !head_moved && !changes.iter().any(|c| c.name.starts_with("refs/heads/")) => {
            (Kind::Remote, String::new())
        }
        Why::Seen { app } => {
            let said = head_moved
                .then(|| ctx.try_run(&["log", "-g", "-1", "--format=%gs", "HEAD"]))
                .flatten()
                .unwrap_or_default();
            (if app { Kind::App } else { Kind::Outside }, said.trim().to_string())
        }
    };
    let point = Point {
        id: Running::of(ctx).new_id(),
        time: now(),
        label,
        kind,
        head: now_is.head,
        work: now_is.work,
        changes,
        undo: match why {
            Why::Did(_, undo) => undo.map(str::to_string),
            Why::Seen { .. } => None,
        },
    };
    keep(ctx, &point, &now_is.tree, matches!(why, Why::Did(..)))?;
    let mut to_follow = point.changes.clone();
    if let Some(before) = last.map(|p| &p.head)
        && before.branch.is_none()
        && point.head.branch.is_none()
    {
        to_follow.push(RefChange {
            name: "HEAD".into(),
            before: Some(before.hash.clone()),
            after: Some(point.head.hash.clone()),
        });
    }
    let label = point.label.clone();
    log.refs = now_is.refs;
    log.points.push(point);
    let gone = log.thin(now());
    log.save(ctx)?;
    let_go(ctx, &gone);
    // Every rewrite passes here, whichever program made it: the change IDs go along.
    versions::follow::follow(ctx, &to_follow, &label)
}

/// Note the repository as it is before an operation, so that it can come back to this. Whatever
/// changed since the last point was not this operation. An error only goes to the log: an
/// operation is not stopped by it.
pub fn before(ctx: &RepoCtx) {
    report(record(ctx, Why::Seen { app: false }));
}

/// Note what an operation did, with its entry in the undo log if it has one. Nothing is noted when
/// it changed nothing.
pub fn after(ctx: &RepoCtx, label: &str, undo: Option<&str>) {
    report(record(ctx, Why::Did(label, undo)));
}

/// Do `work` as one operation on the timeline, for actions without an entry in the undo log. The
/// caller has the write lane.
pub fn operation<T>(ctx: &RepoCtx, label: &str, work: impl FnOnce() -> Result<T, String>) -> Result<T, String> {
    before(ctx);
    let done = work();
    after(ctx, label, None);
    done
}

/// Put the uncommitted work of the worktree `folder`, untracked files too, in the Archive before
/// the worktree is removed; `name` is how its message calls it. Gives the files that are too large
/// to keep.
pub fn keep_left_behind(folder: &RepoCtx, name: &str) -> Result<Vec<String>, String> {
    let _lane = folder.write_lane();
    let (head, tree) = head_now(folder)?;
    let Some(work) = snapshot::take(folder, snapshot::Tracked::read(folder)?, &head, &tree, true, None)? else { return Ok(Vec::new()) };
    let stash = work.as_stash(folder, &head, &format!("Left in the worktree {name}"))?;
    super::archive::keep_stash(folder, &stash)?;
    Ok(work.left_out)
}

fn report(done: Result<(), String>) {
    if let Err(e) = done {
        log::warn!("the timeline missed something: {}", crate::core::redact::secrets(&e));
    }
}

/// The part of the refs' names that tells this work tree from the repository's others.
fn work_tree_key(ctx: &RepoCtx) -> String {
    match git_dirs(ctx.path()) {
        Some((own, shared)) if own != shared => {
            format!("wt-{}", own.file_name().unwrap_or_default().to_string_lossy())
        }
        _ => "main".to_string(),
    }
}

/// Keep the commits `point` needs from git's gc: where the refs were before it, HEAD and the
/// snapshot. They become the parents of one commit with a ref; what is no commit (an annotated
/// tag) gets a ref of its own. `fresh`: where the refs were was read a moment ago, so all of it is
/// still there.
fn keep(ctx: &RepoCtx, point: &Point, tree: &str, fresh: bool) -> Result<(), String> {
    let mut wanted: BTreeSet<String> = point.changes.iter().filter_map(|c| c.before.clone()).collect();
    wanted.insert(point.head.hash.clone());
    wanted.extend(point.work.iter().flat_map(Snapshot::commits));
    // Git is only asked when one may be gone, or is a tag.
    let sure = |c: &RefChange| c.before.is_none() || (fresh && c.name.starts_with("refs/heads/"));
    let kinds = if point.changes.iter().all(sure) {
        wanted.into_iter().map(|h| (h, "commit".to_string())).collect()
    } else {
        kinds_of(ctx, wanted)?
    };
    let mut commit = format!("tree {tree}\n");
    let mut refs = String::new();
    let key = work_tree_key(ctx);
    for (i, (hash, kind)) in kinds.iter().enumerate() {
        if kind == "commit" {
            commit.push_str(&format!("parent {hash}\n"));
        } else {
            refs.push_str(&format!("create {PREFIX}{key}/{}.{i} {hash}\n", point.id));
        }
    }
    let by = format!("Git Manager <{}> {} +0000", snapshot::EMAIL, point.time);
    commit.push_str(&format!("author {by}\ncommitter {by}\n\n{KEEPER}\n"));
    let made = ctx.run_with_input(&["hash-object", "-t", "commit", "-w", "--stdin"], commit.as_bytes())?;
    refs.push_str(&format!("create {PREFIX}{key}/{} {}\n", point.id, made.trim()));
    ctx.run_with_input(&["update-ref", "--stdin"], refs.as_bytes()).map(|_| ())
}

/// The kind (`commit`, `tag`) of each object that exists.
pub(super) fn kinds_of(
    ctx: &RepoCtx,
    hashes: impl IntoIterator<Item = String>,
) -> Result<Vec<(String, String)>, String> {
    let input: String = hashes.into_iter().map(|h| format!("{h}\n")).collect();
    let args = ["cat-file", "--batch-check=%(objectname) %(objecttype)"];
    let out = ctx.run_with_input(&args, input.as_bytes())?;
    Ok(out
        .lines()
        .filter_map(|l| l.split_once(' '))
        .filter(|(_, kind)| *kind != "missing")
        .map(|(h, k)| (h.to_string(), k.to_string()))
        .collect())
}

/// Delete the refs of points that left the log.
fn let_go(ctx: &RepoCtx, ids: &[String]) {
    if ids.is_empty() {
        return;
    }
    let gone: BTreeSet<&str> = ids.iter().map(String::as_str).collect();
    delete_refs(ctx, &format!("{PREFIX}{}/", work_tree_key(ctx)), |id| gone.contains(id));
}

/// Delete the points' refs under `folder` whose point id `goes`.
fn delete_refs(ctx: &RepoCtx, folder: &str, goes: impl Fn(&str) -> bool) {
    let refs = ctx.try_run(&["for-each-ref", "--format=%(refname)", folder]).unwrap_or_default();
    let script: String = refs
        .lines()
        .filter(|r| r.strip_prefix(folder).is_some_and(|name| goes(name.split('.').next().unwrap_or(name))))
        .map(|r| format!("delete {r}\n"))
        .collect();
    if !script.is_empty() {
        let _ = ctx.run_with_input(&["update-ref", "--stdin"], script.as_bytes());
    }
}

/// Forget points older than `keep_days` (0 keeps them), and the refs that no log has any more:
/// those of work trees that were removed. At most once an hour, since the Archive asks for it
/// whenever it is read; and not while something is changing the repository.
pub fn prune(ctx: &RepoCtx, keep_days: u32) {
    #[derive(Default)]
    struct Pruned(Mutex<HashMap<(std::path::PathBuf, u32), i64>>);
    let time = now();
    let Some(_lane) = ctx.try_write_lane() else { return };
    let pruned = ctx.shared::<Pruned>();
    {
        let mut pruned = pruned.0.lock().unwrap_or_else(PoisonError::into_inner);
        let last = pruned.entry((ctx.path().to_path_buf(), keep_days)).or_insert(0);
        if time - *last < 3600 {
            return;
        }
        *last = time;
    }
    prune_now(ctx, keep_days, time);
}

fn prune_now(ctx: &RepoCtx, keep_days: u32, time: i64) {
    let mut log = Log::load(ctx);
    if keep_days > 0 && !log.forget_before(time - i64::from(keep_days) * 86_400).is_empty() {
        report(log.save(ctx));
    }
    let known: BTreeSet<&str> = log.points.iter().map(|p| p.id.as_str()).collect();
    delete_refs(ctx, &format!("{PREFIX}{}/", work_tree_key(ctx)), |id| !known.contains(id));
    // Work trees that are gone.
    let Some((_, shared)) = git_dirs(ctx.path()) else { return };
    let refs = ctx.try_run(&["for-each-ref", "--format=%(refname)", PREFIX]).unwrap_or_default();
    let keys: BTreeSet<&str> =
        refs.lines().filter_map(|r| r.strip_prefix(PREFIX)?.split_once('/')).map(|(key, _)| key).collect();
    for key in keys {
        if let Some(name) = key.strip_prefix("wt-")
            && !shared.join("worktrees").join(name).is_dir()
        {
            delete_refs(ctx, &format!("{PREFIX}{key}/"), |_| true);
        }
    }
}

/// Every commit the log knows of, for finding the ones that nothing else has any more.
pub(super) fn commits(ctx: &RepoCtx) -> Vec<String> {
    let log = Log::load(ctx);
    let mut out: BTreeSet<String> = log.points.iter().map(|p| p.head.hash.clone()).collect();
    for c in log.points.iter().flat_map(|p| &p.changes) {
        out.extend(c.before.iter().chain(&c.after).cloned());
    }
    out.into_iter().collect()
}

/// A point as the window lists it.
#[derive(Serialize, Debug)]
#[serde(rename_all = "camelCase")]
pub struct Listed {
    pub id: String,
    pub time: i64,
    pub label: String,
    pub kind: Kind,
    pub head: Head,
    /// How many files had uncommitted changes.
    pub files: usize,
    /// Changed files that were too large for the snapshot.
    pub left_out: Vec<String>,
    /// How many branches and tags moved.
    pub moved: usize,
    /// The name of the one that moved, when it is one.
    pub only: Option<String>,
    /// Undo takes this back next.
    pub next: bool,
    /// It was undone, and Redo can do it again.
    pub undone: bool,
}

/// The timeline for the window.
#[derive(Serialize, Debug)]
#[serde(rename_all = "camelCase")]
pub struct Timeline {
    /// Snapshots have the untracked files too.
    pub untracked: bool,
    /// Newest first.
    pub points: Vec<Listed>,
}

/// The timeline, newest first. What was not noted yet is, so the first point is now.
pub fn list(ctx: &RepoCtx) -> Timeline {
    if ctx.try_write_lane().is_some() {
        report(record(ctx, Why::Seen { app: false }));
    }
    let log = Log::load(ctx);
    let next = super::next_undo(ctx);
    let undone = super::redo_ids(ctx);
    let has = |id: &Option<String>, all: &[String]| id.as_ref().is_some_and(|id| all.contains(id));
    let points = log.points.into_iter().rev().map(|p| Listed {
        next: next.is_some() && p.undo == next,
        undone: has(&p.undo, &undone),
        files: p.work.as_ref().map_or(0, |w| w.files),
        left_out: p.work.map(|w| w.left_out).unwrap_or_default(),
        moved: p.changes.len(),
        only: match &p.changes[..] {
            [one] => Some(one.short_name().to_string()),
            _ => None,
        },
        id: p.id,
        time: p.time,
        label: p.label,
        kind: p.kind,
        head: p.head,
    });
    Timeline { untracked: log.untracked, points: points.collect() }
}

/// Have the snapshots of this repository include untracked files, or not.
pub fn set_untracked(ctx: &RepoCtx, on: bool) -> Result<(), String> {
    let _lane = ctx.write_lane();
    let mut log = Log::load(ctx);
    log.untracked = on;
    log.save(ctx)?;
    record(ctx, Why::Seen { app: false })
}

#[cfg(test)]
mod tests;
