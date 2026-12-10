//! Resplit: copy the commits of one branch onto several new branches cut from a base, without
//! touching the work tree.
//!
//! Each commit is cherry-picked in memory: `git merge-tree --write-tree` computes the tree
//! (or reports the conflicting files) and `git commit-tree` writes a commit with the original
//! author, date and message. A commit whose parent already is the new branch tip is reused as
//! it is. Only when every branch applies cleanly are the refs created, in one `update-ref`
//! transaction, and the operation recorded for Undo.
//!
//! Optionally each new branch is then merged into a target branch (usually main) with a merge
//! commit, in board order and in memory. The merges stop at the first conflict; the branches and
//! the merges before it land together as one undoable operation.
//!
//! Or the commits are moved off the source branch: it goes back to where it left the base. This
//! is how commits that landed on a protected branch (main, testing) end up on their own branches.

use std::collections::{HashMap, HashSet};
use std::path::Path;

use serde::{Deserialize, Serialize};

use crate::reshape::{PlanCommit, current_branch, ensure_clean, ensure_idle, rev};
use crate::undo::{self, RefChange};
use crate::{branches, git, merge};

#[derive(Serialize, Debug)]
#[serde(rename_all = "camelCase")]
pub struct Source {
    pub branch: String,
    /// Ref the new branches are cut from, as given or chosen (e.g. `origin/main`).
    pub base_ref: String,
    /// Its current commit; `create` refuses if the base moved in the meantime.
    pub base: String,
    pub base_subject: String,
    /// Commits of `branch` that are not on the base, oldest first.
    pub commits: Vec<PlanCommit>,
    /// A branch name for each commit by the repository's naming rule, in the same order.
    pub names: Vec<String>,
    pub checked_out: bool,
}

#[derive(Deserialize, Debug, Clone)]
#[serde(rename_all = "camelCase")]
pub struct Group {
    pub name: String,
    /// Commits for this branch; they are applied in the source branch's order.
    pub commits: Vec<String>,
}

#[derive(Serialize, Debug, Clone, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct Conflict {
    pub hash: String,
    pub subject: String,
    pub files: Vec<String>,
}

#[derive(Serialize, Debug, Clone)]
#[serde(rename_all = "camelCase")]
pub struct GroupPreview {
    pub name: String,
    /// Something wrong with the branch name.
    pub problem: Option<String>,
    /// First commit that does not apply on top of the previous ones.
    pub conflict: Option<Conflict>,
    /// Tip the new branch would get.
    #[serde(skip)]
    pub tip: Option<String>,
}

/// Author identity and message of a commit, read from the raw object.
struct CommitData {
    name: String,
    email: String,
    date: String,
    message: String,
    parents: Vec<String>,
}

fn read_commit(repo: &Path, hash: &str) -> Result<CommitData, String> {
    let raw = git::run(repo, &["cat-file", "commit", hash])?;
    let (head, message) = raw.split_once("\n\n").unwrap_or((raw.as_str(), ""));
    let mut data = CommitData {
        name: String::new(),
        email: String::new(),
        date: String::new(),
        message: message.to_string(),
        parents: Vec::new(),
    };
    for line in head.lines() {
        if let Some(p) = line.strip_prefix("parent ") {
            data.parents.push(p.trim().to_string());
        } else if let Some(a) = line.strip_prefix("author ") {
            // "Name <email> 1700000000 +0100"
            if let (Some(lt), Some(gt)) = (a.find('<'), a.rfind('>')) {
                data.name = a[..lt].trim().to_string();
                data.email = a[lt + 1..gt].to_string();
                data.date = a[gt + 1..].trim().to_string();
            }
        }
    }
    Ok(data)
}

/// Write a commit object. `author` keeps the original identity and date when copying.
pub(crate) fn commit_tree(
    repo: &Path,
    tree: &str,
    parents: &[&str],
    message: &str,
    author: Option<(&str, &str, &str)>,
) -> Result<String, String> {
    let mut args = vec!["commit-tree", tree];
    for p in parents {
        args.push("-p");
        args.push(p);
    }
    args.extend(["-F", "-"]);
    let env: Vec<(&str, &str)> = match author {
        Some((name, email, date)) => vec![
            ("GIT_AUTHOR_NAME", name),
            ("GIT_AUTHOR_EMAIL", email),
            ("GIT_AUTHOR_DATE", date),
        ],
        None => Vec::new(),
    };
    Ok(
        git::run_with_input_env(repo, &args, message.as_bytes(), &env)?
            .trim()
            .to_string(),
    )
}

