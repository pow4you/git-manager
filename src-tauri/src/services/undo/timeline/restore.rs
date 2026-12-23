//! Bringing a point of the timeline back: what the repository was like then, and going back to all
//! of it, to one branch, or to the uncommitted work. The remotes are never touched, and
//! remote-tracking branches stay as they are: they say what the remote has now.
//!
//! Everything as it is goes on the timeline first, and going back to all of it is one step for
//! Undo. Files that no snapshot has (untracked ones, unless the repository asks for them) are never
//! overwritten or deleted.

use std::collections::{BTreeMap, BTreeSet, HashSet};

use serde::{Deserialize, Serialize};

use super::snapshot::{self, PrivateIndex, Snapshot};
use super::{Head, Log, Now, Point, after, head_now, kinds_of, record, same_work, Why};
use crate::core::git::short_sha;
use crate::core::repo_ctx::RepoCtx;
use crate::core::repo_state::ensure_idle;
use crate::services::history::graph::{self, Graph};
use crate::services::undo::{self, RefChange, archive};
use crate::services::worktrees;

/// How many rows the graph of a point has.
const ROWS: usize = 200;

/// HEAD and the uncommitted work, at one moment.
#[derive(Serialize, Deserialize, Debug, Clone)]
pub struct Place {
    pub head: Head,
    pub work: Option<Snapshot>,
}

impl Place {
    /// What the files are like in it.
    fn tree(&self) -> &str {
        self.work.as_ref().map_or(&self.head.hash, |w| &w.tree)
    }

    fn index(&self) -> &str {
        self.work.as_ref().map_or(&self.head.hash, |w| &w.index)
    }

    /// The commits it needs.
    pub fn commits(&self) -> Vec<String> {
        let work = self.work.iter().flat_map(Snapshot::commits);
        std::iter::once(self.head.hash.clone()).chain(work).collect()
    }
}

/// A local branch at a point and now.
#[derive(Serialize, Debug, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct BranchThen {
    pub name: String,
    /// Its tip then; `None` when it did not exist.
    pub then: Option<String>,
    /// Its tip now; `None` when it is gone.
    pub now: Option<String>,
    /// The folder of the other worktree that has it checked out: it stays as it is.
    pub elsewhere: Option<String>,
}

/// What the repository was like at a point.
#[derive(Serialize, Debug)]
#[serde(rename_all = "camelCase")]
pub struct Then {
    pub id: String,
    pub head: Head,
    /// Every branch and tag as it was then.
    pub graph: Graph,
    /// Local branches that are different now, then the others, by name.
    pub branches: Vec<BranchThen>,
    /// How many tags are different now.
    pub tags: usize,
    /// Files with uncommitted changes then.
    pub files: Vec<String>,
    /// Changed files that were too large for the snapshot.
    pub left_out: Vec<String>,
    /// HEAD, every branch and tag, and the uncommitted work are as they were.
    pub same: bool,
}

const HEADS: &str = "refs/heads/";
const TAGS: &str = "refs/tags/";

/// The branches that other worktrees have checked out, with their folders.
fn elsewhere(ctx: &RepoCtx) -> BTreeMap<String, String> {
    let all = worktrees::list(ctx).unwrap_or_default();
    let others = all.into_iter().filter(|w| !w.current && !w.missing);
    others.filter_map(|w| Some((w.branch?, w.path))).collect()
}

/// What the repository was like at the point `id`, against what it is like now.
pub fn at(ctx: &RepoCtx, id: &str) -> Result<Then, String> {
    let log = Log::load(ctx);
    let (point, refs) = log.at(id)?;
    let now_is = Now::read(ctx, log.untracked, point.work.as_ref())?;
    let taken = elsewhere(ctx);
    let names: BTreeSet<&String> = refs.keys().chain(now_is.refs.keys()).collect();
    let mut branches: Vec<BranchThen> = names
        .iter()
        .filter_map(|n| {
            let name = n.strip_prefix(HEADS)?;
            Some(BranchThen {
                name: name.to_string(),
                then: refs.get(*n).cloned(),
                now: now_is.refs.get(*n).cloned(),
                elsewhere: taken.get(name).cloned(),
            })
        })
        .collect();
    branches.sort_by_key(|b| b.then == b.now);
    let tags = names.iter().filter(|n| n.starts_with(TAGS) && refs.get(**n) != now_is.refs.get(**n)).count();
    Ok(Then {
        id: point.id.clone(),
        head: point.head.clone(),
        graph: graph::then::at(ctx, &refs, &point.head, point.work.is_some(), ROWS)?,
        same: tags == 0
            && point.head == now_is.head
            && branches.iter().all(|b| b.then == b.now)
            && same_work(point.work.as_ref(), now_is.work.as_ref()),
        branches,
        tags,
        files: point.work.as_ref().map(|w| w.paths(ctx)).unwrap_or_default(),
        left_out: point.work.as_ref().map(|w| w.left_out.clone()).unwrap_or_default(),
    })
}

