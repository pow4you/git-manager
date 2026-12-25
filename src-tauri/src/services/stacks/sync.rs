//! Sync a stack: its long-lived branch is brought up to its upstream, branches that landed there
//! are set aside, the others go on top again in memory, their pull requests follow. [`preview`]
//! works all of it out without moving a ref; [`run`] does it again and goes ahead only when it is
//! still the same. Every ref moves in one transaction and one undo step (`execute::land`), and only
//! then is anything pushed, with a lease on what was shown.
//!
//! A branch that conflicts stays where it is with those on top of it, and the rest go on.

use std::collections::{HashMap, HashSet};

use serde::Serialize;

use super::{Base, Member, Stack, trial};
use crate::core::git;
use crate::core::repo_ctx::RepoCtx;
use crate::core::repo_state::{current_branch, ensure_idle};
use crate::services::branches::nesting;
use crate::services::changes::engine::{Landing, TakeBack, id_of, land};
use crate::services::forge::{self, outgoing::Rebased};
use crate::services::history::marks::same_changes;
use crate::services::rewrite::in_memory::{Dates, copy_onto};
use crate::services::rewrite::receipt::{self, Fate, Receipt};
use crate::services::sync::autosync;
use crate::services::undo::{NewTip, RefChange, Rewrite, archive};
use crate::services::worktrees;

/// What happens to a branch.
#[derive(Serialize, Debug, Clone, Copy, PartialEq)]
#[serde(rename_all = "camelCase")]
pub enum Plan {
    /// It is where it should be.
    Current,
    /// It goes on top of what is below it.
    Rebased,
    /// Everything of it is in the branch below or the long-lived one: it can be archived.
    Landed,
    /// One of its commits would not apply; it stays.
    Conflicts,
    /// It stays, since a branch below it does.
    Waits,
    /// It stays: it is checked out in another worktree.
    Elsewhere,
    /// It stays: its remote branch has commits it does not.
    Behind,
}

/// One branch of the stack.
#[derive(Serialize, Debug)]
#[serde(rename_all = "camelCase")]
pub struct BranchPlan {
    pub branch: String,
    /// The branch below it from here on.
    pub onto: String,
    pub plan: Plan,
    /// What happens to its commits, when it is rebased.
    pub receipt: Option<Receipt>,
    /// For `conflicts`: the subject of the commit that stops it.
    pub subject: String,
    /// For `conflicts`: the files. For `elsewhere`: the worktree. For `behind`: the remote branch.
    pub because: Vec<String>,
    /// For `waits`: the branch below that stays.
    pub below: Option<String>,
    /// It is the checked-out branch.
    pub checked_out: bool,
    /// Where it would be pushed (`origin/feat`), when it is there already and changes.
    pub push: Option<String>,
    /// Its open request.
    pub request: Option<u64>,
    /// The branch that request should merge into, when it is another one now.
    pub request_base: Option<String>,
}

/// What syncing a stack would do.
#[derive(Serialize, Debug)]
#[serde(rename_all = "camelCase")]
pub struct Preview {
    /// The long-lived branch.
    pub base: String,
    /// Where the stack goes, as shown: `origin/main`.
    pub onto: String,
    /// How many commits the local long-lived branch gets; 0 when it has them.
    pub pulled: usize,
    /// It has commits of its own and its upstream moved on, so it is left alone.
    pub base_diverged: bool,
    /// The branches, those below first.
    pub branches: Vec<BranchPlan>,
    /// Names the state this was made from; [`run`] wants it back.
    pub basis: String,
    /// `git` could not reach the remote: this is from the last fetch.
    pub offline: Option<String>,
}

/// What came of it.
#[derive(Serialize, Debug, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct Synced {
    pub message: String,
    /// What did not work after the branches moved: a push, a request.
    pub problems: Vec<String>,
}

/// A branch worked out, with what [`run`] needs of it.
struct Worked {
    shown: BranchPlan,
    before: String,
    /// Its new tip; where it is when it stays.
    after: String,
    push: Option<Rebased>,
}

struct Whole {
    base: Base,
    pulled: usize,
    diverged: bool,
    branches: Vec<Worked>,
    basis: String,
}

