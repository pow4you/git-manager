//! Placement: the branch each planned commit goes on. This is the only place that picks
//! branches; the commit box, the review sheet, the resplit board and the sidebar hint all ask it.
//!
//! Planned commits that build on each other share a branch. For each such set, in order:
//! - branching is off for the checked-out branch (or there is none): it stays;
//! - it builds on an open child or sibling branch's commits: that branch;
//! - it builds on the checked-out branch's own commits, and the branch is not protected: it stays;
//! - the branch is not protected and has no work of its own and no children yet: it stays, as
//!   its first story (later sets then count that as its work);
//! - otherwise a new branch from the naming rule: under the checked-out branch when that one has
//!   children (an epic); from where the layout starts new branches when it is protected; from
//!   the checked-out commit on the default branch; next to a feature with work of its own (under
//!   its parent); or from the default branch.

use std::collections::BTreeSet;

use serde::Serialize;

use crate::core::repo_ctx::RepoCtx;
use super::evidence::{self, CommitFoot, Footprint, builds_on, related};
use crate::core::repo_state::current_branch;
use crate::services::changes::reading::Groups;
use crate::services::branches;
use crate::services::history::missing;
use crate::services::branches::{branching, names, nesting};

/// At most this many child and sibling branches are read.
const MAX_BRANCHES: usize = 12;

/// A branch that planned commits go on.
#[derive(Serialize, Debug, Clone, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct Lane {
    /// The branch name.
    pub branch: String,
    /// `current`, `existing` or `new`.
    pub kind: &'static str,
    /// A new branch: the branch it starts from.
    pub start: Option<String>,
    /// A new branch: the parent branch it goes under.
    pub parent: Option<String>,
    /// Why the commits go on this branch, for the review.
    pub reason: String,
}

/// What the brancher knows about the repository.
pub struct Context {
    /// The checked-out branch; None when detached or before the first commit.
    pub head: Option<String>,
    /// The checked-out branch takes no commits (a protected branch of the layout).
    pub protected: bool,
    /// Where the layout starts new branches.
    pub start_from: Option<String>,
    /// Commits on the checked-out branch may start child branches.
    pub branch_off: bool,
    /// The default branch.
    pub default: Option<String>,
    /// The checked-out branch's parent, if it has one.
    pub parent: Option<String>,
    /// The checked-out branch's child branches.
    pub kids: Vec<String>,
    /// The checked-out branch is the default branch.
    pub on_default: bool,
    /// The checked-out branch's own commits, with what they do.
    pub own: Vec<CommitFoot>,
    /// Open child branches, then siblings (same parent), with their own commits.
    pub others: Vec<(String, Vec<CommitFoot>)>,
}

/// Up to 50 non-merge commits of `range`, oldest first.
fn commits_in(ctx: &RepoCtx, range: &str) -> Vec<String> {
    ctx.try_run(&["rev-list", "--reverse", "--no-merges", "-n", "50", range])
        .unwrap_or_default()
        .lines()
        .map(str::trim)
        .filter(|h| !h.is_empty())
        .map(str::to_string)
        .collect()
}

