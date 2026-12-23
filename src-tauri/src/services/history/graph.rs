//! Commit log with lane layout for the branch graph.
//!
//! Each row carries the node column plus the line segments for its top half (from the row's
//! top edge to the node's centre line) and bottom half (centre line to bottom edge). Segments
//! are `[from_column, to_column]`. Lanes keep their column until they end, so pass-through
//! lines are always vertical. The default branch's line keeps column 0 (Fork's trunk).

mod saved_walk;
pub mod scope;
pub mod then;

use std::collections::{HashMap, HashSet};
use std::hash::{DefaultHasher, Hash, Hasher};
use std::path::PathBuf;
use std::sync::{Arc, Mutex};
use std::time::Instant;

use serde::{Deserialize, Serialize};

use crate::core::repo_ctx::RepoCtx;
use crate::core::git;
use crate::core::saved::{Answer, Read};
use crate::services::branches;
use crate::services::history::missing;
use scope::{Near, Scope};

/// Hash of the pseudo row for uncommitted changes at the top of the graph.
pub const WORK_TREE: &str = "worktree";

/// A branch, tag or HEAD label on a graph row.
#[derive(Serialize, Clone, Debug)]
#[serde(rename_all = "camelCase")]
pub struct RefLabel {
    /// The short ref name, e.g. `main` or `origin/main`.
    pub name: String,
    /// `head` (checked-out branch or detached HEAD), `local`, `remote` or `tag`.
    pub kind: String,
    /// On a commit inside a folded merge; shown on the merge row, greyed.
    #[serde(skip_serializing_if = "std::ops::Not::not")]
    pub folded: bool,
}

/// A stash shown as a row of its own above the commit it was made on.
#[derive(Serialize, Deserialize, Clone, Debug)]
#[serde(rename_all = "camelCase")]
pub struct StashRow {
    /// `stash@{0}`.
    pub name: String,
    /// The branch it was made on, when the message says.
    pub branch: Option<String>,
}

/// Another worktree with uncommitted changes, shown as a row of its own above the commit it has
/// checked out. The window has the list already (`services::worktrees`) and passes them in.
#[derive(Serialize, Deserialize, Clone, Debug, PartialEq, Eq, Hash)]
#[serde(rename_all = "camelCase")]
pub struct WorktreeRow {
    /// Its folder.
    pub path: String,
    /// The folder's name.
    pub name: String,
    /// The branch it has checked out; None when detached.
    pub branch: Option<String>,
    /// The commit it has checked out.
    pub head: String,
    /// How many uncommitted changes it has.
    pub changes: usize,
}

/// The hash of another worktree's row: this, then its folder.
const WORKTREE_PREFIX: &str = "worktree:";

/// One row of the history graph: a commit (or stash) and the lines drawn around it.
#[derive(Serialize, Debug, Clone)]
#[serde(rename_all = "camelCase")]
pub struct Row {
    /// The full hash.
    pub hash: String,
    /// Parent hashes, first parent first.
    pub parents: Vec<String>,
    /// The author's name.
    pub author: String,
    /// The author's email.
    pub email: String,
    /// Author date, unix seconds.
    pub time: i64,
    /// The subject line.
    pub subject: String,
    /// The message has more than its subject line.
    pub has_body: bool,
    /// The column of the commit's dot.
    pub col: usize,
    /// Lines in the row's top half, as `[from column, to column]`.
    pub top: Vec<[usize; 2]>,
    /// Lines in the row's bottom half, as `[from column, to column]`.
    pub bottom: Vec<[usize; 2]>,
    /// Columns whose line in the top or bottom half is dotted (a stash's line to its base).
    pub dotted_top: Vec<usize>,
    /// Columns whose bottom-half line is dotted.
    pub dotted_bottom: Vec<usize>,
    /// Branch, tag and HEAD labels on the commit.
    pub refs: Vec<RefLabel>,
    /// A folded merge: how many commits it hides.
    pub folded: Option<usize>,
    /// Set when the row is a stash rather than a commit.
    pub stash: Option<StashRow>,
    /// Set when the row is another worktree's uncommitted changes.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub worktree: Option<WorktreeRow>,
    /// A shallow clone's history stops here: the commit's parents were not downloaded.
    #[serde(skip_serializing_if = "std::ops::Not::not")]
    pub shallow: bool,
}

/// The history graph: rows in topological order, newest first.
#[derive(Serialize, Debug)]
#[serde(rename_all = "camelCase")]
pub struct Graph {
    /// The rows.
    pub rows: Vec<Row>,
    /// The widest row's column count.
    pub max_cols: usize,
    /// The log was cut off at the limit; older history is not shown.
    pub truncated: bool,
}

/// Lane assignment for commits given in topological order (children before parents).
pub struct Layout {
    /// The lanes, by column; None for a free column.
    lanes: Vec<Option<Lane>>,
    /// The default branch's tip while it is not placed yet: column 0 waits for it.
    trunk: Option<String>,
}

/// A lane waiting for a commit; dotted while it is a stash's line to its base.
#[derive(Clone)]
struct Lane {
    /// The commit the lane waits for.
    hash: String,
    /// The lane is a stash's dotted line to its base.
    dotted: bool,
}

/// Where a commit goes and which lines its row draws (see [`Row`]).
pub struct Placement {
    /// The column of the dot.
    pub col: usize,
    /// Lines in the top half, `[from, to]`.
    pub top: Vec<[usize; 2]>,
    /// Lines in the bottom half, `[from, to]`.
    pub bottom: Vec<[usize; 2]>,
    /// Columns whose top-half line is dotted.
    pub dotted_top: Vec<usize>,
    /// Columns whose bottom-half line is dotted.
    pub dotted_bottom: Vec<usize>,
}

impl Default for Layout {
    fn default() -> Self {
        Self::new()
    }
}

impl Layout {
    /// An empty layout.
    pub fn new() -> Self {
        Layout {
            lanes: Vec::new(),
            trunk: None,
        }
    }

    /// A layout that keeps column 0 free for the commit `tip` and its first parents.
    pub fn with_trunk(tip: Option<String>) -> Self {
        Layout {
            lanes: Vec::new(),
            trunk: tip,
        }
    }

    /// Whether lane `i` waits for `hash`.
    fn waits_for(&self, i: usize, hash: &str) -> bool {
        self.lanes[i].as_ref().is_some_and(|l| l.hash == hash)
    }

    /// A free column (not `except`), opening a new one when none is free; column 0 stays
    /// reserved while the trunk is not placed.
    fn free_lane(&mut self, except: usize) -> usize {
        let reserved = self.trunk.is_some();
        if reserved && self.lanes.is_empty() {
            self.lanes.push(None);
        }
        match self
            .lanes
            .iter()
            .enumerate()
            .position(|(i, l)| l.is_none() && i != except && !(reserved && i == 0))
        {
            Some(i) => i,
            None => {
                self.lanes.push(None);
                self.lanes.len() - 1
            }
        }
    }

    #[cfg(test)]
    pub fn place(&mut self, hash: &str, parents: &[String]) -> Placement {
        self.place_row(hash, parents, false)
    }