fn short(full: &str) -> &str {
    full.strip_prefix("refs/heads/").or_else(|| full.strip_prefix("refs/remotes/")).unwrap_or(full)
}

/// The commits of `m` whose change is on the base or in the branch below already.
fn there_already(ctx: &RepoCtx, stack: &Stack, m: &Member) -> HashSet<String> {
    let mut there: HashSet<String> = same_changes(ctx, &stack.base.tip, &m.tip, true).into_keys().collect();
    if let Some(p) = m.parent.as_ref().and_then(|p| stack.members.iter().find(|x| x.name == *p)) {
        there.extend(same_changes(ctx, &p.tip, &m.tip, false).into_keys());
    }
    there
}

/// The remote branch of a local one: the remote, the name there and where it was last seen.
fn remote_branch(ctx: &RepoCtx, branch: &str) -> Option<(String, String, String)> {
    let config = |key: &str| {
        let v = ctx.try_run(&["config", "--get", &format!("branch.{branch}.{key}")])?;
        Some(v.trim().to_string()).filter(|v| !v.is_empty())
    };
    let remote = config("remote").filter(|r| r != ".")?;
    let there = config("merge")?.strip_prefix("refs/heads/")?.to_string();
    let seen = ctx.rev(&format!("refs/remotes/{remote}/{there}"))?;
    Some((remote, there, seen))
}

/// Whether the remote branch has work the local one lacks. Commits this branch had once (its
/// reflog knows) or has in another form were only rewritten here, by a rebase that was not pushed.
fn has_more(ctx: &RepoCtx, branch: &str, seen: &str, tip: &str) -> Result<bool, String> {
    let was = ctx.try_run(&["log", "-g", "--format=%H", &format!("refs/heads/{branch}"), "--"]).unwrap_or_default();
    let had: HashSet<&str> = was.lines().collect();
    let input: String = [seen.to_string(), format!("^{tip}")].into_iter().chain(had.iter().map(|h| format!("^{h}"))).map(|l| l + "\n").collect();
    let only = ctx.run_with_input(&["rev-list", "--no-merges", "--ignore-missing", "--stdin"], input.as_bytes())?;
    let mut only: HashSet<&str> = only.lines().collect();
    if only.is_empty() {
        return Ok(false);
    }
    for hash in same_changes(ctx, tip, seen, false).keys() {
        only.remove(hash.as_str());
    }
    Ok(!only.is_empty())
}