/// Read what the brancher needs. `protected` and `start_from` come from the layout, which the
/// frontend resolves.
pub fn context(ctx: &RepoCtx, protected: bool, start_from: Option<String>) -> Result<Context, String> {
    let head = current_branch(ctx).ok().filter(|_| ctx.rev("HEAD").is_some());
    let Some(h) = head.clone() else {
        return Ok(Context {
            head: None,
            protected,
            start_from,
            branch_off: false,
            default: None,
            parent: None,
            kids: Vec::new(),
            on_default: false,
            own: Vec::new(),
            others: Vec::new(),
        });
    };
    let info = branches::list(ctx)?;
    let nest = nesting::load(ctx);
    let default = info.default_branch.clone();
    let on_default = default.as_deref() == Some(h.as_str());
    let parent = info.parents.get(&h).cloned();
    let kids: Vec<String> = info
        .parents
        .iter()
        .filter(|(_, p)| **p == h)
        .map(|(c, _)| c.clone())
        .collect();
    // The branch's own commits: since its parent or the default branch; on the default branch,
    // those its upstream does not have.
    let own_base = if on_default {
        info.branches
            .iter()
            .find(|b| b.kind == "local" && b.branch == h)
            .and_then(|b| b.upstream.clone())
            .map(|u| format!("refs/remotes/{u}"))
    } else {
        parent
            .clone()
            .or_else(|| default.clone())
            .map(|b| format!("refs/heads/{b}"))
    };
    let own = match &own_base {
        Some(b) => commits_in(ctx, &format!("{b}..HEAD")),
        None => Vec::new(),
    };
    let mut others = Vec::new();
    let siblings: Vec<String> = match &parent {
        Some(p) => info
            .parents
            .iter()
            .filter(|(c, q)| *q == p && **c != h)
            .map(|(c, _)| c.clone())
            .collect(),
        None => Vec::new(),
    };
    for k in kids.iter().take(MAX_BRANCHES) {
        let list = commits_in(ctx, &format!("HEAD..refs/heads/{k}"));
        others.push((k.clone(), list));
    }
    if let Some(p) = &parent {
        for s in siblings.iter().take(MAX_BRANCHES.saturating_sub(kids.len())) {
            let list = commits_in(ctx, &format!("refs/heads/{p}..refs/heads/{s}"));
            others.push((s.clone(), list));
        }
    }
    // One question and one download for all of them.
    let all: Vec<String> = own.iter().chain(others.iter().flat_map(|(_, l)| l)).cloned().collect();
    missing::ensure(ctx, missing::Of::Commits(&all))?;
    let own = evidence::of_commits(ctx, &own)?;
    let others = others
        .into_iter()
        .map(|(branch, list)| Ok((branch, evidence::of_commits(ctx, &list)?)))
        .collect::<Result<_, String>>()?;
    Ok(Context {
        head,
        protected,
        start_from,
        branch_off: nest.branches_off(&h),
        default,
        parent,
        kids,
        on_default,
        own,
        others,
    })
}

/// A subject that only lists files ("Update src (4 files)", "Update a, b and 3 more"), which
/// makes a poor branch name.
fn generic_subject(s: &str) -> bool {
    let s = s.trim();
    s.ends_with(" files)") || s.contains(" more (") || (s.starts_with("Update ") && s.split_whitespace().count() <= 3)
}

/// The most telling of some subjects (oldest first), for a branch name or a request's title.
pub fn telling<'a>(subjects: impl IntoIterator<Item = &'a str> + Clone) -> &'a str {
    subjects
        .clone()
        .into_iter()
        .find(|s| !generic_subject(s))
        .or_else(|| subjects.into_iter().next())
        .unwrap_or("")
}

/// The first reason why `foot` builds on any of `commits`.
fn hit(foot: &Footprint, commits: &[CommitFoot]) -> Option<String> {
    commits.iter().find_map(|c| builds_on(foot, &c.foot))
}

