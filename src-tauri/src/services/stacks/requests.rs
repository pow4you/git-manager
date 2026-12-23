//! Stacked pull and merge requests: one per branch, each merging into the branch below, for a
//! branch and everything under it. GitLab shows such a chain as a stack by itself; on GitHub the
//! requests are linked as one with a call of its own (`github::link_stack`). A branch is pushed
//! plainly here: one that its remote has other commits of has to be synced first ([`super::sync`]).

use std::collections::HashMap;

use serde::{Deserialize, Serialize};

use super::Member;
use crate::core::repo_ctx::RepoCtx;
use crate::services::forge::{self, Kind, PullRequest, github, outgoing};

/// One branch and its request.
#[derive(Serialize, Debug, Clone, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct StackRequest {
    pub branch: String,
    /// The branch it merges into: the one below.
    pub base: String,
    /// Its open request, when it has one.
    pub number: Option<u64>,
    pub url: Option<String>,
    /// That request merges into this branch now, which is not `base`.
    pub base_now: Option<String>,
    /// The request's title, else a suggested one.
    pub title: String,
    /// A suggested description for a new one.
    pub body: String,
    /// Commits it adds to the branch below.
    pub commits: usize,
    /// It is not on the forge yet, or older there; it is pushed first.
    pub push: bool,
}

/// The requests of a stack.
#[derive(Serialize, Debug, Clone, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct StackRequests {
    pub kind: Kind,
    /// Lowest branch first.
    pub requests: Vec<StackRequest>,
    /// Why they cannot be opened now, when that is so.
    pub problem: Option<String>,
}

/// What the user wrote for a new request.
#[derive(Deserialize, Debug, Clone)]
#[serde(rename_all = "camelCase")]
pub struct NewText {
    pub branch: String,
    pub title: String,
    #[serde(default)]
    pub body: String,
}

/// What came of it.
#[derive(Serialize, Debug, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct Opened {
    pub message: String,
    /// What did not work; the steps before it are done.
    pub problems: Vec<String>,
}

/// The branch and those below it that have commits of their own, lowest first, with the name of
/// the base on the forge.
fn line(ctx: &RepoCtx, branch: &str, fixed: &[String]) -> Result<(Vec<Member>, String), String> {
    let stack = super::of(ctx, branch, fixed)?;
    let mut line = Vec::new();
    let mut at = Some(branch.to_string());
    while let Some(m) = at.and_then(|b| stack.members.iter().find(|m| m.name == b)) {
        at = m.parent.clone();
        if !m.own.is_empty() {
            line.push(m.clone());
        }
    }
    line.reverse();
    Ok((line, stack.base.on_remote().to_string()))
}

/// The requests of `branch` and those below it, asked from the forge now. `fixed`: see
/// [`super::load`].
pub fn look(ctx: &RepoCtx, branch: &str, fixed: &[String]) -> Result<StackRequests, String> {
    let (fr, client) = forge::connect(ctx)?;
    let open = forge::open_requests(&client, &fr)?;
    let (line, base) = line(ctx, branch, fixed)?;
    if line.is_empty() {
        return Err(format!("{branch} has no commits to ask for."));
    }
    let subjects = super::subjects(ctx, line.iter().flat_map(|m| m.own.iter().map(|c| c.hash.as_str())))?;
    let mut below = base;
    let mut problem = None;
    let mut requests = Vec::new();
    for m in line {
        let there = ctx.rev(&format!("refs/remotes/{}/{}", fr.remote, m.name));
        if let Some(t) = &there
            && !ctx.is_ancestor(t, &m.tip)?
        {
            problem.get_or_insert(format!("{} has other commits on {}. Sync the stack first.", m.name, fr.remote));
        }
        // Newest first, as a request's text lists them.
        let own: Vec<String> = m
            .own
            .iter()
            .rev()
            .filter(|c| c.parents.len() == 1)
            .filter_map(|c| subjects.get(&c.hash).cloned())
            .collect();
        let has = open.iter().find(|r| !r.fork && r.head == m.name);
        requests.push(StackRequest {
            number: has.map(|r| r.number),
            url: has.map(|r| r.url.clone()),
            base_now: has.map(|r| r.base.clone()).filter(|b| *b != below),
            title: has.map_or_else(|| forge::title_for(&m.name, &own), |r| r.title.clone()),
            body: if own.len() > 1 { forge::bullet_list(&own) } else { String::new() },
            commits: m.own.len(),
            push: there.as_deref() != Some(m.tip.as_str()),
            base: std::mem::replace(&mut below, m.name.clone()),
            branch: m.name,
        });
    }
    Ok(StackRequests { kind: fr.kind, requests, problem })
}

/// Push the branches, open the missing requests from the bottom up and let the others merge into
/// the branch below them; with `link`, make them a stack on GitHub. The first thing that fails ends
/// it, since each request builds on the one before.
pub fn open(
    ctx: &RepoCtx,
    branch: &str,
    fixed: &[String],
    texts: &[NewText],
    draft: bool,
    link: bool,
) -> Result<Opened, String> {
    let plan = look(ctx, branch, fixed)?;
    if let Some(p) = plan.problem {
        return Err(p);
    }
    let texts: HashMap<&str, &NewText> = texts.iter().map(|t| (t.branch.as_str(), t)).collect();
    let untitled = |r: &&StackRequest| {
        r.number.is_none() && texts.get(r.branch.as_str()).is_none_or(|t| t.title.trim().is_empty())
    };
    if let Some(r) = plan.requests.iter().find(untitled) {
        return Err(format!("Give the request of {} a title.", r.branch));
    }
    let (fr, client) = forge::connect(ctx)?;
    let mut numbers: Vec<u64> = Vec::new();
    let (mut opened, mut changed) = (0, 0);
    let mut one = |r: &StackRequest| -> Result<u64, String> {
        if r.push {
            outgoing::push(ctx, &r.branch, None)?;
        }
        match r.number {
            None => {
                let t = texts[r.branch.as_str()];
                let new: PullRequest = forge::create_request(ctx, &r.branch, &r.base, &t.title, &t.body, draft)?;
                opened += 1;
                Ok(new.number)
            }
            Some(n) => {
                if r.base_now.is_some() {
                    forge::set_base(&client, &fr, n, &r.base)?;
                    changed += 1;
                }
                Ok(n)
            }
        }
    };
    let mut problems = Vec::new();
    for r in &plan.requests {
        match one(r) {
            Ok(n) => numbers.push(n),
            Err(e) => {
                problems.push(format!("{}: {}", r.branch, e.trim()));
                break;
            }
        }
    }
    if link && fr.kind == Kind::Github && problems.is_empty() && numbers.len() > 1
        && let Err(e) = github::link_stack(&client, &fr, &numbers)
    {
        problems.push(format!("The requests are open, but GitHub did not link them as a stack: {}", e.trim()));
    }
    let mut said = Vec::new();
    if opened > 0 {
        said.push(format!("opened {opened}"));
    }
    if changed > 0 {
        said.push(format!("changed the base of {changed}"));
    }
    let message = match said.is_empty() {
        true => "No request was opened or changed.".to_string(),
        false => format!("Stacked requests: {}.", said.join(", ")),
    };
    Ok(Opened { message, problems })
}
