//! Local and remote branches with tracking info and "merged into default branch" state.

use std::collections::HashSet;
use std::path::Path;

use serde::Serialize;

use crate::{branching, find, git};

/// Branch names taken as the default branch when nothing else tells.
const NAMES: &[&str] = &["main", "master", "trunk", "develop"];

/// `origin/main` when `refs/remotes/origin/HEAD` points there.
fn origin_head(repo: &Path) -> Option<String> {
    git::try_run(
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
}

/// The local default branch and the rule that found it, in this order: the branch chosen in
/// Settings, `origin/HEAD`, GitHub's default branch, `init.defaultBranch`, then the first of
/// main, master, trunk and develop. Each candidate counts only if the local branch exists.
fn detect_default(repo: &Path, branches: &[Branch]) -> (Option<String>, &'static str) {
    detect_default_with(repo, |n| {
        branches.iter().any(|b| b.kind == "local" && b.branch == n)
    })
}

/// The commit the default branch points to, for the graph's first column: the local default
/// branch (found as `detect_default` does), else what `origin/HEAD` points to.
pub fn default_tip(repo: &Path) -> Option<String> {
    let exists = |n: &str| {
        git::try_run(
            repo,
            &["rev-parse", "--verify", "--quiet", &format!("refs/heads/{n}")],
        )
        .is_some()
    };
    let rev = match detect_default_with(repo, exists).0 {
        Some(b) => format!("refs/heads/{b}"),
        None => "refs/remotes/origin/HEAD".to_string(),
    };
    git::try_run(repo, &["rev-parse", "--verify", "--quiet", &format!("{rev}^{{commit}}")])
        .map(|h| h.trim().to_string())
        .filter(|h| !h.is_empty())
}

/// The local default branch and the rule that found it, with `local` telling which local
/// branches exist: the setting, `origin/HEAD`, `init.defaultBranch`, then `main` or `master`.
fn detect_default_with(repo: &Path, local: impl Fn(&str) -> bool) -> (Option<String>, &'static str) {
    let chosen = branching::rules_for(repo).default_branch;
    if !chosen.is_empty() && local(&chosen) {
        return (Some(chosen), "setting");
    }
    if let Some(b) = origin_head(repo)
        .and_then(|r| r.split_once('/').map(|(_, b)| b.to_string()))
        .filter(|b| local(b))
    {
        return (Some(b), "origin/HEAD");
    }
    if let Some(b) = branching::github_default(repo).filter(|b| local(b)) {
        return (Some(b), "github");
    }
    if let Some(b) = git::try_run(repo, &["config", "--get", "init.defaultBranch"])
        .map(|s| s.trim().to_string())
        .filter(|b| !b.is_empty() && local(b))
    {
        return (Some(b), "init.defaultBranch");
    }
    match NAMES.iter().find(|n| local(n)) {
        Some(n) => (Some(n.to_string()), "name"),
        None => (None, ""),
    }
}

/// A local or remote-tracking branch, as the sidebar and Clean up show it.
#[derive(Serialize, Clone, Debug)]
#[serde(rename_all = "camelCase")]
pub struct Branch {
    /// Short name as git shows it: `main`, `origin/snyk-upgrade-x`.
    pub name: String,
    /// The full ref, e.g. `refs/heads/main`.
    pub full_ref: String,
    /// `local` or `remote`.
    pub kind: String,
    /// The remote of a remote-tracking branch, e.g. `origin`.
    pub remote: Option<String>,
    /// Name without the remote prefix.
    pub branch: String,
    /// The tip commit.
    pub hash: String,
    /// The upstream of a local branch, e.g. `origin/main`.
    pub upstream: Option<String>,
    /// Commits the branch has that its upstream does not.
    pub ahead: u32,
    /// Commits its upstream has that the branch does not.
    pub behind: u32,
    /// The upstream is configured but no longer exists on the remote.
    pub upstream_gone: bool,
    /// The branch is checked out.
    pub is_head: bool,
    /// Fully contained in the default branch (local or remote-tracking).
    pub merged: bool,
    /// Committer date of the tip, unix seconds.
    pub last_commit: i64,
}

/// All branches of a repository with the facts the sidebar needs about them.
#[derive(Serialize, Debug)]
#[serde(rename_all = "camelCase")]
pub struct BranchInfo {
    /// Local branches, then remote-tracking ones.
    pub branches: Vec<Branch>,
    /// Local default branch, e.g. `main`.
    pub default_branch: Option<String>,
    /// Which rule found it: `setting`, `origin/HEAD`, `github`, `init.defaultBranch` or `name`;
    /// empty when there is none.
    pub default_source: String,
    /// Remote default branch, e.g. `origin/main`.
    pub default_remote_branch: Option<String>,
    /// Current branch, `None` when detached.
    pub head: Option<String>,
    /// The commit HEAD points at, also when detached.
    pub head_hash: Option<String>,
    /// Local branch to its parent branch, for those that have one that still exists.
    pub parents: std::collections::BTreeMap<String, String>,
    /// Local branches whose commits are offered a child branch.
    pub branch_off: Vec<String>,
    /// Local branches in the order they were last checked out, newest first.
    pub recent: Vec<String>,
    /// Tags, newest first.
    pub tags: Vec<find::Tag>,
}

/// Parse `%(upstream:track,nobracket)` (`ahead 2, behind 1` or `gone`) into ahead, behind
/// and gone.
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

/// The full refs of the branches whose tips `target` contains.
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

/// Every local and remote-tracking branch with upstream state, merged state and nesting,
/// plus the default branch and HEAD.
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

    let (default_branch, default_source) = detect_default(repo, &branches);
    let has_remote = |name: &str| {
        branches
            .iter()
            .any(|b| b.kind == "remote" && b.name == name)
    };
    let origin_head = origin_head(repo);
    let default_remote_branch = if default_source == "setting" {
        // A branch chosen by hand pairs with its own upstream, not with origin/HEAD.
        default_branch.as_deref().and_then(|d| {
            branches
                .iter()
                .find(|b| b.kind == "local" && b.branch == d)
                .and_then(|b| b.upstream.clone())
                .filter(|u| has_remote(u))
                .or_else(|| Some(format!("origin/{d}")).filter(|u| has_remote(u)))
        })
    } else {
        origin_head.or_else(|| {
            default_branch
                .iter()
                .map(|d| format!("origin/{d}"))
                .chain(NAMES.iter().map(|n| format!("origin/{n}")))
                .find(|n| has_remote(n))
        })
    };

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

    // Parent branches: a child counts as merged once its parent has all of it.
    let nest = crate::nesting::load(repo);
    let locals: HashSet<String> = branches
        .iter()
        .filter(|b| b.kind == "local")
        .map(|b| b.branch.clone())
        .collect();
    let parents: std::collections::BTreeMap<String, String> = nest
        .parents
        .iter()
        .filter(|(c, p)| locals.contains(*c) && locals.contains(*p))
        .map(|(c, p)| (c.clone(), p.clone()))
        .collect();
    let hash_of: std::collections::HashMap<String, String> = branches
        .iter()
        .filter(|b| b.kind == "local")
        .map(|b| (b.branch.clone(), b.hash.clone()))
        .collect();
    let mut into_parent: std::collections::HashMap<&str, HashSet<String>> = Default::default();
    for p in parents.values() {
        if !into_parent.contains_key(p.as_str()) {
            into_parent.insert(p, merged_into(repo, &format!("refs/heads/{p}")));
        }
    }
    for b in branches.iter_mut().filter(|b| b.kind == "local") {
        if let Some(p) = parents.get(&b.branch)
            && hash_of.get(p) != Some(&b.hash)
            && into_parent[p.as_str()].contains(&b.full_ref)
        {
            b.merged = true;
        }
    }
    let branch_off: Vec<String> = locals
        .iter()
        .filter(|b| nest.branches_off(b))
        .cloned()
        .collect();
    let mut branch_off = branch_off;
    branch_off.sort();
    let recent = find::recent_branches(repo, &locals);

    let head = branches
        .iter()
        .find(|b| b.is_head)
        .map(|b| b.branch.clone());
    let head_hash = git::try_run(repo, &["rev-parse", "--verify", "--quiet", "HEAD"])
        .map(|s| s.trim().to_string());

    Ok(BranchInfo {
        branches,
        default_branch,
        default_source: default_source.to_string(),
        default_remote_branch,
        head,
        head_hash,
        parents,
        branch_off,
        recent,
        tags: find::tags(repo),
    })
}
