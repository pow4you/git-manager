//! Stacks: branches on top of each other, from the parent branches (`services/branches/nesting.rs`)
//! down to the long-lived branch they start from. Whether they would still apply there ([`trial`]),
//! bringing them up to date ([`sync`]), a request per branch ([`requests`]), and the commits to
//! check with the runner ([`commits`]). See `README.md`.

pub mod requests;
pub mod sync;
pub mod trial;

use std::collections::{BTreeMap, HashMap, HashSet};

use serde::Serialize;

use crate::core::repo_ctx::RepoCtx;
use crate::services::branches::{self, branching, nesting};
use crate::services::runs::checks::{self, CommitCheck};

/// A commit of a branch.
#[derive(Debug, Clone, PartialEq)]
pub(crate) struct Commit {
    pub hash: String,
    pub parents: Vec<String>,
}

/// A branch of a stack.
#[derive(Debug, Clone)]
pub(crate) struct Member {
    pub name: String,
    pub tip: String,
    /// The branch below it in the stack; None when it starts from the base.
    pub parent: Option<String>,
    /// The commits it has that the base and the branch below do not, oldest first.
    pub own: Vec<Commit>,
}

/// The long-lived branch a stack starts from.
#[derive(Debug, Clone, PartialEq)]
pub(crate) struct Base {
    /// Its local name, e.g. `main`.
    pub branch: String,
    /// Where the local branch is.
    pub local: String,
    /// Its upstream as a full ref, when it has one that exists.
    pub upstream: Option<String>,
    /// The commit stacks go on: the upstream's, unless the local branch is ahead of it.
    pub tip: String,
}

impl Base {
    /// The ref that is at [`Self::tip`].
    pub fn full_ref(&self) -> String {
        match &self.upstream {
            Some(u) if self.tip != self.local => u.clone(),
            _ => format!("refs/heads/{}", self.branch),
        }
    }

    /// Its name on the remote.
    pub fn on_remote(&self) -> &str {
        let upstream = self.upstream.as_deref().and_then(|u| u.strip_prefix("refs/remotes/"));
        upstream.and_then(|u| u.split_once('/')).map_or(&self.branch, |(_, name)| name)
    }
}

/// Branches that build on each other, those below first.
#[derive(Debug, Clone)]
pub(crate) struct Stack {
    pub base: Base,
    pub members: Vec<Member>,
}

/// Every local branch with its tip and upstream.
struct Heads {
    /// Name to tip and full name of the upstream, newest commit first in `order`.
    of: HashMap<String, (String, Option<String>)>,
    order: Vec<String>,
    /// Remote-tracking branches by full ref.
    remote: HashMap<String, String>,
}

fn heads(ctx: &RepoCtx) -> Result<Heads, String> {
    let out = ctx.run(&[
        "for-each-ref",
        "--sort=-committerdate",
        "--format=%(refname)%1f%(objectname)%1f%(upstream)",
        "refs/heads",
        "refs/remotes",
    ])?;
    let mut heads = Heads { of: HashMap::new(), order: Vec::new(), remote: HashMap::new() };
    for line in out.lines() {
        let f: Vec<&str> = line.split('\x1f').collect();
        let [name, tip, upstream] = f[..] else { continue };
        if let Some(branch) = name.strip_prefix("refs/heads/") {
            heads.order.push(branch.to_string());
            let upstream = Some(upstream.to_string()).filter(|u| !u.is_empty());
            heads.of.insert(branch.to_string(), (tip.to_string(), upstream));
        } else {
            heads.remote.insert(name.to_string(), tip.to_string());
        }
    }
    Ok(heads)
}

/// The commits that any of `tips` has and `base` does not, children before their parents.
fn beyond(ctx: &RepoCtx, base: &str, tips: &[&str]) -> Result<Vec<Commit>, String> {
    // From stdin: a few hundred branches would not fit on a command line.
    let input: String = std::iter::once(format!("^{base}\n")).chain(tips.iter().map(|t| format!("{t}\n"))).collect();
    let out = ctx.run_with_input(&["rev-list", "--topo-order", "--parents", "--stdin"], input.as_bytes())?;
    Ok(out
        .lines()
        .filter_map(|l| {
            let mut ids = l.split(' ').map(str::to_string);
            Some(Commit { hash: ids.next()?, parents: ids.collect() })
        })
        .collect())
}