    /// Place one row. A stash (`dotted`) gets a lane of its own and a dotted line to its base.
    pub fn place_row(&mut self, hash: &str, parents: &[String], dotted: bool) -> Placement {
        let targets: Vec<usize> = (0..self.lanes.len())
            .filter(|&i| self.waits_for(i, hash))
            .collect();
        // The trunk's tip takes column 0, and so does the uncommitted-changes row on top of it.
        let trunk_free = self.lanes.first().is_none_or(|l| l.is_none());
        let takes_trunk = self.trunk.as_deref() == Some(hash)
            || (hash == WORK_TREE
                && trunk_free
                && parents.first().map(String::as_str) == self.trunk.as_deref());
        if self.trunk.as_deref() == Some(hash) {
            self.trunk = None;
        }
        let col = if takes_trunk {
            if self.lanes.is_empty() {
                self.lanes.push(None);
            }
            0
        } else {
            match targets.first() {
                Some(&c) => c,
                None => self.free_lane(usize::MAX),
            }
        };

        let mut top = Vec::new();
        let mut dotted_top = Vec::new();
        for (i, lane) in self.lanes.iter().enumerate() {
            let Some(lane) = lane else { continue };
            top.push(if lane.hash == hash { [i, col] } else { [i, i] });
            if lane.dotted {
                dotted_top.push(i);
            }
        }

        for &t in &targets {
            self.lanes[t] = None;
        }
        let mut bottom = Vec::new();
        let mut dotted_bottom = Vec::new();
        for (i, lane) in self.lanes.iter().enumerate() {
            let Some(lane) = lane else { continue };
            bottom.push([i, i]);
            if lane.dotted {
                dotted_bottom.push(i);
            }
        }
        for (n, parent) in parents.iter().enumerate() {
            let waiting = (0..self.lanes.len()).find(|&j| self.waits_for(j, parent));
            let lane = if n == 0 {
                // The first parent continues straight down in the node's column.
                self.lanes[col] = Some(Lane {
                    hash: parent.clone(),
                    dotted,
                });
                col
            } else if let Some(j) = waiting {
                j
            } else {
                let j = self.free_lane(col);
                self.lanes[j] = Some(Lane {
                    hash: parent.clone(),
                    dotted: false,
                });
                j
            };
            if !bottom.contains(&[col, lane]) {
                bottom.push([col, lane]);
            }
            if dotted && !dotted_bottom.contains(&lane) {
                dotted_bottom.push(lane);
            }
        }

        while matches!(self.lanes.last(), Some(None)) {
            self.lanes.pop();
        }
        Placement {
            col,
            top,
            bottom,
            dotted_top,
            dotted_bottom,
        }
    }
}

/// Rows in a page: the first page, and each page loaded when the graph scrolls near its end.
pub const PAGE: usize = 2000;

/// Commits asked of git at least per call. Tests ask for few, so pages run into each other.
#[cfg(not(test))]
const FETCH: usize = PAGE;
#[cfg(test)]
const FETCH: usize = 2;

/// Commits fetched past a commit that a page was asked to reach, so it has rows below it.
const AFTER_FOUND: usize = 200;

/// Walks that stay cached; the least recently used goes first.
const CACHED_WALKS: usize = 6;

/// Branch, tag and HEAD labels by the commit they point at, from
/// `for-each-ref --format=%(objectname)%1f%(*objectname)%1f%(refname)%1f%(refname:short)%1f%(HEAD)%1f%(symref)`
/// output, plus a `HEAD` label on `detached_head`. A `scope` leaves out the branches it does not show.
fn ref_labels(out: &str, detached_head: Option<&str>, scope: Option<&Scope>) -> HashMap<String, Vec<RefLabel>> {
    let mut map: HashMap<String, Vec<RefLabel>> = HashMap::new();
    for line in out.lines() {
        let f: Vec<&str> = line.split('\x1f').collect();
        // Fetched heads of pull requests are walked but get no label.
        if f.len() < 6 || !f[5].is_empty() || f[2].starts_with("refs/pull/") {
            continue;
        }
        if scope.is_some_and(|s| !s.labels(f[2])) {
            continue;
        }
        // Annotated tags point at a tag object; use the commit it peels to.
        let target = if f[1].is_empty() { f[0] } else { f[1] };
        let kind = if f[4] == "*" {
            "head"
        } else if f[2].starts_with("refs/heads/") {
            "local"
        } else if f[2].starts_with("refs/remotes/") {
            "remote"
        } else {
            "tag"
        };
        map.entry(target.to_string()).or_default().push(RefLabel {
            name: f[3].to_string(),
            kind: kind.into(),
            folded: false,
        });
    }
    if let Some(h) = detached_head {
        map.entry(h.to_string()).or_default().insert(
            0,
            RefLabel {
                name: "HEAD".into(),
                kind: "head".into(),
                folded: false,
            },
        );
    }
    for labels in map.values_mut() {
        let order = |k: &str| match k {
            "head" => 0,
            "local" => 1,
            "remote" => 2,
            _ => 3,
        };
        labels.sort_by_key(|l| order(&l.kind));
    }
    map
}

/// What the graph shows besides the commits.
#[derive(Default)]
pub struct Options {
    /// Merges whose second-parent commits are folded away.
    pub folded: HashSet<String>,
    /// Stashes as rows of their own.
    pub stashes: bool,
    /// Branches left out, as full ref names; the checked-out one shows all the same.
    pub hidden: HashSet<String>,
    /// Only the checked-out branch, what it was made from and the default branch.
    pub only: bool,
    /// Other worktrees with uncommitted changes, as rows of their own.
    pub worktrees: Vec<WorktreeRow>,
}

/// What the frontend holds and what it asks for.
#[derive(Default)]
pub struct Request {
    /// The key and row count of the rows the frontend holds. While the key still holds, those
    /// rows are not sent again.
    pub have: Option<(String, usize)>,
    /// How many rows the frontend wants in all.
    pub want: usize,
    /// Load until one of these commits is a row (a search match or a branch tip below the
    /// loaded rows), plus some rows below it.
    pub until: Vec<String>,
}

/// Rows of the graph from `from` on; the frontend keeps the rows it holds before `from` and
/// drops the rest.
#[derive(Serialize, Debug)]
#[serde(rename_all = "camelCase")]
pub struct Page {
    /// Names what the rows were laid out from: the ref tips, HEAD, uncommitted changes, folded
    /// merges and stashes. A request whose `have` names another key gets rows from 0.
    pub key: String,
    /// Where `rows` start.
    pub from: usize,
    /// The rows from `from` on.
    pub rows: Vec<Row>,
    /// The widest row's column count, over all rows up to the last one sent.
    pub max_cols: usize,
    /// Older commits exist below the last row sent.
    pub truncated: bool,
}

#[cfg(test)]
pub fn load(ctx: &RepoCtx, limit: usize) -> Result<Graph, String> {
    load_with(ctx, limit, &Options::default())
}

/// One commit from the log, before layout.
#[derive(Serialize, Deserialize, Clone)]
struct Commit {
    /// The full hash.
    hash: String,
    /// Parent hashes.
    parents: Vec<String>,
    /// The author's name.
    author: String,
    /// The author's email.
    email: String,
    /// Author date, unix seconds.
    time: i64,
    /// The subject line.
    subject: String,
    /// The message has more than its subject line.
    has_body: bool,
    /// Set for a stash.
    stash: Option<StashRow>,
    /// Set for another worktree's changes; never part of a walk.
    #[serde(skip)]
    worktree: Option<WorktreeRow>,
}