/// The start of the messages about `point`: its label, or when it was.
fn name_of(point: &Point) -> String {
    match &*point.label {
        "" => "an earlier moment".to_string(),
        label => format!("after \"{label}\""),
    }
}

/// Note the repository as it is; going back stops when that fails, because then something would be
/// lost. Gives where it is and its refs.
fn noted(ctx: &RepoCtx) -> Result<(Place, BTreeMap<String, String>), String> {
    record(ctx, Why::Seen { app: false })?;
    let log = Log::load(ctx);
    let last = log.points.last().ok_or("The timeline is empty.")?;
    if let Some(w) = &last.work
        && !w.left_out.is_empty()
    {
        return Err(format!(
            "{} changed and is too large for the timeline to keep. Commit or stash it first.",
            w.left_out.join(", ")
        ));
    }
    Ok((Place { head: last.head.clone(), work: last.work.clone() }, log.refs))
}

/// Go back to everything as it was at the point `id`: every local branch and tag, HEAD, the index
/// and the tracked files. Branches checked out in another worktree stay.
pub fn everything(ctx: &RepoCtx, id: &str) -> Result<String, String> {
    let _lane = ctx.write_lane();
    ensure_idle(ctx)?;
    let (from, refs) = noted(ctx)?;
    let log = Log::load(ctx);
    let (point, then) = log.at(id)?;
    let to = Place { head: point.head.clone(), work: point.work.clone() };
    let taken = elsewhere(ctx);
    if let Some(branch) = &to.head.branch
        && let Some(path) = taken.get(branch)
    {
        return Err(format!("{branch} was checked out then, and is now in the worktree {path}."));
    }
    let ours = |refs: &BTreeMap<String, String>| -> BTreeMap<String, String> {
        let ours = |n: &str| match n.strip_prefix(HEADS) {
            Some(branch) => !taken.contains_key(branch),
            None => n.starts_with(TAGS),
        };
        refs.iter().filter(|(n, _)| ours(n)).map(|(n, h)| (n.clone(), h.clone())).collect()
    };
    let stayed = taken.keys().filter(|b| {
        let name = format!("{HEADS}{b}");
        refs.get(&name) != then.get(&name)
    });
    let stayed: Vec<&str> = stayed.map(String::as_str).collect();
    let changes = super::moved(&ours(&refs), &ours(&then));
    if changes.is_empty() && from.head == to.head && same_work(from.work.as_ref(), to.work.as_ref()) {
        return Ok("Everything is as it was then.".into());
    }
    let needed: BTreeSet<String> = changes.iter().filter_map(|c| c.after.clone()).chain(to.commits()).collect();
    let there: HashSet<String> = kinds_of(ctx, needed.iter().cloned())?.into_iter().map(|(h, _)| h).collect();
    if let Some(gone) = needed.iter().find(|h| !there.contains(*h)) {
        return Err(format!("Git has cleaned up {}, which this needs.", short_sha(gone)));
    }

    let label = format!("Go back to {}", name_of(point));
    let kept = go(ctx, &label, &changes, &from, &to, log.untracked)?;
    // What was made since then goes, and is listed with the other deleted branches.
    for c in changes.iter().filter(|c| c.after.is_none()) {
        if let (Some(branch), Some(tip)) = (c.name.strip_prefix(HEADS), &c.before) {
            let _ = archive::keep_branch(ctx, branch, tip, None);
        }
    }
    undo::record_restored(ctx, &label, changes, from, to)?;
    let mut said = "Everything is as it was then.".to_string();
    if !stayed.is_empty() {
        said += &format!(" {} stayed: checked out in another worktree.", stayed.join(", "));
    }
    Ok(said + &note_kept(&kept))
}