/// Merge `theirs` into `ours` in memory (with `base` as merge base if given). Returns the
/// resulting tree, or the conflicting files.
pub(crate) fn merge_trees(
    repo: &Path,
    ours: &str,
    theirs: &str,
    base: Option<&str>,
) -> Result<Result<String, Vec<String>>, String> {
    let base_arg = base.map(|b| format!("--merge-base={b}"));
    let mut args = vec!["merge-tree", "--write-tree", "--name-only", "--no-messages"];
    if let Some(b) = &base_arg {
        args.push(b);
    }
    args.extend([ours, theirs]);
    let (code, out) = git::run_status(repo, &args)?;
    let mut lines = out.lines();
    let tree = lines.next().unwrap_or_default().trim().to_string();
    if code == 0 {
        return Ok(Ok(tree));
    }
    let mut files: Vec<String> = Vec::new();
    for l in lines {
        if l.is_empty() {
            break;
        }
        if !files.iter().any(|f| f == l) {
            files.push(l.to_string());
        }
    }
    Ok(Err(files))
}

/// Copy `hash` onto `onto`. Returns the new commit, or the conflicting files.
pub(crate) fn pick(
    repo: &Path,
    hash: &str,
    onto: &str,
) -> Result<Result<String, Vec<String>>, String> {
    let c = read_commit(repo, hash)?;
    let parent = c
        .parents
        .first()
        .ok_or("Root commits cannot be moved to another branch.")?;
    if parent == onto {
        return Ok(Ok(hash.to_string()));
    }
    let tree = match merge_trees(repo, onto, hash, Some(parent))? {
        Ok(t) => t,
        Err(files) => return Ok(Err(files)),
    };
    let new = commit_tree(
        repo,
        &tree,
        &[onto],
        &c.message,
        Some((&c.name, &c.email, &c.date)),
    )?;
    Ok(Ok(new))
}

fn resolve_base(repo: &Path, base: Option<&str>) -> Result<String, String> {
    if let Some(b) = base {
        return Ok(b.to_string());
    }
    let info = branches::list(repo)?;
    info.default_remote_branch
        .or(info.default_branch)
        .ok_or_else(|| "Could not tell the default branch; choose a base.".to_string())
}

pub fn load(repo: &Path, branch: &str, base: Option<&str>) -> Result<Source, String> {
    let base_ref = resolve_base(repo, base)?;
    let base_hash =
        rev(repo, &format!("{base_ref}^{{commit}}")).ok_or(format!("{base_ref} not found."))?;
    let tip = rev(repo, &format!("refs/heads/{branch}"))
        .ok_or(format!("{branch} is not a local branch."))?;
    let fork = git::run(repo, &["merge-base", &base_hash, &tip])
        .map_err(|_| format!("{branch} and {base_ref} have no common history."))?
        .trim()
        .to_string();
    let out = git::run(
        repo,
        &[
            "log",
            "--reverse",
            "--format=%H%x1f%P%x1f%an%x1f%at%x1f%B%x1e",
            &format!("{fork}..{tip}"),
        ],
    )?;
    let mut commits = Vec::new();
    for rec in git::records(&out, '\x1e') {
        let f: Vec<&str> = rec.splitn(5, '\x1f').collect();
        if f.len() < 5 {
            continue;
        }
        if f[1].split_whitespace().count() > 1 {
            return Err(format!(
                "{branch} contains merge commits since it left {base_ref}; resplit only works on a straight line of commits."
            ));
        }
        let message = f[4].trim_end().to_string();
        commits.push(PlanCommit {
            hash: f[0].to_string(),
            subject: message.lines().next().unwrap_or("").to_string(),
            message,
            author: f[2].to_string(),
            time: f[3].parse().unwrap_or(0),
        });
    }
    if commits.is_empty() {
        return Err(format!(
            "{branch} has no commits that are not on {base_ref}."
        ));
    }
    let base_subject = git::run(repo, &["log", "-1", "--format=%s", &base_hash])?
        .trim()
        .to_string();
    let names = commits
        .iter()
        .map(|c| crate::branching::name_for(repo, &c.subject))
        .collect();
    Ok(Source {
        branch: branch.to_string(),
        base_ref,
        base: base_hash,
        base_subject,
        commits,
        names,
        checked_out: current_branch(repo).ok().as_deref() == Some(branch),
    })
}