/// For each folded merge, the commits that came in only through its other parents, as indexes
/// into `commits` (topological order). A commit that something still shown needs (a branch built
/// on it, another merge) stays shown.
fn fold(commits: &[Commit], folded: &HashSet<String>) -> HashMap<usize, Vec<usize>> {
    let index: HashMap<&str, usize> = commits
        .iter()
        .enumerate()
        .map(|(i, c)| (c.hash.as_str(), i))
        .collect();
    // Ancestors of `from` within the loaded commits.
    let ancestors = |from: &[&str]| {
        let mut seen = vec![false; commits.len()];
        let mut stack: Vec<usize> = from.iter().filter_map(|h| index.get(h).copied()).collect();
        while let Some(i) = stack.pop() {
            if std::mem::replace(&mut seen[i], true) {
                continue;
            }
            stack.extend(
                commits[i]
                    .parents
                    .iter()
                    .filter_map(|p| index.get(p.as_str()).copied()),
            );
        }
        seen
    };
    // Which folded merge hides each commit (the first, from the top).
    let mut hidden_by: Vec<Option<usize>> = vec![None; commits.len()];
    for (m, c) in commits.iter().enumerate() {
        if c.parents.len() < 2 || !folded.contains(&c.hash) || hidden_by[m].is_some() {
            continue;
        }
        let base = ancestors(&[c.parents[0].as_str()]);
        let others: Vec<&str> = c.parents[1..].iter().map(String::as_str).collect();
        for (i, inside) in ancestors(&others).into_iter().enumerate() {
            if inside && !base[i] && hidden_by[i].is_none() {
                hidden_by[i] = Some(m);
            }
        }
    }
    // Topological order: a shown commit's parents come after it, so one pass finds every hidden
    // commit that a shown one still needs.
    for i in 0..commits.len() {
        if hidden_by[i].is_some() {
            continue;
        }
        let own_fold = folded.contains(&commits[i].hash);
        for (n, p) in commits[i].parents.iter().enumerate() {
            if own_fold && n > 0 {
                continue;
            }
            if let Some(&j) = index.get(p.as_str()) {
                hidden_by[j] = None;
            }
        }
    }
    let mut out: HashMap<usize, Vec<usize>> = HashMap::new();
    for (i, m) in hidden_by.into_iter().enumerate() {
        if let Some(m) = m {
            out.entry(m).or_default().push(i);
        }
    }
    out
}

/// Stashes with their base commit, newest first, from `stash list` output in
/// [`snapshot`]'s format.
fn stash_commits(out: &str) -> Vec<(Commit, String)> {
    out.lines()
        .filter_map(|line| {
            let f: Vec<&str> = line.split('\x1f').collect();
            if f.len() < 5 {
                return None;
            }
            let base = f[1].split_whitespace().next()?.to_string();
            // "On main: message" or "WIP on main: abc1234 subject"
            let (branch, message) = match f[4].split_once(": ") {
                Some((head, rest)) => (
                    head.strip_prefix("WIP on ")
                        .or_else(|| head.strip_prefix("On "))
                        .map(str::to_string),
                    rest.to_string(),
                ),
                None => (None, f[4].to_string()),
            };
            let commit = Commit {
                hash: f[0].to_string(),
                parents: vec![base.clone()],
                author: String::new(),
                email: String::new(),
                time: f[2].parse().unwrap_or(0),
                subject: message,
                has_body: false,
                stash: Some(StashRow {
                    name: f[3].to_string(),
                    branch,
                }),
                worktree: None,
            };
            Some((commit, base))
        })
        .collect()
}

/// Other worktrees' changes with the commit each has checked out. Their time is 0, so
/// [`insert_above`] puts them right above it.
fn worktree_commits(rows: &[WorktreeRow]) -> impl Iterator<Item = (Commit, String)> + '_ {
    rows.iter().map(|w| {
        let commit = Commit {
            hash: format!("{WORKTREE_PREFIX}{}", w.path),
            parents: vec![w.head.clone()],
            author: String::new(),
            email: String::new(),
            time: 0,
            subject: w.name.clone(),
            has_body: false,
            stash: None,
            worktree: Some(w.clone()),
        };
        (commit, w.head.clone())
    })
}

/// Put each stash (or other worktree) above its base commit in `batch`, by date among the rows above it, but never
/// above `batch`'s first row: the rows before it were sent already. Stashes whose base is not
/// loaded yet are given back; those whose base was laid out in an earlier batch are left out.
fn insert_above(
    batch: &mut Vec<Commit>,
    stashes: Vec<(Commit, String)>,
    folded_into: &HashMap<&str, &str>,
    loaded: &HashSet<&str>,
) -> Vec<(Commit, String)> {
    let mut waiting = Vec::new();
    for (mut stash, base) in stashes {
        let shown = folded_into
            .get(base.as_str())
            .map_or_else(|| base.clone(), |m| m.to_string());
        let Some(b) = batch.iter().position(|c| c.hash == shown) else {
            if !loaded.contains(base.as_str()) {
                waiting.push((stash, base));
            }
            continue;
        };
        stash.parents = vec![shown];
        let mut at = b;
        while at > 0 && batch[at - 1].time < stash.time && batch[at - 1].hash != WORK_TREE {
            at -= 1;
        }
        batch.insert(at, stash);
    }
    waiting
}

/// The `git log` format of a walk: one record per commit, fields split by `\x1f`.
const LOG_FORMAT: &str = "--format=%H%x1f%P%x1f%an%x1f%ae%x1f%at%x1f%s%x1f%b%x1e";

/// One repository's history walk, kept between requests (M24 step 2): the next page asks git
/// only for the commits after the loaded ones, and a refresh that moved no ref asks git for no
/// commits at all. Its first [`PAGE`] commits are in `cache.db` too, so a repository's graph is
/// there when it opens.
#[derive(Serialize, Deserialize, Default)]
struct Walk {
    /// Fingerprint of the refs, HEAD, the default branch and the scope the walk started from.
    tips: u64,
    /// The commits it started from, when it does not show every branch ([`Scope`]).
    #[serde(skip)]
    from: Option<Vec<String>>,
    /// HEAD resolves to a commit; it is walked besides branches and remotes.
    has_head: bool,
    /// Commits where a shallow clone's history stops.
    shallow: HashSet<String>,
    /// Tags that neither HEAD nor the default branch contains; walked besides branches, remotes
    /// and HEAD. Tags they contain add nothing, and walking them from their old commits made
    /// `--topo-order` look at the whole history (3.6 s on the Linux kernel instead of 44 ms).
    tags: Vec<String>,
    /// Commits in topological order, newest first.
    commits: Vec<Commit>,
    /// The walk reached the root commits.
    done: bool,
    /// Rows laid out from `commits`, for one set of options.
    #[serde(skip)]
    laid: Option<Laid>,
}

/// Rows laid out from a walk's commits, carried on as more commits load.
struct Laid {
    /// [`Page::key`], as a number.
    key: u64,
    /// The rows so far.
    rows: Vec<Row>,
    /// The lane state after the last row: the next commits carry on from it.
    layout: Layout,
    /// The index into the walk's commits of the next commit to lay out.
    next: usize,
    /// The uncommitted-changes row's parent (HEAD), until the row is laid out.
    work_tree: Option<String>,
    /// Labels by commit, taken as their commits are laid out.
    labels: HashMap<String, Vec<RefLabel>>,
    /// Stashes and other worktrees whose base is not loaded yet, with that base.
    stashes: Vec<(Commit, String)>,
}

