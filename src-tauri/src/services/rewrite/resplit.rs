//! Resplit: copy the commits of one branch onto several new branches cut from a base, without
//! touching the work tree.
//!
//! Each commit is cherry-picked in memory (`in_memory.rs`) and keeps its author, date and message;
//! a commit already on top of the new branch's tip is reused as it is. Only when every branch
//! applies cleanly does the commit engine's executor (`changes/engine/execute.rs`) create the
//! refs, as one undoable step.
//!
//! Optionally each new branch is then merged into a target branch (usually main) with a merge
//! commit, in board order and in memory. The merges stop at the first conflict; the branches and
//! the merges before it land together as one undoable operation.
//!
//! Or the commits are moved off the source branch: it goes back to where it left the base. This
//! is how commits that landed on a protected branch (main, testing) end up on their own branches.

use std::collections::{HashMap, HashSet};

use serde::{Deserialize, Serialize};

use crate::core::repo_ctx::RepoCtx;
use crate::services::rewrite::reshape::PlanCommit;
use crate::core::repo_state::{current_branch, ensure_clean, ensure_idle};
use crate::services::history::versions;
use crate::services::undo::{NewTip, RefChange, Rewrite};
use crate::core::git;
use crate::services::branches::{self, names};
use crate::services::changes::engine::{Landing, TakeBack, land};
use crate::core::telling::{Step, Told};
use crate::services::rewrite::in_memory::{Dates, Stopped, copy_onto, merge_onto};

/// A branch to split, for the Resplit board.
#[derive(Serialize, Debug)]
#[serde(rename_all = "camelCase")]
pub struct Source {
    /// The branch to split.
    pub branch: String,
    /// Ref the new branches are cut from, as given or chosen (e.g. `origin/main`).
    pub base_ref: String,
    /// Its current commit; `create` refuses if the base moved in the meantime.
    pub base: String,
    /// The subject of the base commit.
    pub base_subject: String,
    /// Commits of `branch` that are not on the base, oldest first.
    pub commits: Vec<PlanCommit>,
    /// A branch name for each commit by the repository's naming rule, in the same order.
    pub names: Vec<String>,
    /// The branch is checked out.
    pub checked_out: bool,
}

/// A new branch of the resplit and the commits it gets.
#[derive(Deserialize, Debug, Clone)]
#[serde(rename_all = "camelCase")]
pub struct Group {
    /// The new branch's name.
    pub name: String,
    /// Commits for this branch; they are applied in the source branch's order.
    pub commits: Vec<String>,
}

/// A commit that does not apply where the resplit puts it.
#[derive(Serialize, Debug, Clone, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct Conflict {
    /// The commit's hash.
    pub hash: String,
    /// Its subject line.
    pub subject: String,
    /// The files that conflict.
    pub files: Vec<String>,
}

/// The check of one proposed branch.
#[derive(Serialize, Debug, Clone)]
#[serde(rename_all = "camelCase")]
pub struct GroupPreview {
    /// The branch name.
    pub name: String,
    /// Something wrong with the branch name.
    pub problem: Option<String>,
    /// First commit that does not apply on top of the previous ones.
    pub conflict: Option<Conflict>,
    /// Tip the new branch would get.
    #[serde(skip)]
    pub tip: Option<String>,
}

/// The ref to cut new branches from: the one given, else the remote default branch, else
/// the local one.
fn resolve_base(ctx: &RepoCtx, base: Option<&str>) -> Result<String, String> {
    if let Some(b) = base {
        return Ok(b.to_string());
    }
    let info = branches::list(ctx)?;
    info.default_remote_branch
        .or(info.default_branch)
        .ok_or_else(|| "Could not tell the default branch; choose a base.".to_string())
}