fn name_problem(repo: &Path, name: &str, seen: &HashSet<String>) -> Option<String> {
    if name.trim().is_empty() {
        return Some("Give the branch a name.".into());
    }
    if git::run(repo, &["check-ref-format", "--branch", name]).is_err() || name.starts_with('-') {
        return Some(format!("\"{name}\" is not a valid branch name."));
    }
    if rev(repo, &format!("refs/heads/{name}")).is_some() {
        return Some(format!("A branch named {name} already exists."));
    }
    if seen.contains(name) {
        return Some(format!("{name} is used twice."));
    }
    None
}

/// Order each group's commits like the source branch and check that every commit belongs to
/// the source and is used at most once. Groups without commits are left out.
fn normalize(source: &Source, groups: &[Group]) -> Result<Vec<Group>, String> {
    let order: HashMap<&str, usize> = source
        .commits
        .iter()
        .enumerate()
        .map(|(i, c)| (c.hash.as_str(), i))
        .collect();
    let mut used = HashSet::new();
    let mut out = Vec::new();
    for g in groups {
        let mut commits = g.commits.clone();
        for c in &commits {
            if !order.contains_key(c.as_str()) {
                return Err(format!(
                    "Commit {} is not on {} any more. Reload the board.",
                    &c[..c.len().min(8)],
                    source.branch
                ));
            }
            if !used.insert(c.clone()) {
                return Err(format!(
                    "Commit {} is assigned twice.",
                    &c[..c.len().min(8)]
                ));
            }
        }
        if commits.is_empty() {
            continue;
        }
        commits.sort_by_key(|c| order[c.as_str()]);
        out.push(Group {
            name: g.name.trim().to_string(),
            commits,
        });
    }
    Ok(out)
}

fn run_preview(
    repo: &Path,
    source: &Source,
    groups: &[Group],
) -> Result<Vec<GroupPreview>, String> {
    let subjects: HashMap<&str, &str> = source
        .commits
        .iter()
        .map(|c| (c.hash.as_str(), c.subject.as_str()))
        .collect();
    let mut seen = HashSet::new();
    let mut out = Vec::new();
    for g in groups {
        let problem = name_problem(repo, &g.name, &seen);
        seen.insert(g.name.clone());
        let mut tip = source.base.clone();
        let mut conflict = None;
        for c in &g.commits {
            match pick(repo, c, &tip)? {
                Ok(new) => tip = new,
                Err(files) => {
                    conflict = Some(Conflict {
                        hash: c.clone(),
                        subject: subjects.get(c.as_str()).unwrap_or(&"").to_string(),
                        files,
                    });
                    break;
                }
            }
        }
        out.push(GroupPreview {
            name: g.name.clone(),
            problem,
            tip: conflict.is_none().then_some(tip),
            conflict,
        });
    }
    Ok(out)
}

/// Check every proposed branch: name problems and the first commit that does not apply.
/// Writes commit objects but no refs.
pub fn preview(
    repo: &Path,
    branch: &str,
    base_ref: &str,
    groups: &[Group],
) -> Result<Vec<GroupPreview>, String> {
    let source = load(repo, branch, Some(base_ref))?;
    let groups = normalize(&source, groups)?;
    run_preview(repo, &source, &groups)
}

/// What happens after the new branches exist.
#[derive(Default)]
pub struct Finish<'a> {
    /// Delete the source branch (only when it is not checked out and every commit is placed).
    pub delete_source: bool,
    /// Merge each new branch into this branch with a merge commit, in board order.
    pub merge_into: Option<&'a str>,
    /// Move the commits off the source branch: it goes back to where it left the base.
    pub move_off: bool,
    /// Make the new branches child branches of the source, which is rebuilt from where it left
    /// the base as one merge commit per new branch, with the same files as before.
    pub into_children: bool,
}