/// What a request reads from the repository before it decides whether the cached walk holds.
#[derive(Serialize, Deserialize)]
pub struct Snapshot {
    /// `for-each-ref` output for labels and the fingerprint.
    refs: String,
    /// The commit HEAD points at.
    head: Option<String>,
    /// HEAD is detached.
    detached: bool,
    /// The default branch's tip, which keeps column 0.
    trunk: Option<String>,
    /// What "Only this branch" shows, as full ref names ([`Near`]).
    near: Vec<String>,
    /// `stash list` output.
    stashes: String,
    /// Uncommitted changes, or an operation in progress: the graph gets a row above HEAD.
    dirty: bool,
    /// `.git/shallow`: the commits where a shallow clone's history stops.
    shallow: String,
}

/// The cached walks by repository and whether it is one with a [`Scope`], with when each was last
/// asked for. The two are kept apart, so that a look at the repository, which follows every
/// branch, does not throw away the walk on screen.
type Walks = HashMap<(PathBuf, bool), (Instant, Arc<Mutex<Walk>>)>;

/// What the graph remembers while the app runs.
#[derive(Default)]
struct Remembered {
    /// The walks, so scrolling and refreshing read only what is new.
    walks: Mutex<Walks>,
    /// Repositories whose commit-graph file was brought up to date in this session.
    kept: Mutex<HashSet<PathBuf>>,
}

/// The graph for the window. Its saved answer is what the rows are laid out from; the commits are
/// saved beside it, and the rows are laid out for each request (see [`answer`]).
pub const GRAPH: Read<Snapshot> = Read {
    domain: "graph",
    basis: branches::basis,
    ask: look,
};

/// Read the snapshot and bring the walk up to it.
fn look(ctx: &RepoCtx, same: Option<Snapshot>) -> Result<Snapshot, String> {
    let walk = walk_of(ctx, false);
    let mut walk = lock(&walk);
    let snap = snapshot(ctx, same);
    walk.follow(ctx, &snap, None, PAGE)?;
    Ok(snap)
}

impl Snapshot {
    /// The repository has no commit.
    fn is_empty(&self) -> bool {
        let branch = |l: &str| l.contains("\x1frefs/heads/") || l.contains("\x1frefs/remotes/");
        self.head.is_none() && !self.refs.lines().any(branch)
    }

    /// [`Walk::tips`] of a walk from here.
    fn tips(&self, scope: Option<&Scope>) -> u64 {
        let all = fingerprint((
            &self.refs,
            &self.head,
            self.detached,
            &self.trunk,
            &self.shallow,
        ));
        match scope {
            Some(scope) => fingerprint((all, scope.fingerprint())),
            None => all,
        }
    }
}

impl Walk {
    /// Whether the walk started from the refs of `snap`; one in `cache.db` that did is taken.
    fn holds(&mut self, ctx: &RepoCtx, snap: &Snapshot, scope: Option<&Scope>) -> bool {
        let tips = snap.tips(scope);
        if self.tips == tips && !self.commits.is_empty() || snap.is_empty() {
            return true;
        }
        if scope.is_some() {
            return false;
        }
        match saved_walk::load(ctx, tips) {
            Some(saved) => {
                *self = saved;
                true
            }
            None => false,
        }
    }

    /// Start again from the refs of `snap` (those in `scope`) unless the walk started there,
    /// loading `want` commits.
    fn follow(
        &mut self,
        ctx: &RepoCtx,
        snap: &Snapshot,
        scope: Option<&Scope>,
        want: usize,
    ) -> Result<(), String> {
        if self.holds(ctx, snap, scope) {
            return Ok(());
        }
        *self = Walk {
            tips: snap.tips(scope),
            from: scope.map(|s| s.from.clone()),
            has_head: snap.head.is_some(),
            shallow: snap.shallow.lines().map(|l| l.trim().to_string()).collect(),
            ..Walk::default()
        };
        keep_commit_graph(ctx);
        if scope.is_some_and(|s| s.only) {
            return fetch(ctx, self, want.max(FETCH)).inspect_err(|_| self.commits.clear());
        }
        let left_out: &[String] = scope.map_or(&[], |s| &s.left_out);
        // Usually every tag is on a branch: walk the first page meanwhile, and walk again
        // only when some tag is not.
        let (first, tags) = std::thread::scope(|s| {
            let tags = s.spawn(|| {
                tags_outside(ctx, snap.head.as_deref(), snap.trunk.as_deref(), left_out)
            });
            let first = fetch(ctx, self, want.max(FETCH));
            let tags = tags
                .join()
                .unwrap_or_else(|_| Err("listing tags failed".into()));
            (first, tags)
        });
        let tags = tags.inspect_err(|_| self.commits.clear())?;
        if tags.is_empty() {
            first?;
        } else {
            self.tags = tags;
            self.commits.clear();
            self.done = false;
            fetch(ctx, self, want.max(FETCH))?;
        }
        if scope.is_none() {
            saved_walk::save(ctx, self);
        }
        Ok(())
    }
}

fn lock<T>(m: &Mutex<T>) -> std::sync::MutexGuard<'_, T> {
    m.lock().unwrap_or_else(|e| e.into_inner())
}

/// Drop the cached walks of the repository, so the next request walks from scratch.
pub fn forget(ctx: &RepoCtx) {
    saved_walk::forget(ctx);
    if let Ok(mut w) = ctx.shared::<Remembered>().walks.lock() {
        w.retain(|(path, _), _| path != ctx.path());
    }
}

/// The walk of the repository, the one with a scope or the one without, creating it; the least recently used walk goes when too many are kept.
fn walk_of(ctx: &RepoCtx, scoped: bool) -> Arc<Mutex<Walk>> {
    let key = (ctx.path().to_path_buf(), scoped);
    let remembered = ctx.shared::<Remembered>();
    let mut map = remembered.walks.lock().unwrap_or_else(|e| e.into_inner());
    if !map.contains_key(&key) && map.len() >= CACHED_WALKS {
        if let Some(oldest) = map.iter().min_by_key(|(_, (t, _))| *t).map(|(k, _)| k.clone()) {
            map.remove(&oldest);
        }
    }
    let entry = map.entry(key).or_insert_with(|| {
        (
            Instant::now(),
            Arc::default(),
        )
    });
    entry.0 = Instant::now();
    entry.1.clone()
}

/// A hash of `value` (a tuple of parts), for keys.
fn fingerprint(value: impl Hash) -> u64 {
    let mut h = DefaultHasher::new();
    value.hash(&mut h);
    h.finish()
}

/// Uncommitted changes, or an operation in progress.
fn is_dirty(ctx: &RepoCtx) -> bool {
    ctx.try_run(&["status", "--porcelain", "--untracked-files=normal"])
        .is_some_and(|s| !s.trim().is_empty())
        || crate::core::repo_state::kind_in_progress(ctx).is_ok_and(|k| k != "none")
}

