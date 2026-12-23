//! Branch cleanup: find merged and stale branches, delete them, restore them on request.


use serde::{Deserialize, Serialize};

use crate::core::git;
use crate::core::repo_ctx::RepoCtx;
use crate::services::branches::{self, BranchInfo};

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
    /// The parent branch, when it is merged into that and not into the default branch.
    pub merged_parent: Option<String>,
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

/// Local and remote branches that are merged (see [`branches::Branch::merged`]), or have had no
/// commits since `stale_days` before `now` (unix seconds).
pub fn candidates(ctx: &RepoCtx, stale_days: i64, now: i64) -> Result<Candidates, String> {
    let info = branches::list(ctx)?;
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
            merged_parent: b.merged_parent.clone(),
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
/// be merged in `info`, as [`candidates`] lists it; a remote one is deleted with a leased
/// `git push --delete`.
fn delete_one(ctx: &RepoCtx, info: &BranchInfo, t: &Target) -> Result<String, String> {
    match (&*t.kind, &t.remote) {
        ("local", _) => {
            let full = format!("refs/heads/{}", t.branch);
            let tip = ctx.rev(&full).ok_or("Branch no longer exists")?;
            if tip != t.hash {
                return Err(
                    "Branch has new commits since the list was loaded; refresh first".into(),
                );
            }
            // `git branch -d` only checks against HEAD or the upstream, so check it ourselves
            // and then delete with -D.
            if !info.branches.iter().any(|b| b.full_ref == full && b.hash == t.hash && b.merged) {
                return Err("Not merged into the default branch or its parent branch; not deleting".into());
            }
            let _lane = ctx.write_lane();
            let label = format!("Delete branch {}", t.branch);
            crate::services::undo::timeline::operation(ctx, &label, || ctx.run(&["branch", "-D", &t.branch]))?;
            let _ = crate::services::undo::archive::keep_branch(ctx, &t.branch, &t.hash, None);
            Ok(format!(
                "Deleted {} (was {})",
                t.branch,
                git::short_sha(&t.hash)
            ))
        }
        ("remote", Some(remote)) => {
            // The lease makes the push fail if someone moved the branch in the meantime.
            let lease = format!("--force-with-lease=refs/heads/{}:{}", t.branch, t.hash);
            ctx.run(&["push", &lease, remote, "--delete", &t.branch])?;
            let _ = crate::services::undo::archive::keep_branch(ctx, &t.branch, &t.hash, Some(remote));
            Ok(format!("Deleted {remote}/{}", t.branch))
        }
        _ => Err("Unknown branch kind".into()),
    }
}

/// Delete each target, one outcome per target; a failure does not stop the rest. What is merged
/// is read once, before the first one goes: a branch stays merged when the parent that has all
/// of it is deleted too, because that one is merged itself.
pub fn delete(ctx: &RepoCtx, targets: &[Target]) -> Vec<Outcome> {
    let info = branches::list(ctx);
    targets
        .iter()
        .map(|t| {
            let deleted = info.as_ref().map_err(String::clone).and_then(|info| delete_one(ctx, info, t));
            Outcome {
                target: t.clone(),
                ok: deleted.is_ok(),
                message: deleted.unwrap_or_else(|e| e),
            }
        })
        .collect()
}

/// Recreate a deleted branch at the tip it had (pushing it again for a remote branch).
pub fn restore(ctx: &RepoCtx, t: &Target) -> Result<String, String> {
    match (&*t.kind, &t.remote) {
        ("local", _) => {
            let _lane = ctx.write_lane();
            ctx.run(&["branch", &t.branch, &t.hash])?;
            Ok(format!("Restored {}", t.branch))
        }
        ("remote", Some(remote)) => {
            let spec = format!("{}:refs/heads/{}", t.hash, t.branch);
            ctx.run(&["push", remote, &spec])?;
            let _lane = ctx.write_lane();
            // Recreate the remote-tracking ref so the graph shows it again without a fetch.
            ctx.run(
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