pub fn create(
    repo: &Path,
    branch: &str,
    base_ref: &str,
    base: &str,
    groups: &[Group],
    finish: &Finish,
) -> Result<String, String> {
    let Finish {
        delete_source,
        merge_into,
        move_off,
        into_children,
    } = *finish;
    ensure_idle(repo)?;
    if into_children && (move_off || delete_source || merge_into.is_some()) {
        return Err(format!(
            "Making child branches of {branch} rebuilds it; it cannot also be deleted, moved or merged elsewhere."
        ));
    }
    if move_off && delete_source {
        return Err(format!(
            "Either delete {branch} or move the commits off it, not both."
        ));
    }
    if move_off && merge_into.is_some_and(|t| t.trim() == branch) {
        return Err(format!(
            "Merging the new branches back into {branch} while moving the commits off it would undo the move."
        ));
    }
    let source = load(repo, branch, Some(base_ref))?;
    if source.base != base {
        return Err(format!(
            "{base_ref} moved since the board was loaded. Reload it."
        ));
    }
    let groups = normalize(&source, groups)?;
    if groups.is_empty() {
        return Err("Put at least one commit on a new branch.".into());
    }
    let assigned: usize = groups.iter().map(|g| g.commits.len()).sum();
    let fork = git::run(
        repo,
        &["merge-base", &source.base, &format!("refs/heads/{branch}")],
    )?
    .trim()
    .to_string();
    if move_off {
        if assigned < source.commits.len() {
            return Err(format!(
                "Some commits of {branch} are not on a new branch; moving them off {branch} would drop them."
            ));
        }
        if let Some(remote) = pushed_to(repo, &source.commits[0].hash) {
            return Err(format!(
                "{remote} already has commits of {branch}; moving them off would rewrite pushed history."
            ));
        }
        if source.checked_out {
            let touched = changed_files(repo, &fork, &format!("refs/heads/{branch}"));
            let dirty = dirty_files(repo);
            let both: Vec<&String> = dirty.iter().filter(|f| touched.contains(*f)).collect();
            if !both.is_empty() {
                return Err(format!(
                    "Uncommitted changes in {} touch files these commits change. Commit or stash them first.",
                    both.iter()
                        .take(5)
                        .map(|s| s.as_str())
                        .collect::<Vec<_>>()
                        .join(", ")
                ));
            }
        }
    }
    if into_children {
        if assigned < source.commits.len() {
            return Err(format!(
                "Some commits of {branch} are not on a new branch; rebuilding {branch} from its children would drop them."
            ));
        }
        if let Some(remote) = pushed_to(repo, &source.commits[0].hash) {
            return Err(format!(
                "{remote} already has commits of {branch}; rebuilding it would rewrite pushed history."
            ));
        }
    }
    if delete_source {
        if source.checked_out {
            return Err(format!(
                "{branch} is checked out, so it cannot be deleted. Switch to another branch or keep it."
            ));
        }
        if assigned < source.commits.len() {
            return Err(format!(
                "Some commits of {branch} are not on a new branch; deleting {branch} would drop them."
            ));
        }
    }
    let previews = run_preview(repo, &source, &groups)?;
    let mut problems = Vec::new();
    for p in &previews {
        if let Some(x) = &p.problem {
            problems.push(x.clone());
        }
        if let Some(c) = &p.conflict {
            problems.push(format!(
                "On {}, \"{}\" conflicts with the commits before it ({}).",
                p.name,
                c.subject,
                c.files.join(", ")
            ));
        }
    }
    if !problems.is_empty() {
        return Err(problems.join("\n"));
    }
    let source_tip = rev(repo, &format!("refs/heads/{branch}")).unwrap_or_default();
    if into_children {
        return into_children_of(repo, branch, &fork, &source_tip, &previews);
    }
    let mut script = String::new();
    let mut changes = Vec::new();
    for p in &previews {
        let tip = p.tip.clone().unwrap_or_default();
        script.push_str(&format!("create refs/heads/{} {tip}\n", p.name));
        changes.push(RefChange::branch(&p.name, None, Some(tip)));
    }
    if delete_source {
        script.push_str(&format!("delete refs/heads/{branch} {source_tip}\n"));
        changes.push(RefChange::branch(branch, Some(source_tip.clone()), None));
    }
    if move_off {
        if !source.checked_out {
            script.push_str(&format!("update refs/heads/{branch} {fork} {source_tip}\n"));
        }
        changes.push(RefChange::branch(
            branch,
            Some(source_tip.clone()),
            Some(fork.clone()),
        ));
    }
    let names: Vec<&str> = previews.iter().map(|p| p.name.as_str()).collect();
    let merges = match merge_into {
        Some(target) => Some(merge_all(repo, branch, target.trim(), &previews)?),
        None => None,
    };
    if let Some(m) = &merges
        && let Some(after) = &m.after
    {
        if !m.checked_out {
            script.push_str(&format!(
                "update refs/heads/{} {after} {}\n",
                m.target, m.before
            ));
        }
        changes.push(RefChange::branch(
            &m.target,
            Some(m.before.clone()),
            Some(after.clone()),
        ));
    }
    let label = match &merges {
        Some(m) if !m.merged.is_empty() => format!(
            "Resplit {branch} into {} and merge into {}",
            names.join(", "),
            m.target
        ),
        _ => format!("Resplit {branch} into {}", names.join(", ")),
    };
    let label = if move_off {
        format!("Move the commits of {branch} to {}", names.join(", "))
    } else {
        label
    };
    let reflog = format!("git-manager: {label}");
    // The checked-out source moves with the work tree first: `reset --keep` refuses rather than
    // overwrite anything, and then nothing else has happened yet.
    if move_off && source.checked_out {
        git::run(repo, &["reset", "--keep", "-q", &fork])?;
    }
    if let Err(e) = git::run_with_input(
        repo,
        &["update-ref", "-m", &reflog, "--stdin"],
        script.as_bytes(),
    ) {
        if move_off && source.checked_out {
            let _ = git::run(repo, &["reset", "--keep", "-q", &source_tip]);
        }
        return Err(e);
    }
    // The checked-out target moves with the work tree; it is clean, so this cannot conflict.
    let ff = match &merges {
        Some(m) if m.checked_out => m.after.as_deref(),
        _ => None,
    };
    let ff_error = ff.and_then(|tip| git::run(repo, &["merge", "--ff-only", "-q", tip]).err());
    if ff_error.is_some() {
        changes.pop();
    }
    undo::record(repo, &label, changes)?;
    let mut msg = if delete_source {
        format!("Created {} and deleted {branch}.", names.join(", "))
    } else if move_off {
        format!(
            "Created {} and moved the commits off {branch}, which is back at {}.",
            names.join(", "),
            &fork[..fork.len().min(8)]
        )
    } else {
        format!("Created {}.", names.join(", "))
    };
    if let Some(m) = &merges {
        msg.push(' ');
        msg.push_str(&m.summary(names.len()));
    }
    if let Some(e) = ff_error {
        msg.push_str(&format!(
            " {} could not be moved to the merges in the work tree: {e}",
            merges
                .as_ref()
                .map(|m| m.target.as_str())
                .unwrap_or_default()
        ));
    }
    Ok(msg)
}