/// Read the refs, HEAD and the rest a request needs. The work-tree check (`git status`, the
/// slowest read in a big work tree) runs on its own thread meanwhile. `same` is an earlier
/// snapshot of the same refs, whose work tree alone is looked at again.
fn snapshot(ctx: &RepoCtx, same: Option<Snapshot>) -> Snapshot {
    if let Some(same) = same {
        return Snapshot {
            dirty: is_dirty(ctx),
            ..same
        };
    }
    std::thread::scope(|s| {
        let dirty = s.spawn(|| is_dirty(ctx));
        let stashes = s.spawn(|| {
            ctx.try_run(
                &["stash", "list", "--format=%H%x1f%P%x1f%ct%x1f%gd%x1f%gs"],
            )
            .unwrap_or_default()
        });
        let near = s.spawn(|| {
            let near = Near::of(ctx);
            let trunk = near.default.as_deref().or(near.default_remote.as_deref());
            (trunk.and_then(|t| ctx.commit_of(t)), near.refs())
        });
        let refs = ctx.try_run(
            &[
                "for-each-ref",
                "--format=%(objectname)%1f%(*objectname)%1f%(refname)%1f%(refname:short)%1f%(HEAD)%1f%(symref)",
                "refs/heads",
                "refs/remotes",
                "refs/tags",
                // Heads of pull requests fetched to show or check out (forge::requests).
                "refs/pull",
            ],
        )
        .unwrap_or_default();
        let head = ctx.rev("HEAD");
        let detached = head.is_some()
            && ctx.try_run(&["symbolic-ref", "--quiet", "HEAD"]).is_none();
        let shallow = ctx.try_run(&["rev-parse", "--git-path", "shallow"])
            .and_then(|p| {
                let p = PathBuf::from(p.trim());
                std::fs::read_to_string(if p.is_absolute() { p } else { ctx.path().join(p) }).ok()
            })
            .unwrap_or_default();
        let (trunk, near) = near.join().unwrap_or_default();
        Snapshot {
            refs,
            head,
            detached,
            trunk,
            near,
            stashes: stashes.join().unwrap_or_default(),
            dirty: dirty.join().unwrap_or(false),
            shallow,
        }
    })
}

/// Peeled commits of the tags that neither HEAD, the default branch nor a hidden branch
/// (`left_out`) contains.
fn tags_outside(
    ctx: &RepoCtx,
    head: Option<&str>,
    trunk: Option<&str>,
    left_out: &[String],
) -> Result<Vec<String>, String> {
    let mut args = vec![
        "for-each-ref".to_string(),
        "--format=%(objecttype)%1f%(objectname)%1f%(*objecttype)%1f%(*objectname)".to_string(),
    ];
    let left_out = left_out.iter().map(String::as_str);
    for tip in [head, trunk].into_iter().flatten().chain(left_out) {
        args.push(format!("--no-merged={tip}"));
    }
    args.push("refs/tags".into());
    let args: Vec<&str> = args.iter().map(String::as_str).collect();
    let out = ctx.run(&args)?;
    let mut tags: Vec<String> = out
        .lines()
        .filter_map(|l| {
            let f: Vec<&str> = l.split('\x1f').collect();
            match f.as_slice() {
                ["commit", hash, ..] => Some(hash.to_string()),
                ["tag", _, "commit", hash] => Some(hash.to_string()),
                // A tag of a tag (rare): peel it all the way; nothing when it ends at no commit.
                ["tag", _, "tag", hash] => ctx.commit_of(hash),
                // Tags of trees or blobs are not history.
                _ => None,
            }
        })
        .collect();
    tags.sort();
    tags.dedup();
    Ok(tags)
}

/// Load the next `count` commits of the walk.
fn fetch(ctx: &RepoCtx, walk: &mut Walk, count: usize) -> Result<(), String> {
    let skip = format!("--skip={}", walk.commits.len());
    let n = format!("-n{count}");
    let mut args = vec![
        "log",
        "--topo-order",
        &skip,
        &n,
        LOG_FORMAT,
    ];
    let mut input = String::new();
    if let Some(from) = &walk.from {
        if from.is_empty() && walk.tags.is_empty() {
            walk.done = true;
            return Ok(());
        }
        input = from.join("\n");
        input.push('\n');
    } else {
        // Heads of pull requests fetched to show or check out (forge::requests).
        args.extend(["--branches", "--remotes", "--glob=refs/pull/*"]);
        if walk.has_head {
            args.push("HEAD");
        }
    }
    args.push("--stdin");
    input.push_str(&walk.tags.join("\n"));
    input.push('\n');
    let out = ctx.run_with_input(&args, input.as_bytes())?;
    let before = walk.commits.len();
    walk.commits.extend(git::records(&out, '\x1e').filter_map(|rec| {
        let f: Vec<&str> = rec.splitn(7, '\x1f').collect();
        (f.len() == 7).then(|| Commit {
            hash: f[0].to_string(),
            parents: f[1].split_whitespace().map(str::to_string).collect(),
            author: f[2].to_string(),
            email: f[3].to_string(),
            time: f[4].parse().unwrap_or(0),
            subject: f[5].trim_end().to_string(),
            has_body: !f[6].trim().is_empty(),
            stash: None,
            worktree: None,
        })
    }));
    if walk.commits.len() - before < count {
        walk.done = true;
    }
    Ok(())
}

/// Lay out the walk's commits that `laid` has not laid out yet, folding the merges in
/// `opts.folded`.
///
/// What earlier rows show never changes when older commits load: in topological order every
/// descendant of a commit comes before it, so whether a loaded commit is folded away is decided
/// once it is loaded. Two things are only as complete as the loaded commits: a folded merge's
/// count of hidden commits, and the greyed labels it takes from them.
fn lay(commits: &[Commit], laid: &mut Laid, opts: &Options, shallow: &HashSet<String>) {
    if laid.next >= commits.len() {
        return;
    }
    let hidden = if opts.folded.is_empty() {
        HashMap::new()
    } else {
        fold(commits, &opts.folded)
    };
    let mut dropped: HashSet<usize> = HashSet::new();
    let mut folded_count: HashMap<&str, usize> = HashMap::new();
    // A hidden commit -> the merge that folds it, so a stash made on it sits above the merge.
    let mut folded_into: HashMap<&str, &str> = HashMap::new();
    for (&m, inside) in &hidden {
        folded_count.insert(&commits[m].hash, inside.len());
        let mut moved = Vec::new();
        for &i in inside {
            dropped.insert(i);
            folded_into.insert(&commits[i].hash, &commits[m].hash);
            // Labels of newly hidden commits go onto the merge, greyed, if it is not laid out yet.
            if i >= laid.next {
                if let Some(labels) = laid.labels.remove(&commits[i].hash) {
                    if m >= laid.next {
                        moved.extend(labels.into_iter().map(|mut l| {
                            l.folded = true;
                            l
                        }));
                    }
                }
            }
        }
        if !moved.is_empty() {
            laid.labels
                .entry(commits[m].hash.clone())
                .or_default()
                .extend(moved);
        }
    }

    let mut batch: Vec<Commit> = Vec::with_capacity(commits.len() - laid.next + 1);
    // Uncommitted changes (or a rebase or merge in progress) as a row above HEAD, laid out like
    // a child commit so it gets HEAD's lane.
    if let Some(head) = laid.work_tree.take() {
        batch.push(Commit {
            hash: WORK_TREE.into(),
            parents: vec![head],
            author: String::new(),
            email: String::new(),
            time: crate::core::repo_state::now(),
            subject: "Uncommitted changes".into(),
            has_body: false,
            stash: None,
            worktree: None,
        });
    }
    batch.extend(
        (laid.next..commits.len())
            .filter(|i| !dropped.contains(i))
            .map(|i| commits[i].clone()),
    );
    if !laid.stashes.is_empty() {
        let loaded: HashSet<&str> = commits.iter().map(|c| c.hash.as_str()).collect();
        let stashes = std::mem::take(&mut laid.stashes);
        laid.stashes = insert_above(&mut batch, stashes, &folded_into, &loaded);
    }

    for c in batch {
        let folded = folded_count.get(c.hash.as_str()).copied();
        // A folded merge is laid out with its first parent only, so the folded lane closes up.
        let layout_parents = if folded.is_some() {
            &c.parents[..1]
        } else {
            &c.parents[..]
        };
        let p = laid
            .layout
            .place_row(&c.hash, layout_parents, c.stash.is_some() || c.worktree.is_some());
        laid.rows.push(Row {
            shallow: shallow.contains(&c.hash),
            refs: laid.labels.remove(&c.hash).unwrap_or_default(),
            hash: c.hash,
            parents: c.parents,
            author: c.author,
            email: c.email,
            time: c.time,
            subject: c.subject,
            has_body: c.has_body,
            col: p.col,
            top: p.top,
            bottom: p.bottom,
            dotted_top: p.dotted_top,
            dotted_bottom: p.dotted_bottom,
            folded,
            stash: c.stash,
            worktree: c.worktree,
        });
    }
    laid.next = commits.len();
}

