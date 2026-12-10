//! Parent branches, to any depth: an epic with feature branches under it, each of which can
//! have branches of its own. A branch's parent is stored as `branch.<name>.gm-parent` in the
//! repository's own git config, so `git branch -m` carries it along and deleting the branch
//! drops it. For every commit the auto brancher picks the branch it belongs on, unless that is
//! turned off for the checked-out branch with `branch.<name>.gm-branch-off false`.

use std::collections::{BTreeMap, BTreeSet, HashMap};
use std::fs;
use std::path::{Path, PathBuf};

use serde::Serialize;

use crate::reshape::{current_branch, ensure_idle, rev};
use crate::resplit::{commit_tree, merge_trees};
use crate::undo::{self, RefChange};
use crate::{autosplit, branching, changes, git};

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
    pub fn children(&self, branch: &str) -> Vec<String> {
        self.parents
            .iter()
            .filter(|(_, p)| p.as_str() == branch)
            .map(|(c, _)| c.clone())
            .collect()
    }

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

/// Where the auto brancher would put the staged changes, when not on the checked-out branch.
#[derive(Serialize, Debug, Clone, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct CommitTarget {
    /// The checked-out branch the commit would otherwise go on.
    pub head: String,
    pub branch: String,
    /// An open child branch the changes build on, rather than a new branch.
    pub existing: bool,
    /// A new branch: where it starts (the checked-out branch, its parent or the default branch).
    pub start: String,
    /// A new branch: the parent branch it goes under, if any.
    pub parent: Option<String>,
    pub reason: String,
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

fn staged_anything(repo: &Path) -> bool {
    git::run_status(repo, &["diff", "--cached", "--quiet"]).is_ok_and(|(code, _)| code == 1)
}

fn commits_in(repo: &Path, range: &str) -> Result<Vec<String>, String> {
    let out = git::run(
        repo,
        &["rev-list", "--reverse", "--no-merges", "-n", "50", range],
    )?;
    Ok(out
        .lines()
        .map(str::trim)
        .filter(|h| !h.is_empty())
        .map(str::to_string)
        .collect())
}

/// Which branch the staged changes belong on, by the auto brancher's rules (a change builds
/// on a commit when it uses a name the commit adds, edits what it changed, or touches the
/// lines next to its edits). None means the checked-out branch:
///
/// - it builds on the branch's own commits (those since its parent, or since the default
///   branch; on the default branch, those not pushed yet);
/// - or it builds on nothing and the branch has neither commits of its own nor children: its
///   first story.
///
/// Otherwise an open child branch it builds on, or a new branch: under the checked-out branch
/// when that one has children, next to it (under its parent, from the parent's tip) when it is
/// a feature with work of its own, or a new top-level branch from the default branch.
pub fn commit_target(repo: &Path, message: &str) -> Result<Option<CommitTarget>, String> {
    let Ok(head) = current_branch(repo) else {
        return Ok(None);
    };
    let nest = load(repo);
    let subject = message.lines().next().unwrap_or_default().trim();
    if !nest.branches_off(&head) || subject.is_empty() || !staged_anything(repo) {
        return Ok(None);
    }
    let info = crate::branches::list(repo)?;
    let default = info.default_branch.clone();
    let on_default = default.as_deref() == Some(head.as_str());
    let parent = info.parents.get(&head).cloned();
    let kids: Vec<String> = info
        .parents
        .iter()
        .filter(|(_, p)| **p == head)
        .map(|(c, _)| c.clone())
        .collect();

    // The branch's own commits.
    let own_base = if on_default {
        info.branches
            .iter()
            .find(|b| b.kind == "local" && b.branch == head)
            .and_then(|b| b.upstream.clone())
            .map(|u| format!("refs/remotes/{u}"))
    } else {
        parent
            .clone()
            .or_else(|| default.clone())
            .map(|b| format!("refs/heads/{b}"))
    };
    let own = match &own_base {
        Some(b) => commits_in(repo, &format!("{b}..HEAD")).unwrap_or_default(),
        None => Vec::new(),
    };

    let draft = draft_of_index(repo, message)?;
    let mut commits = own.clone();
    let mut owner: HashMap<String, String> = HashMap::new();
    for kid in &kids {
        for h in commits_in(repo, &format!("HEAD..refs/heads/{kid}"))? {
            owner.insert(h.clone(), kid.clone());
            commits.push(h);
        }
    }
    commits.push(draft.clone());
    let sets = autosplit::suggest_branches(repo, &commits)?;
    let mine: Vec<String> = sets
        .into_iter()
        .find(|s| s.commits.contains(&draft))
        .map(|s| s.commits)
        .unwrap_or_default();
    if let Some(k) = mine.iter().find_map(|c| owner.get(c)) {
        return Ok(Some(CommitTarget {
            head: head.clone(),
            branch: k.clone(),
            existing: true,
            start: k.clone(),
            parent: Some(head.clone()),
            reason: format!("It builds on what {k} changes."),
        }));
    }
    if mine.iter().any(|c| own.contains(c)) {
        return Ok(None);
    }
    if own.is_empty() && kids.is_empty() && !on_default {
        return Ok(None);
    }
    let name = branching::unique(repo, &branching::name_for(repo, subject));
    let (start, under, reason) = if !kids.is_empty() {
        (
            head.clone(),
            Some(head.clone()),
            format!(
                "It does not build on {head} or its open branches, so it starts a new branch under {head}."
            ),
        )
    } else if on_default {
        (
            head.clone(),
            None,
            format!("It does not build on the unpushed work on {head}, so it starts a new branch."),
        )
    } else if let Some(p) = parent {
        (
            p.clone(),
            Some(p.clone()),
            format!(
                "It does not build on the work on {head}, so it starts a new branch next to it, under {p}."
            ),
        )
    } else {
        let from = default.unwrap_or_else(|| head.clone());
        (
            from.clone(),
            None,
            format!(
                "It does not build on the work on {head}, so it starts a new branch from {from}."
            ),
        )
    };
    Ok(Some(CommitTarget {
        head,
        branch: name,
        existing: false,
        start,
        parent: under,
        reason,
    }))
}