/// Create the new branches as children of `branch` and rebuild `branch` from `fork` as a
/// merge commit per child, in board order. The result must have exactly the files `branch` had,
/// so a checked-out `branch` moves without touching the index or work tree.
fn into_children_of(
    repo: &Path,
    branch: &str,
    fork: &str,
    source_tip: &str,
    previews: &[GroupPreview],
) -> Result<String, String> {
    let mut tip = fork.to_string();
    for p in previews {
        let theirs = p.tip.clone().unwrap_or_default();
        match merge_trees(repo, &tip, &theirs, None)? {
            Ok(tree) => {
                let message = merge::default_message(
                    repo,
                    &format!("refs/heads/{}", p.name),
                    &p.name,
                    branch,
                );
                tip = commit_tree(repo, &tree, &[&tip, &theirs], &format!("{message}\n"), None)?;
            }
            Err(files) => {
                return Err(format!(
                    "{} conflicts with the branches merged before it ({}).",
                    p.name,
                    files.join(", ")
                ));
            }
        }
    }
    let tree_of = |c: &str| rev(repo, &format!("{c}^{{tree}}"));
    if tree_of(&tip) != tree_of(source_tip) {
        return Err(format!(
            "Rebuilt from these branches, {branch} would not have the same files as now. Put the commits back in their original order."
        ));
    }
    let names: Vec<&str> = previews.iter().map(|p| p.name.as_str()).collect();
    let label = format!("Make {} child branches of {branch}", names.join(", "));
    let mut script = String::new();
    let mut changes = Vec::new();
    for p in previews {
        let t = p.tip.clone().unwrap_or_default();
        script.push_str(&format!("create refs/heads/{} {t}\n", p.name));
        changes.push(RefChange::branch(&p.name, None, Some(t)));
    }
    script.push_str(&format!("update refs/heads/{branch} {tip} {source_tip}\n"));
    changes.push(RefChange::branch(
        branch,
        Some(source_tip.to_string()),
        Some(tip.clone()),
    ));
    git::run_with_input(
        repo,
        &[
            "update-ref",
            "-m",
            &format!("git-manager: {label}"),
            "--stdin",
        ],
        script.as_bytes(),
    )?;
    // Same tree, so a checked-out branch needs no reset: the index still matches.
    undo::record(repo, &label, changes)?;
    for n in &names {
        let _ = crate::nesting::set_parent(repo, n, Some(branch));
    }
    Ok(format!(
        "Created {} under {branch}, which is now a merge of each, with the same files.",
        names.join(", ")
    ))
}

