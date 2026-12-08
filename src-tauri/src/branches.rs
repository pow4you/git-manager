//! Local and remote branches with tracking info and "merged into default branch" state.

use std::collections::HashSet;
use std::path::Path;

use serde::Serialize;

use crate::git;

#[derive(Serialize, Clone, Debug)]
#[serde(rename_all = "camelCase")]
pub struct Branch {
    /// Short name as git shows it: `main`, `origin/snyk-upgrade-x`.
    pub name: String,
    pub full_ref: String,
    /// `local` or `remote`.
    pub kind: String,
    pub remote: Option<String>,
    /// Name without the remote prefix.
    pub branch: String,
    pub hash: String,
    pub upstream: Option<String>,
    pub ahead: u32,
    pub behind: u32,
    pub upstream_gone: bool,
    pub is_head: bool,
    /// Fully contained in the default branch (local or remote-tracking).
    pub merged: bool,
    /// Committer date of the tip, unix seconds.
    pub last_commit: i64,
}

#[derive(Serialize, Debug)]
#[serde(rename_all = "camelCase")]
pub struct BranchInfo {
    pub branches: Vec<Branch>,
    /// Local default branch, e.g. `main`.
    pub default_branch: Option<String>,
    /// Remote default branch, e.g. `origin/main`.
    pub default_remote_branch: Option<String>,
    /// Current branch, `None` when detached.
    pub head: Option<String>,
    pub head_hash: Option<String>,
}

fn parse_track(track: &str) -> (u32, u32, bool) {
    if track == "gone" {
        return (0, 0, true);
    }
    let (mut ahead, mut behind) = (0, 0);
    for part in track.split(',').map(str::trim) {
        if let Some(n) = part.strip_prefix("ahead ") {
            ahead = n.parse().unwrap_or(0);
        } else if let Some(n) = part.strip_prefix("behind ") {
            behind = n.parse().unwrap_or(0);
        }
    }
    (ahead, behind, false)
}

fn merged_into(repo: &Path, target: &str) -> HashSet<String> {
    git::try_run(
        repo,
        &[
            "for-each-ref",
            "--merged",
            target,
            "--format=%(refname)",
            "refs/heads",
            "refs/remotes",
        ],
    )
    .map(|out| out.lines().map(str::to_string).collect())
    .unwrap_or_default()
}

pub fn list(repo: &Path) -> Result<BranchInfo, String> {
    let out = git::run(
        repo,
        &[
            "for-each-ref",
            "--format=%(refname)%1f%(refname:short)%1f%(objectname)%1f%(upstream:short)%1f%(upstream:track,nobracket)%1f%(committerdate:unix)%1f%(HEAD)%1f%(symref)",
            "refs/heads",
            "refs/remotes",
        ],
    )?;
    let remotes: Vec<String> = git::run(repo, &["remote"])?
        .lines()
        .map(str::to_string)
        .collect();

    let mut branches = Vec::new();
    for line in out.lines() {
        let f: Vec<&str> = line.split('\x1f').collect();
        if f.len() < 8 || !f[7].is_empty() {
            continue; // malformed, or a symref such as refs/remotes/origin/HEAD
        }
        let full_ref = f[0].to_string();
        let name = f[1].to_string();
        let is_remote = full_ref.starts_with("refs/remotes/");
        let (remote, branch) = if is_remote {
            let rest = &full_ref["refs/remotes/".len()..];
            // Remote names may contain slashes; match the longest known remote.
            let remote = remotes
                .iter()
                .filter(|r| rest.starts_with(&format!("{r}/")))
                .max_by_key(|r| r.len())
                .cloned()
                .unwrap_or_else(|| rest.split('/').next().unwrap_or("").to_string());
            let branch = rest[remote.len() + 1..].to_string();
            (Some(remote), branch)
        } else {
            (None, full_ref["refs/heads/".len()..].to_string())
        };
        let (ahead, behind, upstream_gone) = parse_track(f[4]);
        branches.push(Branch {
            name,
            full_ref,
            kind: if is_remote { "remote" } else { "local" }.into(),
            remote,
            branch,
            hash: f[2].to_string(),
            upstream: (!f[3].is_empty()).then(|| f[3].to_string()),
            ahead,
            behind,
            upstream_gone,
            is_head: f[6] == "*",
            merged: false,
            last_commit: f[5].parse().unwrap_or(0),
        });
    }

    let default_remote_branch = git::try_run(
        repo,
        &[
            "symbolic-ref",
            "--quiet",
            "--short",
            "refs/remotes/origin/HEAD",
        ],
    )
    .map(|s| s.trim().to_string())
    .filter(|s| !s.is_empty())
    .or_else(|| {
        ["origin/main", "origin/master"]
            .iter()
            .find(|n| branches.iter().any(|b| &b.name == *n))
            .map(|s| s.to_string())
    });
    let default_branch = default_remote_branch
        .as_deref()
        .and_then(|r| r.split_once('/').map(|(_, b)| b.to_string()))
        .filter(|b| branches.iter().any(|x| x.kind == "local" && &x.branch == b))
        .or_else(|| {
            ["main", "master"]
                .iter()
                .find(|n| {
                    branches
                        .iter()
                        .any(|b| b.kind == "local" && b.branch == **n)
                })
                .map(|s| s.to_string())
        });

    let mut merged = HashSet::new();
    if let Some(b) = &default_branch {
        merged.extend(merged_into(repo, &format!("refs/heads/{b}")));
    }
    if let Some(b) = &default_remote_branch {
        merged.extend(merged_into(repo, &format!("refs/remotes/{b}")));
    }
    for b in &mut branches {
        b.merged = merged.contains(&b.full_ref);
    }

    let head = branches
        .iter()
        .find(|b| b.is_head)
        .map(|b| b.branch.clone());
    let head_hash = git::try_run(repo, &["rev-parse", "--verify", "--quiet", "HEAD"])
        .map(|s| s.trim().to_string());

    Ok(BranchInfo {
        branches,
        default_branch,
        default_remote_branch,
        head,
        head_hash,
    })
}