/// How many columns a row needs.
fn width(r: &Row) -> usize {
    r.top
        .iter()
        .chain(r.bottom.iter())
        .flat_map(|s| s.iter())
        .max()
        .map_or(1, |m| m + 1)
        .max(r.col + 1)
}

/// Rows of every branch's history (and stashes, if asked), laid out in lanes, folding the merges
/// in `opts.folded`; see [`Request`] and [`Page`]. Commits are walked a page at a time and kept
/// per repository, so the next page and a refresh that moved no ref ask git for no commit it
/// already gave. A repository without commits gives no rows.
pub fn page(ctx: &RepoCtx, req: &Request, opts: &Options) -> Result<Page, String> {
    // The snapshot is taken under the walk's lock, so a request that read the refs earlier can
    // never put its older walk back over a newer one.
    let scoped = opts.only || !opts.hidden.is_empty();
    let walk = walk_of(ctx, scoped);
    let mut walk = lock(&walk);
    let snap = snapshot(ctx, None);
    let scope = Scope::of(&snap, opts);
    walk.follow(ctx, &snap, scope.as_ref(), req.want)?;
    page_of(ctx, &mut walk, &snap, scope.as_ref(), req, opts, true)
}

/// [`page`] for the window; `since` says which saved answer will do (see
/// [`crate::core::saved`]). A stale page has only commits that are saved and asks git nothing.
pub fn answer(
    ctx: &RepoCtx,
    req: &Request,
    opts: &Options,
    since: Option<u64>,
) -> Result<Answer<Page>, String> {
    let mut found = match GRAPH.saved(ctx, since) {
        Some(saved) => saved,
        None => GRAPH.now(ctx)?,
    };
    // Another request may bring the walk to newer refs before this one has its lock: then the
    // snapshot is out of date too.
    for _ in 0..3 {
        let scope = Scope::of(&found.value, opts);
        let scope = scope.as_ref();
        let walk = walk_of(ctx, scope.is_some());
        let mut walk = lock(&walk);
        // A walk with a scope starts from the snapshot's commits, so refs that moved since do not
        // matter. It fails only when one of those commits is gone: then git is asked again.
        let ready = match scope {
            None => walk.holds(ctx, &found.value, None),
            Some(_) => walk.follow(ctx, &found.value, scope, req.want).is_ok(),
        };
        if ready {
            let page = page_of(ctx, &mut walk, &found.value, scope, req, opts, !found.stale)?;
            return Ok(found.with(page));
        }
        drop(walk);
        found = GRAPH.now(ctx)?;
    }
    // The refs keep moving: read them and lay them out under one lock.
    Ok(found.with(page(ctx, req, opts)?))
}

/// The page of `walk`, which started from the refs of `snap`. Loads more commits when the
/// request needs them and it `may_load`.
fn page_of(
    ctx: &RepoCtx,
    walk: &mut Walk,
    snap: &Snapshot,
    scope: Option<&Scope>,
    req: &Request,
    opts: &Options,
    may_load: bool,
) -> Result<Page, String> {
    if snap.is_empty() {
        *walk = Walk::default();
        return Ok(Page {
            key: String::new(),
            from: 0,
            rows: Vec::new(),
            max_cols: 0,
            truncated: false,
        });
    }

    let mut folded: Vec<&String> = opts.folded.iter().collect();
    folded.sort();
    let stashes = if opts.stashes { &snap.stashes } else { "" };
    let key = fingerprint((
        walk.tips,
        &folded,
        opts.stashes,
        stashes,
        snap.dirty,
        &opts.worktrees,
    ));
    if walk.laid.as_ref().is_none_or(|l| l.key != key) {
        let detached = snap.head.as_deref().filter(|_| snap.detached);
        walk.laid = Some(Laid {
            key,
            rows: Vec::new(),
            // Column 0 is not kept for a default branch that does not show.
            layout: Layout::with_trunk(
                snap.trunk
                    .clone()
                    .filter(|t| scope.is_none_or(|s| s.from.contains(t))),
            ),
            next: 0,
            work_tree: snap.head.clone().filter(|_| snap.dirty),
            labels: ref_labels(&snap.refs, detached, scope),
            stashes: stash_commits(stashes)
                .into_iter()
                .chain(worktree_commits(&opts.worktrees))
                .collect(),
        });
    }
    let key_text = format!("{key:016x}");
    let from = match &req.have {
        Some((k, n)) if *k == key_text => (*n).min(walk.laid.as_ref().map_or(0, |l| l.rows.len())),
        _ => 0,
    };

    let until: HashSet<&str> = req.until.iter().map(String::as_str).collect();
    let mut end = req.want.max(from).max(1);
    let mut found = until.is_empty();
    if !found && may_load && let Some(from) = &walk.from {
        // A commit that only hidden branches have: do not load the whole history looking for it.
        let known = walk.commits.iter().any(|c| until.contains(c.hash.as_str()));
        found = !known && !any_reachable(ctx, &until, from.iter().chain(&walk.tags));
    }
    loop {
        let Walk {
            commits,
            laid,
            done,
            shallow,
            ..
        } = walk;
        let laid = laid.as_mut().expect("laid out above");
        ctx.compute(|| lay(commits, laid, opts, shallow));
        if !found {
            if let Some(i) = laid.rows.iter().position(|r| until.contains(r.hash.as_str())) {
                found = true;
                end = end.max(i + 1 + AFTER_FOUND);
            } else if commits.iter().any(|c| until.contains(c.hash.as_str())) {
                // Loaded but not a row: a folded merge hides it. Loading on would not show it.
                found = true;
            }
        }
        if *done || !may_load || (found && laid.rows.len() >= end) {
            break;
        }
        let missing = if found { end - laid.rows.len() } else { FETCH };
        fetch(ctx, walk, missing.max(FETCH))?;
    }

    let done = walk.done;
    let laid = walk.laid.as_ref().expect("laid out above");
    let end = end.min(laid.rows.len()).max(from);
    Ok(Page {
        key: key_text,
        from,
        rows: laid.rows[from..end].to_vec(),
        max_cols: laid.rows[..end].iter().map(width).max().unwrap_or(0),
        truncated: end < laid.rows.len() || !done,
    })
}