/// The commits of `branch` since it forked from the base, with a suggested branch name for
/// each.
pub fn load(ctx: &RepoCtx, branch: &str, base: Option<&str>) -> Result<Source, String> {
    let base_ref = resolve_base(ctx, base)?;
    let base_hash =
        ctx.rev(&format!("{base_ref}^{{commit}}")).ok_or(format!("{base_ref} not found."))?;
    let tip = ctx.rev(&format!("refs/heads/{branch}"))
        .ok_or(format!("{branch} is not a local branch."))?;
    let fork = ctx.run(&["merge-base", &base_hash, &tip])
        .map_err(|_| format!("{branch} and {base_ref} have no common history."))?
        .trim()
        .to_string();
    let out = ctx.run(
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
    let base_subject = ctx.run(&["log", "-1", "--format=%s", &base_hash])?
        .trim()
        .to_string();
    let names = commits
        .iter()
        .map(|c| crate::services::branches::branching::name_for(ctx, &c.subject))
        .collect();
    Ok(Source {
        branch: branch.to_string(),
        base_ref,
        base: base_hash,
        base_subject,
        commits,
        names,
        checked_out: current_branch(ctx).ok().as_deref() == Some(branch),
    })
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
                    git::short_sha(c),
                    source.branch
                ));
            }
            if !used.insert(c.clone()) {
                return Err(format!(
                    "Commit {} is assigned twice.",
                    git::short_sha(c)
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

/// Apply each group's commits on the base in memory and report name problems and the first
/// conflict.
fn run_preview(
    ctx: &RepoCtx,
    source: &Source,
    groups: &[Group],
) -> Result<Vec<GroupPreview>, String> {
    let subjects: HashMap<&str, &str> = source
        .commits
        .iter()
        .map(|c| (c.hash.as_str(), c.subject.as_str()))
        .collect();
    let names: Vec<&str> = groups.iter().map(|g| g.name.as_str()).collect();
    let mut out = Vec::new();
    let steps = groups.iter().map(|g| Step { name: g.name.clone(), size: g.commits.len() }).collect();
    ctx.tell(Told::Steps { steps });
    for (g, problem) in groups.iter().zip(names::problems(ctx, &names)) {
        let copied = copy_onto(ctx, g.commits.iter().map(String::as_str), &source.base, Dates::Copied)?;
        let (tip, conflict) = match copied {
            Ok(tip) => (Some(tip), None),
            Err(stopped) => {
                let subject = subjects.get(stopped.at.as_str()).unwrap_or(&"").to_string();
                (None, Some(Conflict { hash: stopped.at, subject, files: stopped.files }))
            }
        };
        out.push(GroupPreview {
            name: g.name.clone(),
            problem,
            tip,
            conflict,
        });
        ctx.tell(Told::Step { done: out.len(), of: groups.len() });
    }
    Ok(out)
}

/// Check every proposed branch: name problems and the first commit that does not apply.
/// Writes commit objects but no refs.
pub fn preview(
    ctx: &RepoCtx,
    branch: &str,
    base_ref: &str,
    groups: &[Group],
) -> Result<Vec<GroupPreview>, String> {
    let source = load(ctx, branch, Some(base_ref))?;
    let groups = normalize(&source, groups)?;
    run_preview(ctx, &source, &groups)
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

/// Create the branches of a resplit, as one undoable operation; then delete the source
/// branch, merge the new branches into `finish.merge_into`, or move it off, as asked.
pub fn create(
    ctx: &RepoCtx,
    branch: &str,
    base_ref: &str,
    base: &str,
    groups: &[Group],
    finish: &Finish,
) -> Result<String, String> {
    let _lane = ctx.write_lane();
    let Finish {
        delete_source,
        merge_into,
        move_off,
        into_children,
    } = *finish;
    ensure_idle(ctx)?;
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
    let source = load(ctx, branch, Some(base_ref))?;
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
    let fork = ctx.run(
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
        if let Some(remote) = pushed_to(ctx, &source.commits[0].hash) {
            return Err(format!(
                "{remote} already has commits of {branch}; moving them off would rewrite pushed history."
            ));
        }
        if source.checked_out {
            let touched = changed_files(ctx, &fork, &format!("refs/heads/{branch}"));
            let dirty = dirty_files(ctx);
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
        if let Some(remote) = pushed_to(ctx, &source.commits[0].hash) {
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
    let previews = run_preview(ctx, &source, &groups)?;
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
    let source_tip = ctx.rev(&format!("refs/heads/{branch}")).unwrap_or_default();
    if into_children {
        return into_children_of(ctx, branch, &fork, &source_tip, &previews);
    }
    // Where the source keeps its commits, the new branches have copies of them.
    versions::follow::copying(ctx, source.commits.iter().map(|c| c.hash.clone()).collect(), false);
    let names: Vec<&str> = previews.iter().map(|p| p.name.as_str()).collect();
    let merges = match merge_into {
        Some(target) => Some(merge_all(ctx, branch, target.trim(), &previews)?),
        None => None,
    };
    let mut refs = new_branches(&previews);
    // The checked-out branch moves with the work tree: the source back to where it left the base,
    // or the target to its merges.
    let mut here: Option<(&str, &str)> = None;
    if delete_source {
        refs.push(RefChange::branch(branch, Some(source_tip.clone()), None));
    }
    if move_off {
        if source.checked_out {
            here = Some((branch, &fork));
        }
        refs.push(RefChange::branch(branch, Some(source_tip.clone()), Some(fork.clone())));
    }
    if let Some(m) = &merges
        && let Some(after) = &m.after
    {
        if m.checked_out {
            here = Some((&m.target, after));
        }
        refs.push(RefChange::branch(&m.target, Some(m.before.clone()), Some(after.clone())));
    }
    let label = match &merges {
        _ if move_off => format!("Move the commits of {branch} to {}", names.join(", ")),
        Some(m) if !m.merged.is_empty() => format!(
            "Resplit {branch} into {} and merge into {}",
            names.join(", "),
            m.target
        ),
        _ => format!("Resplit {branch} into {}", names.join(", ")),
    };
    land(
        ctx,
        Landing {
            label: &label,
            refs,
            here: here.map(|(b, _)| b),
            back: TakeBack::Files,
            rewrite: Some(rewrite_of(&source.base, &source_tip, &previews)),
            parents: Vec::new(),
        },
        // Refuses rather than overwrite anything.
        || here.map_or(Ok(()), |(_, to)| ctx.run(&["reset", "--keep", "-q", to]).map(|_| ())),
    )?;
    let mut msg = if delete_source {
        format!("Created {} and deleted {branch}.", names.join(", "))
    } else if move_off {
        format!(
            "Created {} and moved the commits off {branch}, which is back at {}.",
            names.join(", "),
            git::short_sha(&fork)
        )
    } else {
        format!("Created {}.", names.join(", "))
    };
    if let Some(m) = &merges {
        msg.push(' ');
        msg.push_str(&m.summary(names.len()));
    }
    Ok(msg)
}

/// The new branches, as changes of their refs.
fn new_branches(previews: &[GroupPreview]) -> Vec<RefChange> {
    previews.iter().map(|p| RefChange::branch(&p.name, None, p.tip.clone())).collect()
}

/// The new branches' names and tips, in board order.
fn tips(previews: &[GroupPreview]) -> Vec<(&str, &str)> {
    previews.iter().filter_map(|p| Some((p.name.as_str(), p.tip.as_deref()?))).collect()
}

/// What a resplit did to the commits, for comparing their patches afterwards.
fn rewrite_of(onto: &str, source_tip: &str, previews: &[GroupPreview]) -> Rewrite {
    Rewrite {
        onto: onto.to_string(),
        old: source_tip.to_string(),
        new: previews
            .iter()
            .filter_map(|p| Some(NewTip { branch: p.name.clone(), tip: p.tip.clone()? }))
            .collect(),
    }
}

/// Create the new branches as children of `branch` and rebuild `branch` from `fork` as a
/// merge commit per child, in board order. The result must have exactly the files `branch` had,
/// so a checked-out `branch` moves without touching the index or work tree.
fn into_children_of(
    ctx: &RepoCtx,
    branch: &str,
    fork: &str,
    source_tip: &str,
    previews: &[GroupPreview],
) -> Result<String, String> {
    let merged = merge_onto(ctx, fork, &tips(previews), branch)?;
    if let Some(s) = merged.stopped {
        return Err(format!(
            "{} conflicts with the branches merged before it ({}).",
            s.at,
            s.files.join(", ")
        ));
    }
    let tip = merged.tip;
    let tree_of = |c: &str| ctx.rev(&format!("{c}^{{tree}}"));
    if tree_of(&tip) != tree_of(source_tip) {
        return Err(format!(
            "Rebuilt from these branches, {branch} would not have the same files as now. Put the commits back in their original order."
        ));
    }
    let names: Vec<&str> = previews.iter().map(|p| p.name.as_str()).collect();
    let label = format!("Make {} child branches of {branch}", names.join(", "));
    let mut refs = new_branches(previews);
    refs.push(RefChange::branch(branch, Some(source_tip.to_string()), Some(tip)));
    // Same tree, so a checked-out branch needs no reset: the index still matches.
    land(
        ctx,
        Landing {
            label: &label,
            refs,
            here: None,
            back: TakeBack::Files,
            rewrite: Some(rewrite_of(fork, source_tip, previews)),
            parents: names.iter().map(|n| (n.to_string(), branch.to_string())).collect(),
        },
        || Ok(()),
    )?;
    Ok(format!(
        "Created {} under {branch}, which is now a merge of each, with the same files.",
        names.join(", ")
    ))
}

/// The outcome of merging the new branches into a target.
struct Merges {
    /// The branch merged into.
    target: String,
    /// Its tip before.
    before: String,
    /// New tip of the target; None when nothing was merged.
    after: Option<String>,
    /// The target is checked out.
    checked_out: bool,
    /// The branches merged so far.
    merged: Vec<String>,
    /// The branch whose merge conflicts, and the files.
    stopped: Option<Stopped>,
}

impl Merges {
    /// One sentence on what was merged, out of `total` branches.
    fn summary(&self, total: usize) -> String {
        let t = &self.target;
        match &self.stopped {
            None if self.merged.len() == total => format!("Merged them into {t}."),
            None if self.merged.is_empty() => format!("{t} already had them; nothing to merge."),
            None => format!(
                "Merged {} into {t}; {t} already had the others.",
                self.merged.join(", ")
            ),
            Some(Stopped { at: name, files }) => {
                let done = if self.merged.is_empty() {
                    String::new()
                } else {
                    format!("Merged {} into {t}. ", self.merged.join(", "))
                };
                format!(
                    "{done}Merging {name} into {t} conflicts in {}; it and the later branches were not merged. Switch to {t} and merge {name} there.",
                    files.join(", ")
                )
            }
        }
    }
}

/// A remote branch that already contains `commit`, if any.
fn pushed_to(ctx: &RepoCtx, commit: &str) -> Option<String> {
    ctx.try_run(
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

/// The files that differ between two commits.
fn changed_files(ctx: &RepoCtx, from: &str, to: &str) -> HashSet<String> {
    ctx.try_run(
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
fn dirty_files(ctx: &RepoCtx) -> Vec<String> {
    ctx.try_run(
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

/// Merge the new branches' tips into `target` one by one, in memory.
fn merge_all(
    ctx: &RepoCtx,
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
    let before = ctx.rev(&tref).ok_or(format!("{target} is not a local branch."))?;
    let checked_out = current_branch(ctx).ok().as_deref() == Some(target);
    if checked_out {
        ensure_clean(ctx)?;
    }
    let merged = merge_onto(ctx, &before, &tips(previews), target)?;
    Ok(Merges {
        target: target.to_string(),
        after: (merged.tip != before).then_some(merged.tip),
        before,
        checked_out,
        merged: merged.names,
        stopped: merged.stopped,
    })
}