fn note_kept(kept: &[String]) -> String {
    match kept {
        [] => String::new(),
        _ => format!(" Left as they are now: {}.", kept.join(", ")),
    }
}

/// Moves the refs, HEAD, the index and the files from one place to another; when a step fails, the
/// ones before it are taken back. The caller made sure that `from` is how things are and that a
/// snapshot has it. Gives the untracked files that were there with other content and stay.
pub fn go(
    ctx: &RepoCtx,
    label: &str,
    changes: &[RefChange],
    from: &Place,
    to: &Place,
    replace_untracked: bool,
) -> Result<Vec<String>, String> {
    let cleared = Cleared::make_room(ctx, to.tree())?;
    let moved = put_files(ctx, to).and_then(|_| {
        move_refs(ctx, label, changes, &from.head, &to.head)
    });
    if let Err(e) = moved {
        if let Err(back) = put_files(ctx, from) {
            log::error!("could not put the files back: {}", crate::core::redact::secrets(&back));
        }
        cleared.put_back(ctx);
        return Err(e);
    }
    match to.work.as_ref().and_then(|w| w.untracked.as_ref()) {
        Some(u) => snapshot::put_untracked(ctx, u, replace_untracked),
        None => Ok(Vec::new()),
    }
}

/// Untracked files that are the same as tracked ones of the tree to come. Git would overwrite
/// them; they are removed first, and only when none of the others is in the way.
struct Cleared {
    index: PrivateIndex,
    paths: Vec<String>,
}

impl Cleared {
    fn make_room(ctx: &RepoCtx, tree: &str) -> Result<Self, String> {
        let index = PrivateIndex::new(ctx)?;
        index.run(ctx, &["read-tree", tree])?;
        // Also the ignored ones.
        let others = ctx.run(&["ls-files", "-z", "--others"])?;
        let others: HashSet<&str> = others.split('\0').filter(|p| !p.is_empty()).collect();
        let mut paths: Vec<String> =
            index.files(ctx)?.into_iter().filter(|p| others.contains(p.as_str())).collect();
        if !paths.is_empty() {
            let differing: HashSet<String> = index.differing(ctx)?.into_iter().collect();
            let in_the_way: Vec<&str> =
                paths.iter().filter(|p| differing.contains(*p)).map(String::as_str).collect();
            if !in_the_way.is_empty() {
                return Err(format!(
                    "Untracked files are in the way: {}. Move or commit them first.",
                    in_the_way.join(", ")
                ));
            }
            paths.retain(|p| std::fs::remove_file(ctx.path().join(p)).is_ok());
        }
        Ok(Self { index, paths })
    }

    fn put_back(&self, ctx: &RepoCtx) {
        if !self.paths.is_empty() {
            let _ = self.index.with_paths(ctx, &["checkout-index", "-z", "--stdin"], &self.paths);
        }
    }
}

/// Make the tracked files and the index what they are in `place`.
fn put_files(ctx: &RepoCtx, place: &Place) -> Result<(), String> {
    ctx.run(&["read-tree", "--reset", "-u", place.tree()])?;
    if place.index() != place.tree() {
        ctx.run(&["read-tree", place.index()])?;
    }
    // Only for the time stamps; it reports files that have changes as a failure.
    let _ = ctx.run(&["update-index", "-q", "--refresh"]);
    Ok(())
}

/// Moves the refs and then HEAD, which is on no branch meanwhile, so that its branch may move too.
fn move_refs(ctx: &RepoCtx, label: &str, changes: &[RefChange], from: &Head, to: &Head) -> Result<(), String> {
    let said = format!("git-manager: {label}");
    let detach = |hash: &str| ctx.run(&["update-ref", "--no-deref", "-m", &said, "HEAD", hash]).map(|_| ());
    let point_at = |head: &Head| match &head.branch {
        Some(b) => ctx.run(&["symbolic-ref", "-m", &said, "HEAD", &format!("{HEADS}{b}")]).map(|_| ()),
        None => detach(&head.hash),
    };
    // First the ones that go: `feat` must be gone before `feat/x` can be made.
    let (gone, others): (Vec<_>, Vec<_>) = changes.iter().cloned().partition(|c| c.after.is_none());
    detach(&to.hash)?;
    let done = undo::apply(ctx, label, &gone).and_then(|_| {
        undo::apply(ctx, label, &others).inspect_err(|_| {
            let back: Vec<RefChange> = gone.iter().map(RefChange::reversed).collect();
            let _ = undo::apply(ctx, &format!("take back {label}"), &back);
        })
    });
    if done.is_err() {
        let _ = point_at(from);
        return done;
    }
    if to.branch.is_some() { point_at(to) } else { Ok(()) }
}