/// Commit what is staged on another branch and switch to it: `branch` as it is, or, with
/// `new`, a new branch cut from `new.0` and put under `new.1`. A new branch cut from the
/// checked-out one is a plain `switch -c` and commit. Otherwise the commit is made in memory
/// on the branch's tip, the staged files go back to how HEAD has them, and the switch follows;
/// unstaged changes elsewhere come along, as with any switch.
pub fn commit_to_branch(
    repo: &Path,
    branch: &str,
    message: &str,
    new: Option<(&str, Option<&str>)>,
) -> Result<String, String> {
    let head = current_branch(repo).map_err(|_| "Switch to a branch first.".to_string())?;
    if let Some((start, under)) = new
        && start == head
    {
        let hash = changes::commit_to_new_branch(repo, branch, message)?;
        if let Some(p) = under {
            set_parent(repo, branch, Some(p))?;
        }
        return Ok(hash);
    }
    ensure_idle(repo)?;
    if message.trim().is_empty() {
        return Err("Write a commit message first".into());
    }
    if !staged_anything(repo) {
        return Err("Nothing is staged.".into());
    }
    let tref = format!("refs/heads/{branch}");
    let tip = match new {
        Some((start, _)) => {
            if let Some(p) = crate::commits::branch_name_problem(repo, branch, None) {
                return Err(p);
            }
            rev(repo, &format!("refs/heads/{start}"))
                .ok_or(format!("{start} is not a local branch."))?
        }
        None => rev(repo, &tref).ok_or(format!("{branch} is not a local branch."))?,
    };
    // The ref's value before: none for a new branch.
    let before = if new.is_some() {
        String::new()
    } else {
        tip.clone()
    };
    let staged: Vec<String> = git::run(
        repo,
        &[
            "-c",
            "core.quotepath=off",
            "diff",
            "--cached",
            "--name-only",
            "--no-renames",
        ],
    )?
    .lines()
    .filter(|l| !l.is_empty())
    .map(str::to_string)
    .collect();
    let mut args = vec![
        "-c",
        "core.quotepath=off",
        "diff",
        "--name-only",
        "--no-renames",
        "--",
    ];
    args.extend(staged.iter().map(String::as_str));
    let mixed: Vec<String> = git::run(repo, &args)?
        .lines()
        .filter(|l| !l.is_empty())
        .map(str::to_string)
        .collect();
    if !mixed.is_empty() {
        return Err(format!(
            "{} also {} unstaged changes. Stage them too, or commit to {head}.",
            mixed.iter().take(5).cloned().collect::<Vec<_>>().join(", "),
            if mixed.len() == 1 { "has" } else { "have" }
        ));
    }
    let draft = draft_of_index(repo, message)?;
    let head_hash = rev(repo, "HEAD").ok_or("There is no commit yet.")?;
    let tree = match merge_trees(repo, &tip, &draft, Some(&head_hash))? {
        Ok(t) => t,
        Err(files) => {
            return Err(format!(
                "The staged changes conflict with {branch} in {}. Commit them to {head}, or to a new branch.",
                files.join(", ")
            ));
        }
    };
    let commit = commit_tree(repo, &tree, &[&tip], message, None)?;
    let label = if new.is_some() {
        format!("Commit on the new branch {branch}")
    } else {
        format!("Commit on {branch}")
    };
    git::run(
        repo,
        &[
            "update-ref",
            "-m",
            &format!("git-manager: {label}"),
            &tref,
            &commit,
            &before,
        ],
    )?;
    let mut restore = vec!["restore", "--source=HEAD", "--staged", "--worktree", "--"];
    restore.extend(staged.iter().map(String::as_str));
    let moved = git::run(repo, &restore).and_then(|_| git::run(repo, &["switch", "-q", branch]));
    if let Err(e) = moved {
        // Put everything back as it was: the branch, and the staged files from the draft.
        if new.is_some() {
            let _ = git::run(repo, &["update-ref", "-d", &tref, &commit]);
        } else {
            let _ = git::run(repo, &["update-ref", &tref, &tip, &commit]);
        }
        let mut back = vec![
            "restore",
            "--source",
            draft.as_str(),
            "--staged",
            "--worktree",
            "--",
        ];
        back.extend(staged.iter().map(String::as_str));
        let _ = git::run(repo, &back);
        return Err(format!("Could not switch to {branch}: {e}"));
    }
    undo::record(
        repo,
        &label,
        vec![RefChange::branch(
            branch,
            new.is_none().then_some(tip),
            Some(commit.clone()),
        )],
    )?;
    if let Some((_, Some(p))) = new {
        set_parent(repo, branch, Some(p))?;
    }
    Ok(commit)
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