fn work_out(ctx: &RepoCtx, branch: &str, fixed: &[String]) -> Result<Whole, String> {
    let stack = super::of(ctx, branch, fixed)?;
    let head = current_branch(ctx).ok();
    let trees: Vec<worktrees::Worktree> = worktrees::list(ctx)?.into_iter().filter(|w| !w.current).collect();
    let elsewhere = |b: &str| trees.iter().find(|w| w.branch.as_deref() == Some(b)).map(|w| w.path.clone());
    let base = stack.base.clone();
    let behind = base.tip != base.local;
    let diverged = behind && !ctx.is_ancestor(&base.local, &base.tip)?;
    let pulled = match behind && !diverged && elsewhere(&base.branch).is_none() {
        true => ctx
            .run(&["rev-list", "--count", &format!("{}..{}", base.local, base.tip)])?
            .trim()
            .parse()
            .unwrap_or(0),
        false => 0,
    };
    let requests = forge::cache::load(ctx).map(|s| s.prs).unwrap_or_default();
    let tree = |c: &str| ctx.rev(&format!("{c}^{{tree}}"));

    let mut done: Vec<Worked> = Vec::new();
    for m in &stack.members {
        // What it goes on: the nearest branch below that did not land, else the base.
        let mut below = m.parent.as_deref();
        while let Some(p) = below.and_then(|b| done.iter().find(|w| w.shown.branch == b))
            && p.shown.plan == Plan::Landed
        {
            below = stack.members.iter().find(|x| x.name == p.shown.branch).and_then(|x| x.parent.as_deref());
        }
        let under = below.and_then(|b| done.iter().find(|w| w.shown.branch == b));
        let (onto_name, onto) = match under {
            Some(w) => (w.shown.branch.clone(), w.after.clone()),
            None => (base.branch.clone(), base.tip.clone()),
        };
        let mut shown = BranchPlan {
            branch: m.name.clone(),
            onto: onto_name,
            plan: Plan::Current,
            receipt: None,
            subject: String::new(),
            because: Vec::new(),
            below: None,
            checked_out: head.as_deref() == Some(&m.name),
            push: None,
            request: None,
            request_base: None,
        };
        let mut after = m.tip.clone();
        let stays = under.filter(|w| matches!(w.shown.plan, Plan::Conflicts | Plan::Waits | Plan::Elsewhere | Plan::Behind));
        let there = remote_branch(ctx, &m.name);
        let place = there.as_ref().map(|(r, b, _)| format!("{r}/{b}"));
        if let Some(w) = stays {
            shown.plan = Plan::Waits;
            shown.below = Some(w.shown.below.clone().unwrap_or_else(|| w.shown.branch.clone()));
        } else if !trial::stands(m, &onto) {
            let skip = there_already(ctx, &stack, m);
            let fate = |c: &super::Commit| match c.parents.len() {
                n if n > 1 => Fate::Merge,
                _ if skip.contains(&c.hash) => Fate::Present,
                _ => Fate::Rewritten,
            };
            let again: Vec<&str> =
                m.own.iter().filter(|c| fate(c) == Fate::Rewritten).map(|c| c.hash.as_str()).collect();
            // A branch without commits of its own moves along while it is at the tip of what is
            // below it; further back, that has everything of it.
            let below_was = match &m.parent {
                Some(p) => stack.members.iter().find(|x| x.name == *p).map(|x| x.tip.as_str()),
                None => Some(base.local.as_str()),
            };
            let moves_along = m.own.is_empty() && below_was == Some(m.tip.as_str());
            if again.is_empty() && !moves_along {
                shown.plan = Plan::Landed;
            } else {
                match copy_onto(ctx, again.iter().copied(), &onto, Dates::Copied)? {
                    Err(s) => {
                        shown.plan = Plan::Conflicts;
                        shown.subject = ctx.subject(&s.at);
                        shown.because = s.files;
                    }
                    // Nothing of it is left: the changes are there in another form.
                    Ok(tip) if !again.is_empty() && tree(&tip) == tree(&onto) => shown.plan = Plan::Landed,
                    Ok(tip) => {
                        shown.plan = Plan::Rebased;
                        let fates: HashMap<String, Fate> = m.own.iter().map(|c| (c.hash.clone(), fate(c))).collect();
                        shown.receipt = Some(receipt::stacked(ctx, &m.name, &onto, &fates)?);
                        after = tip;
                    }
                }
            }
            if shown.plan == Plan::Rebased {
                let more = match &there {
                    Some((_, _, seen)) => has_more(ctx, &m.name, seen, &m.tip)?,
                    None => false,
                };
                if let Some(path) = elsewhere(&m.name) {
                    (shown.plan, shown.because) = (Plan::Elsewhere, vec![path]);
                } else if more {
                    (shown.plan, shown.because) = (Plan::Behind, place.iter().cloned().collect());
                }
                if shown.plan != Plan::Rebased {
                    shown.receipt = None;
                    after = m.tip.clone();
                }
            }
        }
        let mut push = None;
        // Also a branch that was rebased earlier and not pushed then.
        if matches!(shown.plan, Plan::Rebased | Plan::Current)
            && let Some((remote, name, seen)) = there
        {
            let grew = shown.plan == Plan::Current && ctx.is_ancestor(&seen, &after)?;
            let more = shown.plan == Plan::Current && !grew && has_more(ctx, &m.name, &seen, &after)?;
            if seen != after && !grew && !more {
                shown.push = place;
                push = Some(Rebased { branch: m.name.clone(), remote, remote_branch: name, seen });
            }
        }
        if matches!(shown.plan, Plan::Rebased | Plan::Current)
            && let Some(r) = requests.iter().find(|r| !r.fork && r.head == m.name)
        {
            shown.request = Some(r.number);
            let below = if shown.onto == base.branch { base.on_remote() } else { &shown.onto };
            shown.request_base = Some(below.to_string()).filter(|b| *b != r.base);
        }
        done.push(Worked { shown, before: m.tip.clone(), after, push });
    }
    // The others that move are no longer "left behind" with the old commits.
    let moved: HashSet<String> =
        done.iter().filter(|w| w.shown.plan == Plan::Rebased).map(|w| w.shown.branch.clone()).collect();
    for r in done.iter_mut().filter_map(|w| w.shown.receipt.as_mut()) {
        r.left_behind.retain(|b| !moved.contains(b));
    }
    let mut parts = vec![base.local.clone(), base.tip.clone(), head.unwrap_or_default()];
    for w in &done {
        let seen = w.push.as_ref().map(|p| p.seen.clone()).unwrap_or_default();
        let request = format!("{:?} {:?}", w.shown.request, w.shown.request_base);
        let plan = format!("{:?}", w.shown.plan);
        parts.extend([w.shown.branch.clone(), w.shown.onto.clone(), w.before.clone(), seen, request, plan]);
    }
    let basis = id_of(&parts.iter().map(String::as_str).collect::<Vec<_>>());
    Ok(Whole { base, pulled, diverged, branches: done, basis })
}