/// `pick` that keeps the committer date as well, so a copy of a commit made with a chosen
/// (staggered) date keeps that date throughout.
fn pick_dated(repo: &Path, hash: &str, onto: &str) -> Result<Result<String, Vec<String>>, String> {
    let c = read_commit(repo, hash)?;
    let parent = c
        .parents
        .first()
        .ok_or("Root commits cannot be moved to another branch.")?;
    if parent == onto {
        return Ok(Ok(hash.to_string()));
    }
    let tree = match merge_trees(repo, onto, hash, Some(parent))? {
        Ok(t) => t,
        Err(files) => return Ok(Err(files)),
    };
    let committed = git::run(repo, &["show", "-s", "--format=%cd", "--date=raw", hash])?;
    let env = [
        ("GIT_AUTHOR_NAME", c.name.as_str()),
        ("GIT_AUTHOR_EMAIL", c.email.as_str()),
        ("GIT_AUTHOR_DATE", c.date.as_str()),
        ("GIT_COMMITTER_DATE", committed.trim()),
    ];
    let new = git::run_with_input_env(
        repo,
        &["commit-tree", &tree, "-p", onto, "-F", "-"],
        c.message.as_bytes(),
        &env,
    )?;
    Ok(Ok(new.trim().to_string()))
}

/// Put a chain of new commits on branches. The chain sits on `base`, the commit of the
/// checked-out `branch`, which has not moved onto it yet; `placements` lists each commit,
/// oldest first, with the new branch it goes to, or None to stay on `branch`. Each new branch
/// is cut from `base` and gets copies of its commits.
///
/// With `merge_back`, `branch` gets its own commits and then a merge commit per new branch, in
/// order; the work tree already holds every change, so only the branch and the index move.
/// Without, `branch` gets only its own commits and the changes of the others leave the work
/// tree (`reset --keep`, which refuses rather than overwrite anything). Everything is worked
/// out in memory first; nothing changes unless all of it applies.
pub fn place(
    repo: &Path,
    branch: &str,
    base: &str,
    placements: &[(String, Option<String>)],
    merge_back: bool,
) -> Result<String, String> {
    ensure_idle(repo)?;
    if current_branch(repo).ok().as_deref() != Some(branch) {
        return Err(format!("{branch} is no longer checked out."));
    }
    if rev(repo, "HEAD").as_deref() != Some(base) {
        return Err(format!(
            "{branch} moved in the meantime. Close the split and open it again."
        ));
    }
    let all = placements
        .last()
        .map(|p| p.0.clone())
        .ok_or("Nothing to commit.")?;
    let mut names: Vec<String> = Vec::new();
    for (_, b) in placements {
        if let Some(b) = b
            && !names.contains(b)
        {
            names.push(b.clone());
        }
    }
    let mut seen = HashSet::new();
    for n in &names {
        if let Some(p) = name_problem(repo, n, &seen) {
            return Err(p);
        }
        seen.insert(n.clone());
    }
    let subject = |h: &str| {
        read_commit(repo, h)
            .map(|c| c.message.lines().next().unwrap_or_default().to_string())
            .unwrap_or_default()
    };
    let mut tips: Vec<(String, String)> = Vec::new();
    for n in &names {
        let mut tip = base.to_string();
        for (c, _) in placements
            .iter()
            .filter(|(_, b)| b.as_deref() == Some(n.as_str()))
        {
            tip = pick_dated(repo, c, &tip)?.map_err(|files| {
                format!(
                    "On {n}, \"{}\" does not apply without commits that go elsewhere ({}). Put them on the same branch.",
                    subject(c),
                    files.join(", ")
                )
            })?;
        }
        tips.push((n.clone(), tip));
    }
    let mut tip = base.to_string();
    for (c, _) in placements.iter().filter(|(_, b)| b.is_none()) {
        tip = pick_dated(repo, c, &tip)?.map_err(|files| {
            format!(
                "On {branch}, \"{}\" does not apply without commits that go to new branches ({}). Put it on one of them.",
                subject(c),
                files.join(", ")
            )
        })?;
    }
    if merge_back {
        for (n, t) in &tips {
            let tree = merge_trees(repo, &tip, t, None)?.map_err(|files| {
                format!(
                    "Merging {n} back into {branch} conflicts in {}. Put the commits that touch them on one branch, or do not merge back.",
                    files.join(", ")
                )
            })?;
            let message = merge::default_message(repo, &format!("refs/heads/{n}"), n, branch);
            tip = commit_tree(repo, &tree, &[&tip, t], &format!("{message}\n"), None)?;
        }
    }

    let total = placements.len();
    let kept = placements.iter().filter(|p| p.1.is_none()).count();
    let list = names.join(", ");
    let made = format!(
        "Commit changes in {total} {}",
        if total == 1 { "part" } else { "parts" }
    );
    let mut create = String::new();
    let mut delete = String::new();
    let mut changes = Vec::new();
    for (n, t) in &tips {
        create.push_str(&format!("create refs/heads/{n} {t}\n"));
        delete.push_str(&format!("delete refs/heads/{n} {t}\n"));
        changes.push(RefChange::branch(n, None, Some(t.clone())));
    }
    // New branches first: they do not touch the work tree, and are easy to take back.
    git::run_with_input(
        repo,
        &[
            "update-ref",
            "-m",
            &format!("git-manager: {made} on {list}"),
            "--stdin",
        ],
        create.as_bytes(),
    )?;
    let delete_new = || {
        let _ = git::run_with_input(repo, &["update-ref", "--stdin"], delete.as_bytes());
    };
    if merge_back {
        // The work tree holds every change already: move the branch and the index only.
        if let Err(e) = git::run(repo, &["reset", "-q", &tip]) {
            delete_new();
            return Err(e);
        }
        changes.insert(
            0,
            RefChange::branch(branch, Some(base.to_string()), Some(tip.clone())),
        );
        undo::record_mixed(
            repo,
            &format!("{made} on {list} and merge into {branch}"),
            changes,
        )?;
    } else {
        // First as if every commit stayed here, then the others' changes leave the work tree.
        if let Err(e) = git::run(repo, &["reset", "-q", &all]) {
            delete_new();
            return Err(e);
        }
        if let Err(e) = git::run(repo, &["reset", "--keep", "-q", &tip]) {
            let _ = git::run(repo, &["reset", "-q", base]);
            delete_new();
            return Err(e);
        }
        undo::record_reset(
            repo,
            &made,
            RefChange::branch(branch, Some(base.to_string()), Some(all.clone())),
        )?;
        changes.insert(0, RefChange::branch(branch, Some(all), Some(tip.clone())));
        undo::record(repo, &format!("Move commits to {list}"), changes)?;
    }
    let commits = if total == 1 { "commit" } else { "commits" };
    let spread = if kept > 0 {
        format!(": {kept} on {branch}, {} on {list}", total - kept)
    } else {
        format!(" on {list}")
    };
    Ok(if merge_back {
        format!("Created {total} {commits}{spread}, and merged into {branch}.")
    } else {
        format!(
            "Created {total} {commits}{spread}. The changes on {list} left the work tree; switch to {} to see them.",
            if names.len() == 1 { "it" } else { "one" }
        )
    })
}