/// Put each planned commit on a lane. `feet` and `subjects` describe the commits in order;
/// `needs` says which earlier commits each one uses. Returns the lanes (the checked-out branch
/// first) and each commit's lane.
pub fn place(
    ctx: &RepoCtx,
    around: &Context,
    feet: &[Footprint],
    subjects: &[String],
    needs: &[BTreeSet<usize>],
) -> (Vec<Lane>, Vec<usize>) {
    let n = feet.len();
    let head_name = around.head.clone().unwrap_or_else(|| "HEAD".into());
    let mut lanes = vec![Lane {
        branch: head_name.clone(),
        kind: "current",
        start: None,
        parent: None,
        reason: String::new(),
    }];
    let mut lane_of = vec![0usize; n];
    let Some(head) = around.head.clone() else {
        lanes[0].reason = "Not on a branch, so everything is committed here.".into();
        return (lanes, lane_of);
    };
    if !around.branch_off {
        lanes[0].reason = format!("Commits on {head} stay on it: picking branches is off for it.");
        return (lanes, lane_of);
    }

    // Commits that build on each other share a branch.
    let mut g = Groups::new(n);
    for (j, nd) in needs.iter().enumerate() {
        for &i in nd {
            g.union(i, j);
        }
    }
    for j in 0..n {
        for i in 0..j {
            if related(&feet[i], &feet[j]) {
                g.union(i, j);
            }
        }
    }
    let mut has_work = !around.own.is_empty();
    let mut current_reasons: Vec<String> = Vec::new();
    let mut taken: Vec<String> = Vec::new();
    for set in g.sets() {
        let other = set.iter().find_map(|&c| {
            around.others
                .iter()
                .find_map(|(b, list)| hit(&feet[c], list).map(|why| (b.clone(), why)))
        });
        let own = set.iter().find_map(|&c| hit(&feet[c], &around.own));
        // A sibling does not have the checked-out branch's work, so a set that builds on that
        // work stays off siblings.
        let other = other.filter(|(b, _)| own.is_none() || around.kids.contains(b));
        let lane = if let Some((branch, why)) = other {
            let is_kid = around.kids.contains(&branch);
            match lanes.iter().position(|l| l.branch == branch) {
                Some(at) => at,
                None => {
                    lanes.push(Lane {
                        reason: format!(
                            "It builds on {branch}, {} ({why}).",
                            if is_kid { "an open branch under it" } else { "next to it" }
                        ),
                        branch,
                        kind: "existing",
                        start: None,
                        parent: None,
                    });
                    lanes.len() - 1
                }
            }
        } else if own.is_some() && !around.protected {
            current_reasons.push(format!("It builds on the work on {head} ({}).", own.unwrap_or_default()));
            0
        } else if !around.protected && !has_work && around.kids.is_empty() && !around.on_default {
            current_reasons.push(format!("{head} has no work of its own yet, so this is its first story."));
            0
        } else {
            let subject = telling(set.iter().map(|&c| subjects[c].as_str()));
            let name = names::free(ctx, &branching::name_for(ctx, subject), &taken);
            taken.push(name.clone());
            let (start, parent, reason) = if !around.kids.is_empty() {
                (
                    head.clone(),
                    Some(head.clone()),
                    format!("It does not build on {head} or its open branches, so it starts a new branch under {head}."),
                )
            } else if around.protected {
                // What it builds on is only on the protected branch, so it starts there.
                let from = if own.is_some() {
                    head.clone()
                } else {
                    around.start_from.clone().unwrap_or_else(|| head.clone())
                };
                (
                    from.clone(),
                    None,
                    format!("{head} is protected, so it goes on a new branch from {from}."),
                )
            } else if around.on_default {
                (
                    head.clone(),
                    None,
                    format!("It does not build on the unpushed work on {head}, so it starts a new branch."),
                )
            } else if let Some(p) = &around.parent {
                (
                    p.clone(),
                    Some(p.clone()),
                    format!("It does not build on the work on {head}, so it starts a new branch next to it, under {p}."),
                )
            } else {
                let from = around.default.clone().unwrap_or_else(|| head.clone());
                (
                    from.clone(),
                    None,
                    format!("It does not build on the work on {head}, so it starts a new branch from {from}."),
                )
            };
            lanes.push(Lane {
                branch: name,
                kind: "new",
                start: Some(start),
                parent,
                reason,
            });
            lanes.len() - 1
        };
        if lane == 0 {
            has_work = true;
        }
        for &c in &set {
            lane_of[c] = lane;
        }
    }
    lanes[0].reason = current_reasons.into_iter().next().unwrap_or_default();
    (lanes, lane_of)
}

/// A branch for some commits, suggested by evidence.
#[derive(Serialize, Debug, Clone, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct BranchSuggestion {
    /// The suggested branch name.
    pub name: String,
    /// Oldest first.
    pub commits: Vec<String>,
}

/// Group existing commits (oldest first) into branches: commits that build on each other share
/// one, the rest get their own. For the resplit board and the sidebar hint.
pub fn suggest_branches(ctx: &RepoCtx, commits: &[String]) -> Result<Vec<BranchSuggestion>, String> {
    missing::ensure(ctx, missing::Of::Commits(commits))?;
    let feet = evidence::of_commits(ctx, commits)?;
    Ok(evidence::group_commits(&feet)
        .into_iter()
        .map(|set| BranchSuggestion {
            name: branching::name_for(ctx, telling(set.iter().map(|&i| feet[i].subject.as_str()))),
            commits: set.iter().map(|&i| feet[i].hash.clone()).collect(),
        })
        .collect())
}