/// The remote a branch follows.
fn remote_of(base: &Base) -> Option<&str> {
    short(base.upstream.as_deref()?).split_once('/').map(|(r, _)| r)
}

/// What syncing the stack `branch` is in would do, after fetching. `fixed`: see [`super::load`].
pub fn preview(ctx: &RepoCtx, branch: &str, fixed: &[String]) -> Result<Preview, String> {
    ensure_idle(ctx)?;
    let stack = super::of(ctx, branch, fixed)?;
    let offline = remote_of(&stack.base)
        .and_then(|remote| autosync::exclusive(ctx, || ctx.run(&["fetch", "--prune", remote])).err());
    ctx.tell_part("check");
    let whole = work_out(ctx, branch, fixed)?;
    Ok(Preview {
        base: whole.base.branch.clone(),
        onto: short(&whole.base.full_ref()).to_string(),
        pulled: whole.pulled,
        base_diverged: whole.diverged,
        branches: whole.branches.into_iter().map(|w| w.shown).collect(),
        basis: whole.basis,
        offline,
    })
}

/// Move the branches as [`preview`] showed them, archive the landed ones named in `archived`, and
/// with `push` replace the remote branches and let the requests merge into the branches now below.
pub fn run(
    ctx: &RepoCtx,
    branch: &str,
    fixed: &[String],
    basis: &str,
    archived: &[String],
    push: bool,
) -> Result<Synced, String> {
    let (whole, moved) = {
        let _lane = ctx.write_lane();
        ensure_idle(ctx)?;
        let whole = work_out(ctx, branch, fixed)?;
        if whole.basis != basis {
            return Err("The stack changed since it was shown. Look at it again.".into());
        }
        let moved = move_all(ctx, &whole, archived)?;
        (whole, moved)
    };
    let mut problems = Vec::new();
    let mut said = moved;
    if push {
        let (pushes, requests): (Vec<Rebased>, Vec<(u64, String)>) = {
            let request = |w: &Worked| Some((w.shown.request?, w.shown.request_base.clone()?));
            let requests = whole.branches.iter().filter_map(request).collect();
            (whole.branches.into_iter().filter_map(|w| w.push).collect(), requests)
        };
        let count = pushes.len();
        match forge::outgoing::push_rebased(ctx, &pushes) {
            Ok(()) if count > 0 => said.push(format!("pushed {}", counted(count, "branch", "branches"))),
            Ok(()) => {}
            Err(e) => problems.push(e.trim().to_string()),
        }
        // A request whose branch did not get there keeps its base.
        if problems.is_empty() && !requests.is_empty() {
            ctx.tell_part("requests");
            match forge::connect(ctx) {
                Err(e) => problems.push(e),
                Ok((fr, client)) => {
                    for (number, base) in requests {
                        match forge::set_base(&client, &fr, number, &base) {
                            Ok(()) => said.push(format!("request {number} merges into {base}")),
                            Err(e) => problems.push(format!("Request {number} still merges into another branch: {e}")),
                        }
                    }
                }
            }
        }
    }
    let message = match said.is_empty() {
        true => format!("The stack is up to date with {}.", whole.base.branch),
        false => format!("Synced the stack: {}.", said.join(", ")),
    };
    Ok(Synced { message, problems })
}

