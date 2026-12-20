//! Branch cleanup: find merged and stale branches, delete them, restore them on request.

use std::path::Path;

use serde::{Deserialize, Serialize};

use crate::branches;
use crate::git;

/// A branch to delete or restore, as Clean up names it.
#[derive(Serialize, Deserialize, Clone, Debug)]
#[serde(rename_all = "camelCase")]
pub struct Target {
    /// `local` or `remote`.
    pub kind: String,
    /// The remote of a remote branch, e.g. `origin`.
    pub remote: Option<String>,
    /// The branch name without the remote prefix.
    pub branch: String,
    /// Tip the user saw; deletion is refused if the branch has moved since.
    pub hash: String,
}

/// A branch Clean up offers to delete.
#[derive(Serialize, Debug)]
#[serde(rename_all = "camelCase")]
pub struct Candidate {
    /// What to delete.
    pub target: Target,
    /// The name shown, e.g. `origin/old-feature`.
    pub name: String,
    /// `merged` or `stale`.
    pub reason: String,
    /// Committer date of the tip, unix seconds.
    pub last_commit: i64,
    /// Ticked when the dialog opens (merged branches are).
    pub preselect: bool,
}

/// The result of deleting one branch.
#[derive(Serialize, Debug)]
#[serde(rename_all = "camelCase")]
pub struct Outcome {
    /// The branch it was about.
    pub target: Target,
    /// Whether it was deleted.
    pub ok: bool,
    /// What happened, or why it failed.
    pub message: String,
}

/// What Clean up shows: candidates and the branch they were measured against.
#[derive(Serialize, Debug)]
#[serde(rename_all = "camelCase")]
pub struct Candidates {
    /// Merged and stale branches, never the default or checked-out branch.
    pub candidates: Vec<Candidate>,
    /// The branch "merged" is measured against, for display.
    pub merged_into: Option<String>,
}

/// Local and remote branches that are merged into the default branch, or have had no
/// commits since `stale_days` before `now` (unix seconds).
pub fn candidates(repo: &Path, stale_days: i64, now: i64) -> Result<Candidates, String> {
    let info = branches::list(repo)?;
    let default = info.default_branch.clone();
    let default_names: Vec<String> = default
        .iter()
        .cloned()
        .chain(["main".to_string(), "master".to_string()])
        .collect();
    let cutoff = now - stale_days * 86_400;
    let mut out = Vec::new();
    for b in &info.branches {
        let protected = b.is_head
            || default_names.contains(&b.branch)
            || info.default_remote_branch.as_deref() == Some(b.name.as_str());
        if protected {
            continue;
        }
        let reason = if b.merged {
            "merged"
        } else if b.kind == "remote" && b.last_commit < cutoff {
            "stale"
        } else {
            continue;
        };
        out.push(Candidate {
            target: Target {
                kind: b.kind.clone(),
                remote: b.remote.clone(),
                branch: b.branch.clone(),
                hash: b.hash.clone(),
            },
            name: b.name.clone(),
            reason: reason.into(),
            last_commit: b.last_commit,
            preselect: reason == "merged",
        });
    }
    out.sort_by(|a, b| {
        (
            a.target.kind != "local",
            a.target.remote.clone(),
            a.name.to_lowercase(),
        )
            .cmp(&(
                b.target.kind != "local",
                b.target.remote.clone(),
                b.name.to_lowercase(),
            ))
    });
    Ok(Candidates {
        candidates: out,
        merged_into: info.default_remote_branch.or(info.default_branch),
    })
}

/// Delete one branch, refusing when its tip moved since the user saw it. A local branch must
/// be merged into the default branch; a remote one is deleted with a leased `git push --delete`.
fn delete_one(repo: &Path, t: &Target) -> Result<String, String> {
    match (&*t.kind, &t.remote) {
        ("local", _) => {
            let full = format!("refs/heads/{}", t.branch);
            let tip = git::rev(repo, &full).ok_or("Branch no longer exists")?;
            if tip != t.hash {
                return Err(
                    "Branch has new commits since the list was loaded; refresh first".into(),
                );
            }
            // `git branch -d` only checks against HEAD or the upstream, so check the default
            // branch ourselves and then delete with -D.
            let info = branches::list(repo)?;
            let bases: Vec<String> = info
                .default_branch
                .iter()
                .map(|b| format!("refs/heads/{b}"))
                .chain(
                    info.default_remote_branch
                        .iter()
                        .map(|b| format!("refs/remotes/{b}")),
                )
                .collect();
            let merged = bases.iter().any(|base| {
                git::is_ancestor(repo, &t.hash, base).unwrap_or(false)
            });
            if !merged {
                return Err("Not merged into the default branch; not deleting".into());
            }
            git::run(repo, &["branch", "-D", &t.branch])?;
            let _ = crate::archive::keep_branch(repo, &t.branch, &t.hash, None);
            Ok(format!(
                "Deleted {} (was {})",
                t.branch,
                &t.hash[..t.hash.len().min(8)]
            ))
        }
        ("remote", Some(remote)) => {
            // The lease makes the push fail if someone moved the branch in the meantime.
            let lease = format!("--force-with-lease=refs/heads/{}:{}", t.branch, t.hash);
            git::run(repo, &["push", &lease, remote, "--delete", &t.branch])?;
            let _ = crate::archive::keep_branch(repo, &t.branch, &t.hash, Some(remote));
            Ok(format!("Deleted {remote}/{}", t.branch))
        }
        _ => Err("Unknown branch kind".into()),
    }
}

/// Delete each target, one outcome per target; a failure does not stop the rest.
pub fn delete(repo: &Path, targets: &[Target]) -> Vec<Outcome> {
    targets
        .iter()
        .map(|t| match delete_one(repo, t) {
            Ok(message) => Outcome {
                target: t.clone(),
                ok: true,
                message,
            },
            Err(message) => Outcome {
                target: t.clone(),
                ok: false,
                message,
            },
        })
        .collect()
}

/// Recreate a deleted branch at the tip it had (pushing it again for a remote branch).
pub fn restore(repo: &Path, t: &Target) -> Result<String, String> {
    match (&*t.kind, &t.remote) {
        ("local", _) => {
            git::run(repo, &["branch", &t.branch, &t.hash])?;
            Ok(format!("Restored {}", t.branch))
        }
        ("remote", Some(remote)) => {
            let spec = format!("{}:refs/heads/{}", t.hash, t.branch);
            git::run(repo, &["push", remote, &spec])?;
            // Recreate the remote-tracking ref so the graph shows it again without a fetch.
            git::run(
                repo,
                &[
                    "update-ref",
                    &format!("refs/remotes/{remote}/{}", t.branch),
                    &t.hash,
                ],
            )?;
            Ok(format!("Restored {remote}/{}", t.branch))
        }
        _ => Err("Unknown branch kind".into()),
    }
}

/// `git fetch --all --prune`, so that branches deleted on remotes disappear.
pub fn fetch(repo: &Path) -> Result<String, String> {
    git::run(repo, &["fetch", "--all", "--prune"])
}