/// Bring one local branch back to where it was at the point `id`; nothing else moves.
pub fn branch(ctx: &RepoCtx, id: &str, name: &str) -> Result<String, String> {
    let _lane = ctx.write_lane();
    ensure_idle(ctx)?;
    super::before(ctx);
    let full = format!("{HEADS}{name}");
    let (_, then) = Log::load(ctx).at(id).map(|(p, refs)| (p.id.clone(), refs))?;
    let tip = then.get(&full).ok_or_else(|| format!("{name} did not exist then."))?;
    let tip = ctx.commit_of(tip).ok_or_else(|| format!("Git has cleaned up the commits {name} had then."))?;
    let now_at = ctx.rev(&full);
    if now_at.as_ref() == Some(&tip) {
        return Ok(format!("{name} is where it was then."));
    }
    if let Some(w) = worktrees::checked_out_elsewhere(ctx, name) {
        return Err(format!("{name} is checked out in the worktree {}. Move it there.", w.path));
    }
    let label = format!("Restore {name}");
    let change = [RefChange::branch(name, now_at.clone(), Some(tip.clone()))];
    let (head, _) = head_now(ctx)?;
    if head.branch.as_deref() == Some(name) {
        let intent = undo::intend(ctx, &label, &change)?;
        // Refuses rather than overwrite uncommitted changes.
        let moved = ctx.run(&["reset", "--keep", "-q", &tip]);
        let settled = intent.done();
        moved?;
        settled?;
    } else {
        undo::move_refs(ctx, &label, change.to_vec())?;
    }
    let at = short_sha(&tip);
    Ok(if now_at.is_some() { format!("Moved {name} back to {at}.") } else { format!("Restored {name} at {at}.") })
}

/// Bring the uncommitted work of the point `id` back on top of what is there now. Git refuses when
/// it would overwrite other uncommitted changes.
pub fn work(ctx: &RepoCtx, id: &str) -> Result<String, String> {
    let _lane = ctx.write_lane();
    ensure_idle(ctx)?;
    super::before(ctx);
    let log = Log::load(ctx);
    let (point, _) = log.at(id)?;
    let work = point.work.as_ref().ok_or("There were no uncommitted changes then.")?;
    if ctx.commit_of(&work.commit).is_none() {
        return Err("Git has cleaned up those changes.".into());
    }
    let mut kept = Vec::new();
    let mut conflicts = Vec::new();
    if work.tree != tree_now(ctx, &log)? {
        conflicts = undo::apply_stash(ctx, &work.commit)?;
    }
    if let Some(u) = &work.untracked {
        kept = snapshot::put_untracked(ctx, u, false)?;
    }
    after(ctx, &format!("Bring back uncommitted changes from {}", name_of(point)), None);
    if !conflicts.is_empty() {
        return Ok(format!("The changes are back, with conflicts in {}.", conflicts.join(", ")));
    }
    Ok(format!("The uncommitted changes are back.{}", note_kept(&kept)))
}

/// The tree of the tracked files now, from the newest point.
fn tree_now(ctx: &RepoCtx, log: &Log) -> Result<String, String> {
    let last = log.points.last().ok_or("The timeline is empty.")?;
    match &last.work {
        Some(w) => Ok(w.tree.clone()),
        None => ctx.rev(&format!("{}^{{tree}}", last.head.hash)).ok_or("HEAD has no commit.".into()),
    }
}

/// Where the repository is now, noted on the timeline.
pub fn place(ctx: &RepoCtx) -> Result<Place, String> {
    noted(ctx).map(|(place, _)| place)
}

/// Whether two places are the same.
pub fn same_place(a: &Place, b: &Place) -> bool {
    a.head == b.head && same_work(a.work.as_ref(), b.work.as_ref())
}