fn counted(n: usize, one: &str, many: &str) -> String {
    format!("{n} {}", if n == 1 { one } else { many })
}

/// Move, archive and pull in one undo step. Gives what was done, in words.
fn move_all(ctx: &RepoCtx, whole: &Whole, archived: &[String]) -> Result<Vec<String>, String> {
    let head = current_branch(ctx).ok();
    let base = &whole.base;
    let mut said = Vec::new();
    let mut refs = Vec::new();
    if whole.pulled > 0 {
        refs.push(RefChange::branch(&base.branch, Some(base.local.clone()), Some(base.tip.clone())));
        said.push(format!("pulled {} into {}", counted(whole.pulled, "commit", "commits"), base.branch));
    }
    let rebased: Vec<&Worked> = whole.branches.iter().filter(|w| w.shown.plan == Plan::Rebased).collect();
    for w in &rebased {
        refs.push(RefChange::branch(&w.shown.branch, Some(w.before.clone()), Some(w.after.clone())));
    }
    if !rebased.is_empty() {
        said.push(format!("rebased {}", counted(rebased.len(), "branch", "branches")));
    }
    let mut gone: Vec<&Worked> = Vec::new();
    for name in archived {
        let landed = whole.branches.iter().find(|w| w.shown.branch == *name && w.shown.plan == Plan::Landed);
        let w = landed.ok_or_else(|| format!("{name} has changes that are nowhere else, so it is not archived."))?;
        if head.as_ref() == Some(name) || worktrees::checked_out_elsewhere(ctx, name).is_some() {
            return Err(format!("{name} is checked out. Switch to another branch first."));
        }
        refs.push(RefChange::branch(name, Some(w.before.clone()), None));
        gone.push(w);
    }
    if !gone.is_empty() {
        said.push(format!("archived {}", counted(gone.len(), "branch", "branches")));
    }
    if refs.is_empty() {
        return Ok(said);
    }
    let here = head.as_deref().and_then(|h| {
        let full = format!("refs/heads/{h}");
        let c = refs.iter().find(|c| c.name == full)?;
        Some((h, c.after.clone()?))
    });
    // Old and new patches can be compared when the rebased branches are one line.
    let top = rebased.last().filter(|t| {
        let line = nesting::load(ctx).ancestors(&t.shown.branch);
        rebased.iter().all(|w| w.shown.branch == t.shown.branch || line.contains(&w.shown.branch))
    });
    let rewrite = top.map(|t| Rewrite {
        onto: base.tip.clone(),
        old: t.before.clone(),
        new: vec![NewTip { branch: t.shown.branch.clone(), tip: t.after.clone() }],
    });
    let landing = Landing {
        label: &format!("Sync the stack on {}", base.branch),
        refs,
        here: here.as_ref().map(|(h, _)| *h),
        back: TakeBack::Files,
        rewrite,
        parents: Vec::new(),
    };
    land(ctx, landing, || match &here {
        // Refuses when that would overwrite uncommitted changes.
        Some((_, tip)) => ctx.run(&["reset", "--keep", "-q", tip]).map(|_| ()),
        None => Ok(()),
    })?;
    for w in &whole.branches {
        // A branch whose parent landed goes under the one it builds on now.
        let parent = nesting::load(ctx).parents.get(&w.shown.branch).cloned();
        if w.shown.plan != Plan::Landed && parent.is_some_and(|p| p != w.shown.onto) {
            nesting::set_parent(ctx, &w.shown.branch, Some(&w.shown.onto).filter(|p| **p != base.branch).map(String::as_str))?;
        }
    }
    for w in gone {
        let name = &w.shown.branch;
        let _ = archive::keep_branch(ctx, name, &w.before, None);
        // Its settings go with it, as with `git branch -D`.
        let _ = ctx.run(&["config", "--local", "--remove-section", &format!("branch.{name}")]);
        log::info!("archived {name}, was {}", git::short_sha(&w.before));
    }
    Ok(said)
}
