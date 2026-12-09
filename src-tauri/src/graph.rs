//! Commit log with lane layout for the branch graph.
//!
//! Each row carries the node column plus the line segments for its top half (from the row's
//! top edge to the node's centre line) and bottom half (centre line to bottom edge). Segments
//! are `[from_column, to_column]`. Lanes keep their column until they end, so pass-through
//! lines are always vertical.

use std::collections::HashMap;
use std::path::Path;

use serde::Serialize;

use crate::git;

/// Hash of the pseudo row for uncommitted changes at the top of the graph.
pub const WORK_TREE: &str = "worktree";

#[derive(Serialize, Clone, Debug)]
#[serde(rename_all = "camelCase")]
pub struct RefLabel {
    pub name: String,
    /// `head` (checked-out branch or detached HEAD), `local`, `remote` or `tag`.
    pub kind: String,
}

#[derive(Serialize, Debug)]
#[serde(rename_all = "camelCase")]
pub struct Row {
    pub hash: String,
    pub parents: Vec<String>,
    pub author: String,
    pub time: i64,
    pub subject: String,
    pub col: usize,
    pub top: Vec<[usize; 2]>,
    pub bottom: Vec<[usize; 2]>,
    pub refs: Vec<RefLabel>,
}

#[derive(Serialize, Debug)]
#[serde(rename_all = "camelCase")]
pub struct Graph {
    pub rows: Vec<Row>,
    pub max_cols: usize,
    /// The log was cut off at the limit; older history is not shown.
    pub truncated: bool,
}

/// Lane assignment for commits given in topological order (children before parents).
pub struct Layout {
    lanes: Vec<Option<String>>,
}

pub struct Placement {
    pub col: usize,
    pub top: Vec<[usize; 2]>,
    pub bottom: Vec<[usize; 2]>,
}

impl Layout {
    pub fn new() -> Self {
        Layout { lanes: Vec::new() }
    }

    fn free_lane(&mut self, except: usize) -> usize {
        match self
            .lanes
            .iter()
            .enumerate()
            .position(|(i, l)| l.is_none() && i != except)
        {
            Some(i) => i,
            None => {
                self.lanes.push(None);
                self.lanes.len() - 1
            }
        }
    }

    pub fn place(&mut self, hash: &str, parents: &[String]) -> Placement {
        let targets: Vec<usize> = self
            .lanes
            .iter()
            .enumerate()
            .filter(|(_, l)| l.as_deref() == Some(hash))
            .map(|(i, _)| i)
            .collect();
        let col = match targets.first() {
            Some(&c) => c,
            None => self.free_lane(usize::MAX),
        };

        let mut top = Vec::new();
        for (i, lane) in self.lanes.iter().enumerate() {
            match lane.as_deref() {
                Some(h) if h == hash => top.push([i, col]),
                Some(_) => top.push([i, i]),
                None => {}
            }
        }

        for &t in &targets {
            self.lanes[t] = None;
        }
        let passing: Vec<usize> = self
            .lanes
            .iter()
            .enumerate()
            .filter(|(_, l)| l.is_some())
            .map(|(i, _)| i)
            .collect();

        let mut bottom: Vec<[usize; 2]> = passing.iter().map(|&i| [i, i]).collect();
        for (n, parent) in parents.iter().enumerate() {
            let lane = if n == 0 {
                // The first parent continues straight down in the node's column.
                self.lanes[col] = Some(parent.clone());
                col
            } else if let Some(j) = self.lanes.iter().position(|l| l.as_deref() == Some(parent)) {
                j
            } else {
                let j = self.free_lane(col);
                self.lanes[j] = Some(parent.clone());
                j
            };
            if !bottom.contains(&[col, lane]) {
                bottom.push([col, lane]);
            }
        }

        while matches!(self.lanes.last(), Some(None)) {
            self.lanes.pop();
        }
        Placement { col, top, bottom }
    }
}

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

pub fn load(repo: &Path, limit: usize) -> Result<Graph, String> {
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
            "HEAD",
            "--topo-order",
            &n,
            "--format=%H%x1f%P%x1f%an%x1f%at%x1f%s%x1e",
        ],
    )?;
    let mut labels = ref_labels(repo);
    let mut layout = Layout::new();
    let mut rows = Vec::new();
    let mut max_cols = 0;
    let mut truncated = false;

    // Uncommitted changes (or a rebase or merge in progress) as a row above HEAD, laid out like
    // a child commit so it gets HEAD's lane.
    let head = git::try_run(repo, &["rev-parse", "--verify", "--quiet", "HEAD"])
        .map(|h| h.trim().to_string());
    let dirty = git::try_run(repo, &["status", "--porcelain", "--untracked-files=normal"])
        .is_some_and(|s| !s.trim().is_empty())
        || crate::reshape::kind_in_progress(repo).is_ok_and(|k| k != "none");
    if let (true, Some(h)) = (dirty, head) {
        let parents = vec![h];
        let p = layout.place(WORK_TREE, &parents);
        max_cols = max_cols.max(p.col + 1);
        rows.push(Row {
            hash: WORK_TREE.into(),
            parents,
            author: String::new(),
            time: crate::reshape::now(),
            subject: "Uncommitted changes".into(),
            col: p.col,
            top: p.top,
            bottom: p.bottom,
            refs: Vec::new(),
        });
    }
    for rec in git::records(&out, '\x1e') {
        if rows.iter().filter(|r| r.hash != WORK_TREE).count() == limit {
            truncated = true;
            break;
        }
        let f: Vec<&str> = rec.splitn(5, '\x1f').collect();
        if f.len() < 5 {
            continue;
        }
        let hash = f[0].to_string();
        let parents: Vec<String> = f[1].split_whitespace().map(str::to_string).collect();
        let p = layout.place(&hash, &parents);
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
            refs: labels.remove(&hash).unwrap_or_default(),
            hash,
            parents,
            author: f[2].to_string(),
            time: f[3].parse().unwrap_or(0),
            subject: f[4].trim_end().to_string(),
            col: p.col,
            top: p.top,
            bottom: p.bottom,
        });
    }
    Ok(Graph {
        rows,
        max_cols,
        truncated,
    })
}

#[derive(Serialize, Debug)]
#[serde(rename_all = "camelCase")]
pub struct FileChange {
    /// Single letter: A, M, D, R, C, T.
    pub status: String,
    pub path: String,
    pub old_path: Option<String>,
    pub lines: Option<crate::numstat::LineCount>,
}

#[derive(Serialize, Debug)]
#[serde(rename_all = "camelCase")]
pub struct CommitDetail {
    pub hash: String,
    pub parents: Vec<String>,
    pub author: String,
    pub email: String,
    pub time: i64,
    pub committer: String,
    pub commit_time: i64,
    pub message: String,
    pub files: Vec<FileChange>,
}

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
    fn name_status_parses_renames() {
        let files = parse_name_status("M\0a.txt\0R100\0old.rs\0new.rs\0D\0gone\0");
        assert_eq!(files.len(), 3);
        assert_eq!(files[1].status, "R");
        assert_eq!(files[1].old_path.as_deref(), Some("old.rs"));
        assert_eq!(files[1].path, "new.rs");
    }
}