struct Merges {
    target: String,
    before: String,
    /// New tip of the target; None when nothing was merged.
    after: Option<String>,
    checked_out: bool,
    merged: Vec<String>,
    /// The branch whose merge conflicts, and the files.
    stopped: Option<(String, Vec<String>)>,
}

impl Merges {
    fn summary(&self, total: usize) -> String {
        let t = &self.target;
        match &self.stopped {
            None if self.merged.len() == total => format!("Merged them into {t}."),
            None if self.merged.is_empty() => format!("{t} already had them; nothing to merge."),
            None => format!(
                "Merged {} into {t}; {t} already had the others.",
                self.merged.join(", ")
            ),
            Some((name, files)) => {
                let done = if self.merged.is_empty() {
                    String::new()
                } else {
                    format!("Merged {} into {t}. ", self.merged.join(", "))
                };
                format!(
                    "{done}Merging {name} into {t} conflicts in {}, so it and the branches after it were not merged. Switch to {t} and merge {name} there to resolve it.",
                    files.join(", ")
                )
            }
        }
    }
}

/// A remote branch that already contains `commit`, if any.
fn pushed_to(repo: &Path, commit: &str) -> Option<String> {
    git::try_run(
        repo,
        &[
            "for-each-ref",
            "--contains",
            commit,
            "--format=%(refname:short)",
            "refs/remotes",
        ],
    )
    .and_then(|out| {
        out.lines()
            .map(str::trim)
            .find(|l| !l.is_empty() && !l.ends_with("/HEAD"))
            .map(str::to_string)
    })
}

