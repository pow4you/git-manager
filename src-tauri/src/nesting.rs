//! Parent branches, to any depth: an epic with feature branches under it, each of which can
//! have branches of its own. A branch's parent is stored as `branch.<name>.gm-parent` in the
//! repository's own git config, so `git branch -m` carries it along and deleting the branch
//! drops it. The commit plan (`commit_plan::placement`) picks the branch each commit belongs on,
//! unless that is turned off for the checked-out branch with `branch.<name>.gm-branch-off false`.

use std::fs;



const PARENT: &str = "gm-parent";
const BRANCH_OFF: &str = "gm-branch-off";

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

fn local_exists(repo: &Path, name: &str) -> bool {
    rev(repo, &format!("refs/heads/{name}")).is_some()
}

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
/// A commit of what is staged, on HEAD, without touching the index or any ref.
fn draft_of_index(repo: &Path, message: &str) -> Result<String, String> {
    let git_dir = PathBuf::from(git::run(repo, &["rev-parse", "--absolute-git-dir"])?.trim());
    let copy = git_dir.join("git-manager-suggest-index");
    fs::copy(git_dir.join("index"), &copy).map_err(|e| e.to_string())?;
    let arg = copy.to_string_lossy().into_owned();
    let tree = git::run_env(repo, &["write-tree"], &[("GIT_INDEX_FILE", arg.as_str())]);
    let _ = fs::remove_file(&copy);
    commit_tree(repo, tree?.trim(), &["HEAD"], message, None)
}

/// Record each new branch as a child of the checked-out branch, when that one has children
/// (an epic) and lets the auto brancher pick branches.
pub fn adopt_if_branching_off(repo: &Path, parent: &str, names: &BTreeSet<String>) {
    let nest = load(repo);
    if nest.branches_off(parent) && !nest.children(parent).is_empty() {
        for n in names.iter().filter(|n| n.as_str() != parent) {
            let _ = set_parent(repo, n, Some(parent));
        }
    }
}
