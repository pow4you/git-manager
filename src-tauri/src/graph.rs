//! Commit log with lane layout for the branch graph.
//!
//! Each row carries the node column plus the line segments for its top half (from the row's
//! top edge to the node's centre line) and bottom half (centre line to bottom edge). Segments
//! are `[from_column, to_column]`. Lanes keep their column until they end, so pass-through
//! lines are always vertical. The default branch's line keeps column 0 (Fork's trunk).

use std::collections::{HashMap, HashSet};
use std::path::Path;

use serde::Serialize;

use crate::git;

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
#[derive(Serialize, Clone, Debug)]
#[serde(rename_all = "camelCase")]
pub struct StashRow {
    /// `stash@{0}`.
    pub name: String,
    /// The branch it was made on, when the message says.
    pub branch: Option<String>,
}

/// One row of the history graph: a commit (or stash) and the lines drawn around it.
#[derive(Serialize, Debug)]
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

/// Branch, tag and HEAD labels by the commit they point at.
fn ref_labels(repo: &Path) -> HashMap<String, Vec<RefLabel>> {
    let mut map: HashMap<String, Vec<RefLabel>> = HashMap::new();
    let Some(out) = git::try_run(
        repo,
        &[
            "for-each-ref",
            "--format=%(objectname)%1f%(*objectname)%1f%(refname)%1f%(refname:short)%1f%(HEAD)%1f%(symref)",
            "refs/heads",
            "refs/remotes",
            "refs/tags",
        ],
    ) else {
        return map;
    };
    for line in out.lines() {
        let f: Vec<&str> = line.split('\x1f').collect();
        if f.len() < 6 || !f[5].is_empty() {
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
    let detached = git::try_run(repo, &["symbolic-ref", "--quiet", "HEAD"]).is_none();
    let head = git::try_run(repo, &["rev-parse", "--verify", "--quiet", "HEAD"]);
    if let (true, Some(h)) = (detached, head) {
        map.entry(h.trim().to_string()).or_default().insert(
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
}

#[cfg(test)]
pub fn load(repo: &Path, limit: usize) -> Result<Graph, String> {
    load_with(repo, limit, &Options::default())
}

/// One commit from the log, before layout.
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

/// Stashes with their base commit, newest first.
fn stash_commits(repo: &Path) -> Vec<(Commit, String)> {
    let out = git::try_run(
        repo,
        &["stash", "list", "--format=%H%x1f%P%x1f%ct%x1f%gd%x1f%gs"],
    )
    .unwrap_or_default();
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
            };
            Some((commit, base))
        })
        .collect()
}

/// Put each stash above its base commit, by date among the rows above it. Stashes whose base
/// is not shown are left out.
fn insert_stashes(commits: &mut Vec<Commit>, stashes: Vec<(Commit, String)>) {
    for (stash, base) in stashes {
        let Some(b) = commits.iter().position(|c| c.hash == base) else {
            continue;
        };
        let mut at = b;
        while at > 0 && commits[at - 1].time < stash.time && commits[at - 1].hash != WORK_TREE {
            at -= 1;
        }
        commits.insert(at, stash);
    }
}

/// Load and lay out up to `limit` commits of every branch (and stashes, if asked), folding
/// the merges in `opts.folded`. A repository without commits gives an empty graph.
pub fn load_with(repo: &Path, limit: usize, opts: &Options) -> Result<Graph, String> {
    let has_commits = git::try_run(repo, &["rev-parse", "--verify", "--quiet", "HEAD"]).is_some()
        || git::try_run(
            repo,
            &["for-each-ref", "--count=1", "refs/heads", "refs/remotes"],
        )
        .is_some_and(|s| !s.trim().is_empty());
    if !has_commits {
        return Ok(Graph {
            rows: Vec::new(),
            max_cols: 0,
            truncated: false,
        });
    }

    // Ask for one more than the limit to know whether history was cut off.
    let n = format!("-n{}", limit + 1);
    let out = git::run(
        repo,
        &[
            "log",
            "--branches",
            "--remotes",
            "--tags",
            // Heads of pull requests fetched to show or check out (forge::requests).
            "--glob=refs/pull/*",
            "HEAD",
            "--topo-order",
            &n,
            "--format=%H%x1f%P%x1f%an%x1f%ae%x1f%at%x1f%s%x1f%b%x1e",
        ],
    )?;
    let mut commits: Vec<Commit> = git::records(&out, '\x1e')
        .filter_map(|rec| {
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
            })
        })
        .collect();
    let truncated = commits.len() > limit;
    commits.truncate(limit);

    let mut labels = ref_labels(repo);

    // Folded merges: drop the commits they hide; their branch labels go onto the merge, greyed.
    let hidden = fold(&commits, &opts.folded);
    let mut folded_count: HashMap<String, usize> = HashMap::new();
    // A hidden commit -> the merge that folds it, so a stash made on it sits above the merge.
    let mut folded_into: HashMap<String, String> = HashMap::new();
    let mut drop = vec![false; commits.len()];
    for (&m, inside) in &hidden {
        folded_count.insert(commits[m].hash.clone(), inside.len());
        let mut moved = Vec::new();
        for &i in inside {
            drop[i] = true;
            folded_into.insert(commits[i].hash.clone(), commits[m].hash.clone());
            for mut l in labels.remove(&commits[i].hash).unwrap_or_default() {
                l.folded = true;
                moved.push(l);
            }
        }
        labels
            .entry(commits[m].hash.clone())
            .or_default()
            .extend(moved);
    }
    let mut keep = drop.iter().map(|d| !d);
    commits.retain(|_| keep.next().unwrap_or(true));

    // Uncommitted changes (or a rebase or merge in progress) as a row above HEAD, laid out like
    // a child commit so it gets HEAD's lane.
    let head = git::try_run(repo, &["rev-parse", "--verify", "--quiet", "HEAD"])
        .map(|h| h.trim().to_string());
    let dirty = git::try_run(repo, &["status", "--porcelain", "--untracked-files=normal"])
        .is_some_and(|s| !s.trim().is_empty())
        || crate::reshape::kind_in_progress(repo).is_ok_and(|k| k != "none");
    if let (true, Some(h)) = (dirty, head) {
        commits.insert(
            0,
            Commit {
                hash: WORK_TREE.into(),
                parents: vec![h],
                author: String::new(),
                email: String::new(),
                time: crate::reshape::now(),
                subject: "Uncommitted changes".into(),
                has_body: false,
                stash: None,
            },
        );
    }
    if opts.stashes {
        let stashes = stash_commits(repo)
            .into_iter()
            .map(|(mut s, base)| {
                let shown = folded_into.get(&base).cloned().unwrap_or(base);
                s.parents = vec![shown.clone()];
                (s, shown)
            })
            .collect();
        insert_stashes(&mut commits, stashes);
    }

    let mut layout = Layout::with_trunk(crate::branches::default_tip(repo));
    let mut rows = Vec::with_capacity(commits.len());
    let mut max_cols = 0;
    for c in commits {
        let folded = folded_count.get(&c.hash).copied();
        // A folded merge is laid out with its first parent only, so the folded lane closes up.
        let layout_parents = if folded.is_some() {
            &c.parents[..1]
        } else {
            &c.parents[..]
        };
        let p = layout.place_row(&c.hash, layout_parents, c.stash.is_some());
        let width = p
            .top
            .iter()
            .chain(p.bottom.iter())
            .flat_map(|s| s.iter())
            .max()
            .map_or(1, |m| m + 1)
            .max(p.col + 1);
        max_cols = max_cols.max(width);
        rows.push(Row {
            refs: labels.remove(&c.hash).unwrap_or_default(),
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
        });
    }
    Ok(Graph {
        rows,
        max_cols,
        truncated,
    })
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
    pub lines: Option<crate::numstat::LineCount>,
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
pub fn is_stash(repo: &Path, hash: &str) -> bool {
    git::try_run(repo, &["stash", "list", "--format=%H"])
        .is_some_and(|out| out.lines().any(|l| l.trim() == hash))
}

/// The commit panel's view of a commit: message, people, dates and changed files with line
/// counts.
pub fn detail(repo: &Path, hash: &str) -> Result<CommitDetail, String> {
    let out = git::run(
        repo,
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
    let list = |what: &str| match parents.first() {
        None => git::run(
            repo,
            &[
                "diff-tree",
                "--root",
                "-r",
                "-M",
                what,
                "--no-commit-id",
                "-z",
                hash,
            ],
        ),
        Some(p) => git::run(repo, &["diff", "-M", what, "-z", p, hash]),
    };
    let files_out = list("--name-status")?;
    let counts = crate::numstat::parse(&list("--numstat").unwrap_or_default());
    let mut files = parse_name_status(&files_out);
    for f in &mut files {
        f.lines = counts.get(&f.path).copied();
    }
    // A stash's untracked files are in its third parent: they are added files.
    if parents.len() == 3 && is_stash(repo, hash) {
        let list = |what: &str| {
            git::run(
                repo,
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
        let counts = crate::numstat::parse(&list("--numstat").unwrap_or_default());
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
