//! Parent branches, to any depth: an epic with feature branches under it, each of which can
//! have branches of its own. A branch's parent is stored as `branch.<name>.gm-parent` in the
//! repository's own git config, so `git branch -m` carries it along and deleting the branch
//! drops it. The commit plan (`commit_plan::placement`) picks the branch each commit belongs on,
//! unless that is turned off for the checked-out branch with `branch.<name>.gm-branch-off false`.

use std::collections::BTreeMap;
use std::path::Path;

use crate::git;
use crate::reshape::rev;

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
    fn ancestors(&self, branch: &str) -> Vec<String> {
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
pub fn load(repo: &Path) -> Nesting {
    let mut n = Nesting::default();
    let pattern = format!(r"^branch\..*\.({PARENT}|{BRANCH_OFF})$");
    let Some(out) = git::try_run(repo, &["config", "--local", "--get-regexp", &pattern]) else {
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
fn local_exists(repo: &Path, name: &str) -> bool {
    rev(repo, &format!("refs/heads/{name}")).is_some()
}

/// Set `branch.<branch>.<var>` in the local config, or unset it with None (unsetting a key
/// that is not set is fine).
fn config_set(repo: &Path, branch: &str, var: &str, value: Option<&str>) -> Result<(), String> {
    let key = format!("branch.{branch}.{var}");
    match value {
        Some(v) => git::run(repo, &["config", "--local", &key, v]).map(|_| ()),
        // Exit code 5: it was not set.
        None => match git::run_status(repo, &["config", "--local", "--unset", &key])? {
            (0 | 5, _) => Ok(()),
            (_, out) => Err(out),
        },
    }
}

/// Put `branch` under `parent`, or back at the top with None.
pub fn set_parent(repo: &Path, branch: &str, parent: Option<&str>) -> Result<(), String> {
    if !local_exists(repo, branch) {
        return Err(format!("{branch} is not a local branch."));
    }
    if let Some(p) = parent {
        if p == branch {
            return Err(format!("{branch} cannot be its own parent."));
        }
        if !local_exists(repo, p) {
            return Err(format!("{p} is not a local branch."));
        }
        if load(repo).ancestors(p).iter().any(|a| a == branch) {
            return Err(format!(
                "{p} is under {branch} already; putting {branch} under it would make a loop."
            ));
        }
    }
    config_set(repo, branch, PARENT, parent)
}

/// Choose whether commits on `branch` start child branches; None goes back to the default.
pub fn set_branch_off(repo: &Path, branch: &str, on: Option<bool>) -> Result<(), String> {
    if !local_exists(repo, branch) {
        return Err(format!("{branch} is not a local branch."));
    }
    let value = on.map(|b| if b { "true" } else { "false" });
    config_set(repo, branch, BRANCH_OFF, value)
}
