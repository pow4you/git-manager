//! Parent branches, to any depth: an epic with feature branches under it, each of which can
//! have branches of its own. A branch's parent is stored as `branch.<name>.gm-parent` in the
//! repository's own git config, so `git branch -m` carries it along and deleting the branch
//! drops it. The commit plan (`commit_plan::placement`) picks the branch each commit belongs on,
//! unless that is turned off for the checked-out branch with `branch.<name>.gm-branch-off false`.

use std::collections::BTreeMap;

use crate::core::repo_ctx::RepoCtx;

/// The branch config key (`branch.<name>.gm-parent`) that holds a branch's parent.
const PARENT: &str = "gm-parent";
/// The branch config key (`branch.<name>.gm-branch-off`) that turns child branches off.
const BRANCH_OFF: &str = "gm-branch-off";

/// The parent branches and branch-off choices of one repository, as read from its config.
#[derive(Debug, Default, Clone, PartialEq)]
pub struct Nesting {
    /// Child to parent, as stored; the parent may no longer exist.
    pub parents: BTreeMap<String, String>,
    /// Explicit choices of whether commits start child branches.
    pub branch_off: BTreeMap<String, bool>,
}

impl Nesting {
    /// Whether the auto brancher picks the branch for commits made on `branch`; on unless
    /// turned off for it.
    pub fn branches_off(&self, branch: &str) -> bool {
        self.branch_off.get(branch).copied().unwrap_or(true)
    }

    /// `branch` and everything above it, nearest first; stops at a loop.
    pub fn ancestors(&self, branch: &str) -> Vec<String> {
        let mut out: Vec<String> = Vec::new();
        let mut at = branch;
        while let Some(p) = self.parents.get(at) {
            if out.iter().any(|x| x == p) || p == branch {
                break;
            }
            out.push(p.clone());
            at = p;
        }
        out
    }
}

/// Read every branch's parent and branch-off choice from the repository's local config.
pub fn load(ctx: &RepoCtx) -> Nesting {
    let mut n = Nesting::default();
    let pattern = format!(r"^branch\..*\.({PARENT}|{BRANCH_OFF})$");
    let Some(out) = ctx.try_run(&["config", "--local", "--get-regexp", &pattern]) else {
        return n; // exit code 1: none set
    };
    for line in out.lines() {
        let Some((key, value)) = line.split_once(' ') else {
            continue;
        };
        // The branch name sits between "branch." and the last dot; git lowercases only the
        // variable name.
        let Some((name, var)) = key.strip_prefix("branch.").and_then(|k| k.rsplit_once('.')) else {
            continue;
        };
        match var {
            PARENT => {
                n.parents.insert(name.to_string(), value.trim().to_string());
            }
            BRANCH_OFF => {
                n.branch_off
                    .insert(name.to_string(), value.trim() == "true");
            }
            _ => {}
        }
    }
    n
}

/// Whether `refs/heads/<name>` exists.
fn local_exists(ctx: &RepoCtx, name: &str) -> bool {
    ctx.rev(&format!("refs/heads/{name}")).is_some()
}

/// Set `branch.<branch>.<var>` in the local config, or unset it with None (unsetting a key
/// that is not set is fine).
fn config_set(ctx: &RepoCtx, branch: &str, var: &str, value: Option<&str>) -> Result<(), String> {
    let key = format!("branch.{branch}.{var}");
    match value {
        Some(v) => ctx.run(&["config", "--local", &key, v]).map(|_| ()),
        // Exit code 5: it was not set.
        None => match ctx.run_status(&["config", "--local", "--unset", &key])? {
            (0 | 5, _) => Ok(()),
            (_, out) => Err(out),
        },
    }
}

/// Put `branch` under `parent`, or back at the top with None.
pub fn set_parent(ctx: &RepoCtx, branch: &str, parent: Option<&str>) -> Result<(), String> {
    let _lane = ctx.write_lane();
    if !local_exists(ctx, branch) {
        return Err(format!("{branch} is not a local branch."));
    }
    if let Some(p) = parent {
        if p == branch {
            return Err(format!("{branch} cannot be its own parent."));
        }
        if !local_exists(ctx, p) {
            return Err(format!("{p} is not a local branch."));
        }
        if load(ctx).ancestors(p).iter().any(|a| a == branch) {
            return Err(format!(
                "{p} is under {branch} already; putting {branch} under it would make a loop."
            ));
        }
    }
    config_set(ctx, branch, PARENT, parent)
}

/// Choose whether commits on `branch` start child branches; None goes back to the default.
pub fn set_branch_off(ctx: &RepoCtx, branch: &str, on: Option<bool>) -> Result<(), String> {
    let _lane = ctx.write_lane();
    if !local_exists(ctx, branch) {
        return Err(format!("{branch} is not a local branch."));
    }
    let value = on.map(|b| if b { "true" } else { "false" });
    config_set(ctx, branch, BRANCH_OFF, value)
}