/// The stacks of these branches (all of them without `only`), leaving `most` of the newest at
/// most. `fixed` names long-lived branches the window knows of besides the default one and those of
/// the layout: they carry stacks and are not in one.
pub(crate) fn load(ctx: &RepoCtx, fixed: &[String], only: Option<&str>, most: usize) -> Result<Vec<Stack>, String> {
    let default = branches::default_branch(ctx).ok_or("There is no default branch to build on.")?;
    let heads = heads(ctx)?;
    let layout = branching::rules_for(ctx).layout;
    let mut long_lived: HashSet<&str> = fixed.iter().map(String::as_str).collect();
    long_lived.insert(&default);
    if !layout.kind.is_empty() {
        long_lived.extend([layout.integration.as_str(), &layout.testing, &layout.production]);
    }
    let nest = nesting::load(ctx);
    // The branch below, and the long-lived one at the bottom. A parent that is gone counts as none.
    let below = |b: &str| {
        let p = nest.parents.get(b).filter(|p| heads.of.contains_key(*p) && !nest.ancestors(p).iter().any(|a| a == b))?;
        Some(p.clone())
    };
    let line = |b: &str| {
        let mut line = Vec::new();
        let mut at = b.to_string();
        loop {
            match below(&at) {
                Some(p) if long_lived.contains(p.as_str()) => return (line, p),
                Some(p) if p != b && !line.contains(&p) => {
                    line.push(p.clone());
                    at = p;
                }
                _ => return (line, default.clone()),
            }
        }
    };
    // By base and by the branch at the bottom.
    let mut found: BTreeMap<(String, String), Vec<String>> = BTreeMap::new();
    let wanted = match only {
        Some(b) if long_lived.contains(b) => return Err(format!("{b} is what stacks build on, not part of one.")),
        Some(b) if !heads.of.contains_key(b) => return Err(format!("{b} is not a local branch.")),
        Some(b) => Some(line(b).0.last().cloned().unwrap_or_else(|| b.to_string())),
        None => None,
    };
    for b in heads.order.iter().filter(|b| !long_lived.contains(b.as_str())) {
        let (under, base) = line(b);
        let root = under.last().unwrap_or(b).clone();
        if wanted.as_ref().is_none_or(|w| *w == root) {
            found.entry((base, root)).or_default().push(b.clone());
        }
    }
    let mut names: Vec<((String, String), Vec<String>)> = found.into_iter().collect();
    // The stacks with the newest commits, when there are too many.
    let age = |all: &Vec<String>| heads.order.iter().position(|b| all.contains(b)).unwrap_or(usize::MAX);
    names.sort_by_key(|(_, all)| age(all));
    let mut count = 0;
    names.retain(|(_, all)| {
        count += all.len();
        count <= most || only.is_some()
    });

    let mut bases: HashMap<String, (Base, Vec<Commit>)> = HashMap::new();
    let mut stacks = Vec::new();
    for ((base_name, _), _) in &names {
        if bases.contains_key(base_name) {
            continue;
        }
        let (local, upstream) = heads.of.get(base_name).cloned().ok_or(format!("{base_name} is not a local branch."))?;
        let upstream = upstream.filter(|u| heads.remote.contains_key(u));
        let there = upstream.as_ref().map(|u| heads.remote[u].clone());
        let tip = match there {
            Some(t) if t != local && !ctx.is_ancestor(&t, &local)? => t,
            _ => local.clone(),
        };
        let tips: Vec<&str> = names
            .iter()
            .filter(|((b, _), _)| b == base_name)
            .flat_map(|(_, all)| all.iter().map(|b| heads.of[b].0.as_str()))
            .collect();
        let commits = beyond(ctx, &tip, &tips)?;
        bases.insert(base_name.clone(), (Base { branch: base_name.clone(), local, upstream, tip }, commits));
    }
    for ((base_name, _), mut all) in names {
        let (base, commits) = &bases[&base_name];
        let at: HashMap<&str, usize> = commits.iter().enumerate().map(|(i, c)| (c.hash.as_str(), i)).collect();
        let reach = |tip: &str| {
            let mut seen = HashSet::new();
            let mut todo: Vec<usize> = at.get(tip).copied().into_iter().collect();
            while let Some(i) = todo.pop() {
                if seen.insert(i) {
                    todo.extend(commits[i].parents.iter().filter_map(|p| at.get(p.as_str())));
                }
            }
            seen
        };
        all.sort_by_cached_key(|b| (line(b).0.len(), b.clone()));
        let reached: HashMap<String, HashSet<usize>> =
            all.iter().map(|b| (b.clone(), reach(&heads.of[b].0))).collect();
        let members = all
            .iter()
            .map(|b| {
                let parent = line(b).0.first().cloned();
                let theirs = parent.as_ref().and_then(|p| reached.get(p));
                let mut own: Vec<usize> =
                    reached[b].iter().copied().filter(|i| theirs.is_none_or(|t| !t.contains(i))).collect();
                own.sort_unstable_by(|a, b| b.cmp(a));
                Member {
                    name: b.clone(),
                    tip: heads.of[b].0.clone(),
                    parent,
                    own: own.into_iter().map(|i| commits[i].clone()).collect(),
                }
            })
            .collect();
        stacks.push(Stack { base: base.clone(), members });
    }
    Ok(stacks)
}