fn changed_files(repo: &Path, from: &str, to: &str) -> HashSet<String> {
    git::try_run(
        repo,
        &[
            "-c",
            "core.quotepath=off",
            "diff",
            "--name-only",
            "--no-renames",
            from,
            to,
        ],
    )
    .unwrap_or_default()
    .lines()
    .map(str::to_string)
    .collect()
}

/// Files with staged or unstaged changes, untracked ones included.
fn dirty_files(repo: &Path) -> Vec<String> {
    git::try_run(
        repo,
        &[
            "-c",
            "core.quotepath=off",
            "status",
            "--porcelain",
            "--no-renames",
            "-uall",
        ],
    )
    .unwrap_or_default()
    .lines()
    .filter(|l| l.len() > 3)
    .map(|l| l[3..].trim_matches('"').to_string())
    .collect()
}

fn is_ancestor(repo: &Path, a: &str, b: &str) -> bool {
    git::run_status(repo, &["merge-base", "--is-ancestor", a, b]).is_ok_and(|(code, _)| code == 0)
}

/// Merge the new branches' tips into `target` one by one, in memory.
fn merge_all(
    repo: &Path,
    branch: &str,
    target: &str,
    previews: &[GroupPreview],
) -> Result<Merges, String> {
    if target == branch {
        return Err(format!(
            "{branch} is the branch being resplit; choose another branch to merge into."
        ));
    }
    if previews.iter().any(|p| p.name == target) {
        return Err(format!("{target} is one of the new branches."));
    }
    let tref = format!("refs/heads/{target}");
    let before = rev(repo, &tref).ok_or(format!("{target} is not a local branch."))?;
    let checked_out = current_branch(repo).ok().as_deref() == Some(target);
    if checked_out {
        ensure_clean(repo)?;
    }
    let mut tip = before.clone();
    let mut merged = Vec::new();
    let mut stopped = None;
    for p in previews {
        let theirs = p.tip.clone().unwrap_or_default();
        if is_ancestor(repo, &theirs, &tip) {
            continue;
        }
        match merge_trees(repo, &tip, &theirs, None)? {
            Ok(tree) => {
                let message = merge::default_message(
                    repo,
                    &format!("refs/heads/{}", p.name),
                    &p.name,
                    target,
                );
                tip = commit_tree(repo, &tree, &[&tip, &theirs], &format!("{message}\n"), None)?;
                merged.push(p.name.clone());
            }
            Err(files) => {
                stopped = Some((p.name.clone(), files));
                break;
            }
        }
    }
    Ok(Merges {
        target: target.to_string(),
        after: (tip != before).then_some(tip),
        before,
        checked_out,
        merged,
        stopped,
    })
}