/// The commits that the graph on screen starts from; `None` when it shows every branch. For
/// searching what it shows.
pub fn shown_from(ctx: &RepoCtx, opts: &Options) -> Option<Vec<String>> {
    if !opts.only && opts.hidden.is_empty() {
        return None;
    }
    let snap = GRAPH.answer(ctx, Some(0)).ok()?.value;
    Scope::of(&snap, opts).map(|s| s.from)
}

/// Whether one of the commits `wanted` is in the history of `tips`.
fn any_reachable<'a>(
    ctx: &RepoCtx,
    wanted: &HashSet<&str>,
    tips: impl Iterator<Item = &'a String>,
) -> bool {
    let mut input: String = wanted.iter().map(|h| format!("{h}\n")).collect();
    input.extend(tips.map(|t| format!("^{t}\n")));
    // What is listed is outside. A commit that does not exist fails, and is not reachable.
    let Ok(outside) = ctx.run_with_input(&["rev-list", "--stdin"], input.as_bytes()) else {
        return false;
    };
    let outside: HashSet<&str> = outside.lines().map(str::trim).collect();
    wanted.iter().any(|h| !outside.contains(h))
}

/// [`page`] from scratch: up to `limit` rows, as one graph.
pub fn load_with(ctx: &RepoCtx, limit: usize, opts: &Options) -> Result<Graph, String> {
    let p = page(
        ctx,
        &Request {
            have: None,
            want: limit,
            until: Vec::new(),
        },
        opts,
    )?;
    Ok(Graph {
        rows: p.rows,
        max_cols: p.max_cols,
        truncated: p.truncated,
    })
}

/// Bring the repository's commit-graph file up to date, once per session, in the background.
///
/// Git reads commits from that file instead of unpacking them, and uses its generation numbers
/// to stop walks early: with it, `git log --topo-order` gives its first page without walking the
/// whole history, and the sidebar's `--merged` checks stop at the branch tips. Measured on the
/// Linux kernel: the sidebar's branch list took 32 s without it and 69 ms with it. `git gc`
/// writes it, but a fresh clone has none, and the app's background fetches start no
/// maintenance. `--split` adds only the commits the file lacks. Skipped in shallow clones and
/// where `core.commitGraph` is off.
fn keep_commit_graph(ctx: &RepoCtx) {
    if cfg!(test) {
        return;
    }
    let remembered = ctx.shared::<Remembered>();
    let mut kept = remembered.kept.lock().unwrap_or_else(|e| e.into_inner());
    if !kept.insert(ctx.path().to_path_buf()) {
        return;
    }
    let ctx = ctx.clone();
    std::thread::spawn(move || {
        let shallow = ctx.try_run(&["rev-parse", "--is-shallow-repository"])
            .is_some_and(|s| s.trim() == "true");
        let off = ctx.try_run(&["config", "--get", "--bool", "core.commitGraph"])
            .is_some_and(|s| s.trim() == "false");
        if shallow || off {
            return;
        }
        if let Err(e) = ctx.run(
            &["commit-graph", "write", "--reachable", "--split", "--no-progress"],
        ) {
            // Another git may hold the lock: the next new walk tries again.
            log::warn!("could not update the commit-graph file: {e}");
            if let Ok(mut kept) = ctx.shared::<Remembered>().kept.lock() {
                kept.remove(ctx.path());
            }
        }
    });
}

/// A file changed by a commit.
#[derive(Serialize, Debug)]
#[serde(rename_all = "camelCase")]
pub struct FileChange {
    /// Single letter: A, M, D, R, C, T.
    pub status: String,
    /// The path after the change.
    pub path: String,
    /// The path before a rename or copy.
    pub old_path: Option<String>,
    /// Lines added and deleted; None when they could not be counted.
    pub lines: Option<crate::services::history::numstat::LineCount>,
}

/// What the commit panel shows about one commit.
#[derive(Serialize, Debug)]
#[serde(rename_all = "camelCase")]
pub struct CommitDetail {
    /// The full hash.
    pub hash: String,
    /// Parent hashes.
    pub parents: Vec<String>,
    /// The author's name.
    pub author: String,
    /// The author's email.
    pub email: String,
    /// Author date, unix seconds.
    pub time: i64,
    /// The committer's name.
    pub committer: String,
    /// Commit date, unix seconds.
    pub commit_time: i64,
    /// The full message.
    pub message: String,
    /// The files it changed, against its first parent.
    pub files: Vec<FileChange>,
    /// Versions of files a partial clone has not downloaded: without them there are no line
    /// counts and no renames.
    pub missing: usize,
}

/// Parse `git diff --name-status -z` output.
fn parse_name_status(out: &str) -> Vec<FileChange> {
    let mut parts = out.split('\0').filter(|s| !s.is_empty());
    let mut files = Vec::new();
    while let Some(status) = parts.next() {
        let letter = status.chars().next().unwrap_or('M').to_string();
        if letter == "R" || letter == "C" {
            let old = parts.next().unwrap_or_default().to_string();
            let new = parts.next().unwrap_or_default().to_string();
            files.push(FileChange {
                status: letter,
                path: new,
                old_path: Some(old),
                lines: None,
            });
        } else if let Some(path) = parts.next() {
            files.push(FileChange {
                status: letter,
                path: path.to_string(),
                old_path: None,
                lines: None,
            });
        }
    }
    files
}

/// Whether `hash` is one of the repository's stashes.
pub fn is_stash(ctx: &RepoCtx, hash: &str) -> bool {
    ctx.try_run(&["stash", "list", "--format=%H"])
        .is_some_and(|out| out.lines().any(|l| l.trim() == hash))
}