/// The stack a branch is in.
pub(crate) fn of(ctx: &RepoCtx, branch: &str, fixed: &[String]) -> Result<Stack, String> {
    load(ctx, fixed, Some(branch), usize::MAX)?.pop().ok_or_else(|| format!("{branch} is not in a stack."))
}

/// A commit of a stack, for the list that is checked.
#[derive(Serialize, Debug, Clone, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct StackCommit {
    /// The full hash.
    pub hash: String,
    /// Its subject line.
    pub subject: String,
    /// The lowest branch of the stack that has it.
    pub branch: String,
}

/// The commits of the stack `branch` is in, the lowest branch first and each branch's oldest first.
pub fn commits(ctx: &RepoCtx, branch: &str, fixed: &[String]) -> Result<Vec<StackCommit>, String> {
    let stack = of(ctx, branch, fixed)?;
    let all: Vec<(&str, &str)> =
        stack.members.iter().flat_map(|m| m.own.iter().map(|c| (c.hash.as_str(), m.name.as_str()))).collect();
    let subjects = subjects(ctx, all.iter().map(|(hash, _)| *hash))?;
    Ok(all
        .into_iter()
        .map(|(hash, branch)| StackCommit {
            hash: hash.to_string(),
            subject: subjects.get(hash).cloned().unwrap_or_default(),
            branch: branch.to_string(),
        })
        .collect())
}

/// What is known about commits from checks.
#[derive(Serialize, Debug, Clone, Default)]
#[serde(rename_all = "camelCase")]
pub struct Checked {
    /// The newest result of each checked commit, by hash.
    pub checks: HashMap<String, CommitCheck>,
    /// The commits without one in stacks where another commit has one.
    pub untested: Vec<String>,
}

/// How the checked commits went, and which commits of the same stacks were not checked. Asks for
/// no branches when nothing was ever checked.
pub fn checked(ctx: &RepoCtx, fixed: &[String]) -> Result<Checked, String> {
    let checks = checks::known(ctx);
    if checks.is_empty() {
        return Ok(Checked::default());
    }
    let mut untested = Vec::new();
    for stack in load(ctx, fixed, None, trial::MOST_BRANCHES)? {
        let all = || stack.members.iter().flat_map(|m| m.own.iter().map(|c| &c.hash));
        if all().any(|h| checks.contains_key(h)) {
            untested.extend(all().filter(|h| !checks.contains_key(*h)).cloned());
        }
    }
    Ok(Checked { checks, untested })
}

/// The subject lines of these commits, by hash.
pub(crate) fn subjects<'a>(ctx: &RepoCtx, hashes: impl Iterator<Item = &'a str>) -> Result<HashMap<String, String>, String> {
    let input: String = hashes.map(|h| format!("{h}\n")).collect();
    if input.is_empty() {
        return Ok(HashMap::new());
    }
    let out = ctx.run_with_input(&["log", "--no-walk=unsorted", "--stdin", "--format=%H %s"], input.as_bytes())?;
    Ok(out.lines().filter_map(|l| l.split_once(' ')).map(|(h, s)| (h.to_string(), s.to_string())).collect())
}