/// The commit panel's view of a commit: message, people, dates and changed files with line
/// counts.
pub fn detail(ctx: &RepoCtx, hash: &str) -> Result<CommitDetail, String> {
    if ctx.is_downloading() {
        missing::ensure(ctx, missing::Of::Commits(&[hash.to_string()]))?;
    }
    let out = ctx.run(
        &[
            "show",
            "-s",
            "--format=%H%x1f%P%x1f%an%x1f%ae%x1f%at%x1f%cn%x1f%ct%x1f%B",
            hash,
        ],
    )?;
    let f: Vec<&str> = out.splitn(8, '\x1f').collect();
    if f.len() < 8 {
        return Err(format!("Unexpected output for commit {hash}"));
    }
    let parents: Vec<String> = f[1].split_whitespace().map(str::to_string).collect();
    // Files are listed against the first parent, so a merge commit shows what it brought in.
    // `renames` is `-M`, or `--no-renames` where finding renames needs contents that a partial
    // clone has not downloaded.
    let list_with = |what: &str, renames: &str| match parents.first() {
        None => ctx.run(
            &[
                "diff-tree",
                "--root",
                "-r",
                renames,
                what,
                "--no-commit-id",
                "-z",
                hash,
            ],
        ),
        Some(p) => ctx.run(&["diff", renames, what, "-z", p, hash]),
    };
    let mut renames = "-M";
    let files_out = match list_with("--name-status", renames) {
        Err(e) if git::not_downloaded(&e) => {
            renames = "--no-renames";
            list_with("--name-status", renames)?
        }
        other => other?,
    };
    let list = |what: &str| list_with(what, renames);
    let counted = list("--numstat");
    let missing = match &counted {
        Err(e) if git::not_downloaded(e) => missing::count(ctx, hash),
        _ => 0,
    };
    let counts = crate::services::history::numstat::parse(&counted.unwrap_or_default());
    let mut files = parse_name_status(&files_out);
    for f in &mut files {
        f.lines = counts.get(&f.path).copied();
    }
    // A stash's untracked files are in its third parent: they are added files.
    if parents.len() == 3 && is_stash(ctx, hash) {
        let list = |what: &str| {
            ctx.run(
                &[
                    "diff-tree",
                    "--root",
                    "-r",
                    what,
                    "--no-commit-id",
                    "-z",
                    &parents[2],
                ],
            )
        };
        let counts = crate::services::history::numstat::parse(&list("--numstat").unwrap_or_default());
        for mut f in parse_name_status(&list("--name-status").unwrap_or_default()) {
            f.lines = counts.get(&f.path).copied();
            files.push(f);
        }
    }
    Ok(CommitDetail {
        hash: f[0].to_string(),
        parents,
        author: f[2].to_string(),
        email: f[3].to_string(),
        time: f[4].parse().unwrap_or(0),
        committer: f[5].to_string(),
        commit_time: f[6].parse().unwrap_or(0),
        message: f[7].trim_end().to_string(),
        files,
        missing,
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    fn p(list: &[&str]) -> Vec<String> {
        list.iter().map(|s| s.to_string()).collect()
    }

    #[test]
    fn linear_history_stays_in_column_zero() {
        let mut l = Layout::new();
        let a = l.place("c", &p(&["b"]));
        let b = l.place("b", &p(&["a"]));
        let c = l.place("a", &[]);
        assert_eq!((a.col, b.col, c.col), (0, 0, 0));
        assert_eq!(a.top, Vec::<[usize; 2]>::new());
        assert_eq!(b.top, vec![[0, 0]]);
        assert_eq!(c.bottom, Vec::<[usize; 2]>::new());
    }

    #[test]
    fn merge_opens_and_closes_a_lane() {
        // m = merge(a2, f1); f1 -> a1; a2 -> a1
        let mut l = Layout::new();
        let m = l.place("m", &p(&["a2", "f1"]));
        assert_eq!(m.col, 0);
        assert_eq!(m.bottom, vec![[0, 0], [0, 1]]);
        let a2 = l.place("a2", &p(&["a1"]));
        assert_eq!(a2.col, 0);
        assert_eq!(a2.top, vec![[0, 0], [1, 1]]);
        let f1 = l.place("f1", &p(&["a1"]));
        assert_eq!(f1.col, 1);
        assert_eq!(f1.bottom, vec![[0, 0], [1, 1]]);
        let a1 = l.place("a1", &[]);
        assert_eq!(a1.col, 0);
        assert_eq!(a1.top, vec![[0, 0], [1, 0]]);
    }

    #[test]
    fn two_branch_tips_share_a_parent() {
        let mut l = Layout::new();
        let x = l.place("x", &p(&["base"]));
        let y = l.place("y", &p(&["base"]));
        assert_eq!((x.col, y.col), (0, 1));
        let base = l.place("base", &[]);
        assert_eq!(base.col, 0);
        assert_eq!(base.top, vec![[0, 0], [1, 0]]);
    }

    #[test]
    fn trunk_keeps_column_zero() {
        // A feature tip f (on top of main's tip m) comes first in the walk; main still gets 0.
        let mut l = Layout::with_trunk(Some("m".into()));
        let f = l.place("f", &p(&["m"]));
        assert_eq!(f.col, 1);
        assert_eq!(f.top, Vec::<[usize; 2]>::new(), "no line above the trunk's tip");
        let m = l.place("m", &p(&["a"]));
        assert_eq!(m.col, 0);
        assert_eq!(m.top, vec![[1, 0]]);
        let a = l.place("a", &[]);
        assert_eq!(a.col, 0);
    }

    #[test]
    fn work_tree_row_sits_on_the_trunk() {
        let mut l = Layout::with_trunk(Some("m".into()));
        let w = l.place(WORK_TREE, &p(&["m"]));
        assert_eq!(w.col, 0);
        let m = l.place("m", &[]);
        assert_eq!((m.col, m.top.clone()), (0, vec![[0, 0]]));
    }

    fn commit(hash: &str, parents: &[&str]) -> Commit {
        Commit {
            hash: hash.into(),
            parents: p(parents),
            author: String::new(),
            email: String::new(),
            time: 0,
            subject: String::new(),
            has_body: false,
            stash: None,
            worktree: None,
        }
    }

    #[test]
    fn folding_a_merge_hides_what_came_in_through_it() {
        // m = merge(a2, f2); f2 -> f1 -> a1; a2 -> a1
        let commits = vec![
            commit("m", &["a2", "f2"]),
            commit("a2", &["a1"]),
            commit("f2", &["f1"]),
            commit("f1", &["a1"]),
            commit("a1", &[]),
        ];
        let folded: HashSet<String> = ["m".to_string()].into();
        let hidden = fold(&commits, &folded);
        assert_eq!(hidden.get(&0), Some(&vec![2, 3]));
    }

    #[test]
    fn folding_keeps_commits_a_shown_branch_builds_on() {
        // g builds on f1, so f1 stays; only f2 is folded away.
        let commits = vec![
            commit("g", &["f1"]),
            commit("m", &["a2", "f2"]),
            commit("a2", &["a1"]),
            commit("f2", &["f1"]),
            commit("f1", &["a1"]),
            commit("a1", &[]),
        ];
        let folded: HashSet<String> = ["m".to_string()].into();
        assert_eq!(fold(&commits, &folded).get(&1), Some(&vec![3]));
    }

    #[test]
    fn stash_line_is_dotted_down_to_its_base() {
        let mut l = Layout::new();
        let s = l.place_row("s", &p(&["b"]), true);
        assert_eq!(s.dotted_bottom, vec![0]);
        let c = l.place("c", &p(&["b"]));
        assert_eq!((c.col, c.dotted_top.clone(), c.dotted_bottom.clone()), (1, vec![0], vec![0]));
        let b = l.place("b", &[]);
        assert_eq!(b.dotted_top, vec![0]);
        assert_eq!(b.top, vec![[0, 0], [1, 0]]);
    }

    #[test]
    fn name_status_parses_renames() {
        let files = parse_name_status("M\0a.txt\0R100\0old.rs\0new.rs\0D\0gone\0");
        assert_eq!(files.len(), 3);
        assert_eq!(files[1].status, "R");
        assert_eq!(files[1].old_path.as_deref(), Some("old.rs"));
        assert_eq!(files[1].path, "new.rs");
    }
}
