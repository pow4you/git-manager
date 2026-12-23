//! Absorb (M49): what is staged goes into the earlier commits of the branch it belongs to, instead
//! of a "fix typo" commit on top.
//!
//! [`plan`] walks the branch from its newest commit down. A block goes to the latest commit it
//! cannot be moved past: one that wrote the lines it changes (or lines right next to them), or one
//! it has a strong link to (`evidence::edges`: it uses a name the commit adds, tests what it
//! changes, …). A block that can be moved past all of them goes where a commit needs it, where the
//! same definition was changed, where another block that needs it goes, or where a weak link
//! (`together::weak`) points; else it stays staged. Every block says why.
//!
//! The walk stops at pushed commits, merges and other people's commits unless [`Allow`] says
//! otherwise. A few commits behind the stop are still read, to say where a block belongs.
//!
//! [`check`] and [`apply`] write the result in memory: the blocks as drafts on top of HEAD (by the
//! executor), then the commits from the oldest target up again, each target with its draft merged
//! in. The last tree has to be the one of the last draft, which is what committing everything on
//! top would give. Only the branch moves then: the index and the files stay as they are, so what
//! was not absorbed is still staged.

use std::collections::{HashMap, HashSet};

use serde::{Deserialize, Serialize};

use super::evidence::{self, Why};
use super::execute::{self, Landing, PlannedCommit, TakeBack, land};
use super::together::{self, Hint, Weak};
use super::units::{self, Atom, Block, Changes};
use super::{Unit, load, unit};
use crate::core::git;
use crate::core::repo_ctx::RepoCtx;
use crate::core::repo_state::{current_branch, ensure_idle};
use crate::services::branches;
use crate::services::changes::reading::{FileChange, Status, file_name};
use crate::services::history::missing;
use crate::services::rewrite::in_memory::{Dates, amend, merge_trees, replay};
use crate::services::rewrite::precheck::StepConflict;
use crate::services::rewrite::receipt::{self, Receipt};
use crate::services::undo::{NewTip, RefChange, Rewrite};

/// Commits of the branch that are looked at.
const MAX_COMMITS: usize = 50;
/// Commits read behind the one the walk stopped at, to say where a block belongs.
const BEHIND: usize = 10;
/// A commit with more blocks than this is compared by its lines only.
const MAX_LINKED: usize = 600;

/// Commits that may be rewritten although Absorb stops at them by itself.
#[derive(Deserialize, Debug, Clone, Copy, Default)]
#[serde(rename_all = "camelCase", default)]
pub struct Allow {
    /// Commits a remote already has.
    pub pushed: bool,
    /// Merge commits. They are made again with the same files and never take a change themselves.
    pub merges: bool,
    /// Commits by someone else.
    pub authors: bool,
}

/// Why the walk stops at a commit.
#[derive(Serialize, Debug, Clone, Copy, PartialEq)]
#[serde(rename_all = "camelCase")]
pub enum Stop {
    /// A remote already has it.
    Pushed,
    /// It is a merge.
    Merge,
    /// Someone else wrote it.
    Author,
}

/// A commit of the branch.
#[derive(Serialize, Debug, Clone)]
#[serde(rename_all = "camelCase")]
pub struct Target {
    /// The full hash.
    pub hash: String,
    /// The subject line.
    pub subject: String,
    /// The author's name.
    pub author: String,
    /// Author date, unix seconds.
    pub time: i64,
    /// It is a merge, which takes no changes.
    pub merge: bool,
}

/// The commit the walk stopped at.
#[derive(Serialize, Debug, Clone)]
#[serde(rename_all = "camelCase")]
pub struct Stopped {
    /// Why.
    pub why: Stop,
    /// The commit.
    pub at: Target,
}

/// Where everything that is staged would go.
#[derive(Serialize, Debug)]
#[serde(rename_all = "camelCase")]
pub struct Plan {
    /// The checked-out branch.
    pub branch: String,
    /// Its tip; [`apply`] refuses when it moved.
    pub head: String,
    /// The commits that can be rewritten, newest first.
    pub commits: Vec<Target>,
    /// The staged blocks, each with the reason it goes where it goes.
    pub units: Vec<Unit>,
    /// The commit each block goes into; None stays staged.
    pub targets: Vec<Option<String>>,
    /// Where the walk stopped, unless it reached the start of the branch.
    pub stopped: Option<Stopped>,
}

/// The blocks and lines that go into one commit.
#[derive(Deserialize, Debug, Clone)]
#[serde(rename_all = "camelCase")]
pub struct Group {
    /// The commit's hash.
    pub commit: String,
    /// Block and line ids.
    pub units: Vec<String>,
}

/// What absorbing would do.
#[derive(Serialize, Debug)]
#[serde(rename_all = "camelCase")]
pub struct Check {
    /// The commits it rewrites.
    pub receipt: Receipt,
    /// The commit that would conflict: a target its changes do not fit in, or a later commit that
    /// no longer applies. Without one the branch ends with the same files as a commit on top.
    pub conflict: Option<StepConflict>,
}

// ---------------------------------------------------------------------------------------------
// The commits of the branch

/// A commit of the branch, with what is needed to rewrite it.
#[derive(Debug, Clone)]
struct Commit {
    about: Target,
    email: String,
    parents: Vec<String>,
}

/// The commits of the checked-out branch that no other line of work has, newest first, along first
/// parents. On the default branch that is every commit.
fn own_commits(ctx: &RepoCtx, branch: &str) -> Result<Vec<Commit>, String> {
    let info = branches::list(ctx)?;
    let not: Vec<String> = if info.default_branch.as_deref() == Some(branch) {
        Vec::new()
    } else {
        let local = info.parents.get(branch).or(info.default_branch.as_ref());
        let remote = info.default_remote_branch.as_ref();
        (local.map(|b| format!("^refs/heads/{b}")).into_iter())
            .chain(remote.map(|b| format!("^refs/remotes/{b}")))
            .collect()
    };
    let count = MAX_COMMITS.to_string();
    let format = "--format=%H%x1f%P%x1f%an%x1f%ae%x1f%at%x1f%s%x1e";
    let mut args = vec!["log", "--first-parent", format, "-n", &count, "HEAD"];
    args.extend(not.iter().map(String::as_str));
    args.push("--");
    let out = ctx.run(&args)?;
    Ok(git::records(&out, '\x1e')
        .filter_map(|r| {
            let f: Vec<&str> = r.splitn(6, '\x1f').collect();
            let [hash, parents, author, email, time, subject] = f[..] else { return None };
            let parents: Vec<String> = parents.split_whitespace().map(str::to_string).collect();
            Some(Commit {
                about: Target {
                    hash: hash.to_string(),
                    subject: subject.trim_end().to_string(),
                    author: author.to_string(),
                    time: time.parse().unwrap_or(0),
                    merge: parents.len() > 1,
                },
                email: email.to_string(),
                parents,
            })
        })
        .collect())
}

/// How many of `commits` (newest first) can be rewritten, and why not the next one.
fn reach(ctx: &RepoCtx, commits: &[Commit], allow: Allow) -> Result<(usize, Option<Stop>), String> {
    let count = MAX_COMMITS.to_string();
    let local = ctx.run(&["rev-list", "--first-parent", "-n", &count, "HEAD", "--not", "--remotes"])?;
    let local: HashSet<&str> = local.lines().collect();
    let me = ctx.try_run(&["config", "--get", "user.email"]).unwrap_or_default().trim().to_lowercase();
    for (i, c) in commits.iter().enumerate() {
        let stop = if !allow.pushed && !local.contains(c.about.hash.as_str()) {
            Stop::Pushed
        } else if !allow.merges && c.about.merge {
            Stop::Merge
        } else if !allow.authors && !me.is_empty() && c.email.to_lowercase() != me {
            Stop::Author
        } else {
            continue;
        };
        return Ok((i, Some(stop)));
    }
    Ok((commits.len(), None))
}

// ---------------------------------------------------------------------------------------------
// Lines

/// Lines of a file as a stretch: from the start of one line to the start of another, both counted
/// from 0. An empty one is the place between two lines.
type Stretch = (i64, i64);

/// The stretch a hunk's `start,count` stands for; an empty one starts after line `start`.
fn stretch(start: u32, count: u32) -> Stretch {
    let from = if count == 0 { i64::from(start) } else { i64::from(start) - 1 };
    (from, from + i64::from(count))
}

/// The lines of the old file each block changes: a removed line, or the place a line is added.
fn places(ch: &Changes, b: &Block) -> Vec<Stretch> {
    let mut out: Vec<Stretch> = b
        .atoms
        .iter()
        .map(|&a| &ch.atoms[a])
        .map(|a| (a.at as i64, a.at as i64 + i64::from(a.removal)))
        .collect();
    out.dedup();
    out
}

/// How a change meets a commit in one file.
#[derive(Debug, Clone, Copy, PartialEq)]
enum Meets {
    /// It changes lines the commit wrote.
    Lines,
    /// It changes lines right next to them. Git takes the two for one change.
    Next,
    /// One of the two adds, deletes or replaces the whole file.
    File,
}

/// Whether a change at `places` cannot be moved past a commit that did `f` to the same file; else
/// the places as they were before that commit.
fn past(f: &FileChange, places: &mut [Stretch]) -> Option<Meets> {
    let hunks: Vec<(Stretch, Stretch)> = f
        .hunks
        .iter()
        .map(|h| (stretch(h.old_start, h.old_count), stretch(h.new_start, h.new_count)))
        .collect();
    let any = |hit: &dyn Fn(Stretch, Stretch) -> bool| places.iter().any(|&p| hunks.iter().any(|&(_, n)| hit(p, n)));
    if any(&|p, n| p.0 < n.1 && n.0 < p.1) {
        return Some(Meets::Lines);
    }
    if any(&|p, n| p.0 <= n.1 && n.0 <= p.1) {
        return Some(Meets::Next);
    }
    for p in places {
        let grown: i64 = hunks.iter().filter(|(_, n)| n.1 < p.0).map(|(o, n)| (n.1 - n.0) - (o.1 - o.0)).sum();
        *p = (p.0 - grown, p.1 - grown);
    }
    None
}

/// The same for a block and everything a commit did.
fn meets(ch: &Changes, b: &Block, commit: &Changes, places: &mut [Stretch]) -> Option<Meets> {
    let f = commit.files.iter().find(|f| f.path == b.path)?;
    // A commit that adds the file wrote its lines like any other change.
    let lines = matches!(f.status, Status::Modified | Status::Added) && ch.files[b.file].status == Status::Modified;
    let whole = b.whole || f.whole || !lines;
    if whole { Some(Meets::File) } else { past(f, places) }
}

// ---------------------------------------------------------------------------------------------
// Where each block goes

/// What the staged blocks have to do with one commit, by block.
#[derive(Default)]
struct Links {
    /// The block needs the commit, and why.
    needs: HashMap<usize, String>,
    /// The commit needs the block.
    needed: HashMap<usize, String>,
    /// The commit changed the same definition.
    same: HashMap<usize, String>,
    /// How sure a weak link is, and why.
    weak: HashMap<usize, (f64, String)>,
}

/// Why a staged block needs a commit it has this link to; None for links that only say that two
/// changes are alike.
fn needs_because(why: &Why) -> Option<String> {
    Some(match why {
        Why::Uses(n) => format!("Uses {n}, which it adds."),
        Why::Calls(n) => format!("Updates a call to {n}, which it changes."),
        Why::Tests(n) | Why::Runs(n) => format!("Tests {n}, which it changes."),
        Why::Follows(n) => format!("Uses {n}, which it changes."),
        Why::Drops(n) => format!("Removes {n}, which it stops using."),
        Why::Styles(n) => format!("Uses the style {n}, which it changes."),
        Why::Key(n) => format!("Reads {n}, which it changes."),
        Why::Rename(a, b) => format!("Renames {a} to {b}, as it does."),
        Why::Lockfile => "Goes with the lock file it changes.".into(),
        Why::ImportsFor | Why::Path(_) | Why::Moved | Why::Kind(_) => return None,
    })
}

/// Why a commit needs a staged block it has this link to.
fn needed_because(why: &Why) -> Option<String> {
    Some(match why {
        Why::Uses(n) | Why::Tests(n) => format!("It uses {n}, which this adds."),
        Why::Styles(n) => format!("It uses the style {n}, which this changes."),
        Why::Key(n) => format!("It reads {n}, which this changes."),
        Why::Rename(a, b) => format!("It renames {a} to {b} too."),
        Why::Lockfile => "The lock file for its dependencies.".into(),
        _ => return None,
    })
}

/// The links between the staged blocks and one commit.
fn links(ch: &Changes, commit: &Changes, history: &together::Together) -> Links {
    let mut out = Links::default();
    if ch.blocks.len() + commit.blocks.len() > MAX_LINKED {
        return out;
    }
    let both = ch.followed_by(commit);
    let (blocks, files) = (ch.blocks.len(), ch.files.len());
    for e in evidence::edges(&both) {
        match (e.from < blocks, e.to < blocks) {
            (true, false) => {
                if let Some(why) = needs_because(&e.why) {
                    out.needs.entry(e.from).or_insert(why);
                }
            }
            (false, true) => {
                if let Some(why) = needed_because(&e.why) {
                    out.needed.entry(e.to).or_insert(why);
                }
            }
            _ => {}
        }
    }
    for (i, b) in ch.blocks.iter().enumerate() {
        let made = commit.blocks.iter().filter(|c| c.path == b.path);
        let mut names = made.flat_map(|c| c.touched.added.iter().chain(&c.touched.changed)).map(|(_, n)| n);
        if let Some(n) = names.find(|n| b.touched.changed.iter().any(|(_, m)| m == *n)) {
            out.same.insert(i, format!("Changes {}, which it changed too.", units::last_part(n)));
        }
    }
    for Weak { from, to, strength, hint } in together::weak(&both, history) {
        if from >= files || to < files || both.files[from].path == both.files[to].path {
            continue;
        }
        let name = file_name(&both.files[to].path);
        let why = match hint {
            Hint::Named => format!("Goes with {name} by its name."),
            Hint::Before(times, of) => format!("Changed with {name} in {times} of {of} earlier commits."),
        };
        for (i, _) in ch.blocks.iter().enumerate().filter(|(_, b)| b.file == from) {
            out.weak.entry(i).or_insert((strength, why.clone()));
        }
    }
    out
}

/// Where a block goes. Commits are numbered from the newest one.
#[derive(Debug, Clone)]
struct Place {
    /// The commit; None stays staged.
    at: Option<usize>,
    /// The first commit it cannot go into, nor into any before: a merge or one behind the stop.
    floor: usize,
    /// Nothing ties it to its commit, so it may follow the blocks that need it.
    free: bool,
    /// It only adds lines, or is an import: it can go into any later commit too, so it goes along
    /// with the blocks that need it.
    adds: bool,
    /// Why.
    reason: String,
}

/// Why a block has no target although it belongs in a commit: `at` is that commit.
fn out_of_reach(at: &Commit, first: &Commit, stop: Option<Stop>) -> String {
    let subject = &at.about.subject;
    let Some(stop) = stop else {
        return format!("Belongs in the merge \"{subject}\", which takes no changes.");
    };
    if stop == Stop::Pushed {
        return format!("Belongs in \"{subject}\", which is already pushed.");
    }
    if at.about.merge {
        return format!("Belongs in the merge \"{subject}\".");
    }
    if at.about.hash != first.about.hash {
        let what = if stop == Stop::Merge { "the merge" } else { "the commit by someone else" };
        return format!("Belongs in \"{subject}\", before {what} \"{}\".", first.about.subject);
    }
    format!("Belongs in \"{subject}\" by {}.", at.about.author)
}

/// Where each block goes on its own evidence.
fn place(ch: &Changes, commits: &[Commit], read: &[Changes], reach: usize, stop: Option<Stop>, linked: &[Links]) -> Vec<Place> {
    let open = |k: &usize| *k < reach && !commits[*k].about.merge;
    (0..ch.blocks.len())
        .map(|i| {
            let b = &ch.blocks[i];
            let mut lines = places(ch, b);
            let adds = !b.whole && b.atoms.iter().all(|&a| !ch.atoms[a].removal);
            for (k, commit) in read.iter().enumerate() {
                let reason = match meets(ch, b, commit, &mut lines) {
                    Some(Meets::Lines) => Some("Changes lines it wrote.".to_string()),
                    Some(Meets::Next) => Some("Changes lines next to the ones it wrote.".to_string()),
                    Some(Meets::File) => Some(format!("It changes {} as a whole.", file_name(&b.path))),
                    None => linked[k].needs.get(&i).cloned(),
                };
                let Some(reason) = reason else { continue };
                if open(&k) {
                    return Place { at: Some(k), floor: k + 1, free: false, adds, reason };
                }
                let stop = stop.filter(|_| k >= reach);
                let first = &commits[reach.min(k)];
                return Place { at: None, floor: k.min(reach), free: true, adds: false, reason: out_of_reach(&commits[k], first, stop) };
            }
            let free = |at, reason| Place { at, floor: reach, free: true, adds: false, reason };
            let all = || (0..read.len()).filter(open);
            // The first commit that uses it, so that it is there from the start.
            if let Some(k) = all().rev().find(|&k| linked[k].needed.contains_key(&i)) {
                return free(Some(k), linked[k].needed[&i].clone());
            }
            if let Some(k) = all().find(|&k| linked[k].same.contains_key(&i)) {
                return free(Some(k), linked[k].same[&i].clone());
            }
            let sure = |k: usize| linked[k].weak.get(&i).map_or(0.0, |w| w.0);
            // The strongest one, and of equal ones the latest.
            if let Some(k) = all().rev().filter(|&k| sure(k) > 0.0).max_by(|&a, &b| sure(a).total_cmp(&sure(b))) {
                return free(Some(k), linked[k].weak[&i].1.clone());
            }
            free(None, "No commit here changed these lines or anything they need.".into())
        })
        .collect()
}

/// Keep the blocks that need each other in an order that works: a block never goes into an earlier
/// commit than one it needs. What nothing ties down follows the blocks that need it.
fn settle(ch: &Changes, places: &mut [Place]) {
    let edges = evidence::edges(ch);
    let mut needs: Vec<(usize, usize)> = Vec::new();
    let mut together: Vec<(usize, usize)> = Vec::new();
    for e in &edges {
        match e.why {
            Why::ImportsFor => {
                needs.push((e.to, e.from));
                places[e.from].adds |= places[e.from].at.is_some();
            }
            Why::Kind(_) => {}
            _ if e.why.directed() => needs.push((e.from, e.to)),
            _ => together.extend([(e.from, e.to), (e.to, e.from)]),
        }
    }
    for _ in 0..places.len() {
        let mut moved = false;
        for &(user, helper) in &needs {
            let Some(at) = places[user].at else { continue };
            let h = &places[helper];
            if h.free && at < h.floor && h.at.is_none_or(|k| k < at) {
                places[helper].at = Some(at);
                places[helper].reason = format!("{} needs it.", ch.blocks[user].symbol);
                moved = true;
            }
        }
        for helper in 0..places.len() {
            let h = &places[helper];
            // The earliest commit with a block that needs it, or none when they all stay staged.
            let users = needs.iter().filter(|(_, n)| *n == helper).map(|(u, _)| *u);
            let Some(first) = users.max_by_key(|&u| places[u].at) else { continue };
            let at = places[first].at;
            if h.adds && at < h.at {
                places[helper].at = at;
                places[helper].reason = format!("{} needs it.", ch.blocks[first].symbol);
                moved = true;
            }
        }
        for &(from, to) in &together {
            let Some(at) = places[from].at else { continue };
            let t = &places[to];
            if t.free && t.at.is_none() && at < t.floor {
                places[to].at = Some(at);
                places[to].reason = format!("Goes with {} in {}.", ch.blocks[from].symbol, file_name(&ch.blocks[from].path));
                moved = true;
            }
        }
        if !moved {
            break;
        }
    }
    // From here on blocks only go to later commits, so this ends.
    loop {
        let late = needs.iter().find_map(|&(user, helper)| {
            let at = places[user].at?;
            (places[helper].at.is_none_or(|k| k < at)).then_some((user, helper))
        });
        let Some((user, helper)) = late else { break };
        let name = &ch.blocks[helper].symbol;
        places[user].at = places[helper].at;
        places[user].reason = match places[helper].at {
            Some(_) => format!("Needs {name}, which goes here."),
            None => format!("Needs {name}, which stays staged."),
        };
    }
    for i in 0..places.len() {
        if let Some(by) = beside(ch, i).filter(|&by| places[by].at < places[i].at) {
            places[i].at = places[by].at;
            places[i].reason = format!("Blank lines next to {}.", ch.blocks[by].symbol);
        }
    }
}

/// For a block of added blank lines, the block whose added lines it follows directly.
fn beside(ch: &Changes, i: usize) -> Option<usize> {
    let b = &ch.blocks[i];
    let blank = |a: &Atom| !a.removal && a.text.trim().is_empty();
    if b.whole || !b.atoms.iter().all(|&a| blank(&ch.atoms[a])) {
        return None;
    }
    let first = &ch.atoms[*b.atoms.first()?];
    let above = first.new_no?.checked_sub(1)?;
    ch.blocks.iter().position(|o| o.file == b.file && o.atoms.iter().any(|&a| ch.atoms[a].new_no == Some(above)))
}

/// What is staged, for a branch that can be rewritten: the branch, its tip and the changes.
fn staged(ctx: &RepoCtx) -> Result<(String, String, Changes), String> {
    ensure_idle(ctx)?;
    let branch = current_branch(ctx)?;
    if !ctx.run(&["ls-files", "-u"])?.trim().is_empty() {
        return Err("Resolve the conflicts first.".into());
    }
    if !super::staged_anything(ctx) {
        return Err("Stage the changes to absorb first.".into());
    }
    let (head, ch) = load(ctx)?;
    Ok((branch, head, ch))
}

/// Where everything that is staged would go.
pub fn plan(ctx: &RepoCtx, allow: Allow) -> Result<Plan, String> {
    let (branch, head, ch) = staged(ctx)?;
    let mut commits = own_commits(ctx, &branch)?;
    let (reach, stop) = reach(ctx, &commits, allow)?;
    commits.truncate(reach + BEHIND);
    let hashes: Vec<String> = commits.iter().map(|c| c.about.hash.clone()).collect();
    missing::ensure(ctx, missing::Of::Commits(&hashes))?;
    let read: Vec<Changes> = evidence::changes_of(ctx, &hashes)?.into_iter().map(|files| units::read(ctx, files)).collect();
    let history = together::load(ctx, &head);
    let linked: Vec<Links> = read.iter().map(|c| links(&ch, c, &history)).collect();
    let mut places = place(&ch, &commits, &read, reach, stop, &linked);
    settle(&ch, &mut places);
    Ok(Plan {
        branch,
        head,
        units: places.iter().enumerate().map(|(i, p)| unit(&ch, i, Vec::new(), p.reason.clone())).collect(),
        targets: places.iter().map(|p| p.at.map(|k| hashes[k].clone())).collect(),
        stopped: stop.map(|why| Stopped { why, at: commits[reach].about.clone() }),
        commits: commits.into_iter().take(reach).map(|c| c.about).collect(),
    })
}

// ---------------------------------------------------------------------------------------------
// Rewriting

/// The branch rewritten in memory. No ref moved.
struct Rewritten {
    branch: String,
    /// The tip before.
    head: String,
    /// The commits rewritten, oldest first.
    old: Vec<Commit>,
    /// The new tip, or the commit that conflicts.
    tip: Result<String, StepConflict>,
    /// How many commits took changes.
    into: usize,
    /// How many blocks went into them.
    absorbed: usize,
    /// Blocks that stay staged, whole or in part.
    left: usize,
}

/// Write the branch from the oldest target up again with the groups in their commits.
fn rewrite(ctx: &RepoCtx, head: &str, groups: &[Group], allow: Allow) -> Result<Rewritten, String> {
    let (branch, now, ch) = staged(ctx)?;
    if now != head {
        return Err(format!("{branch} has moved since the plan was made. Open Absorb again."));
    }
    let mut commits = own_commits(ctx, &branch)?;
    let (reach, _) = reach(ctx, &commits, allow)?;
    commits.truncate(reach);
    // The groups with their commit's number, the oldest commit first.
    let mut into: Vec<(usize, &Group)> = Vec::new();
    for g in groups.iter().filter(|g| !g.units.is_empty()) {
        let at = commits
            .iter()
            .position(|c| c.about.hash == g.commit && !c.about.merge)
            .ok_or_else(|| format!("{} cannot take changes.", git::short_sha(&g.commit)))?;
        if into.iter().any(|(k, _)| *k == at) {
            return Err(format!("{} is there twice.", git::short_sha(&g.commit)));
        }
        into.push((at, g));
    }
    into.sort_by_key(|(at, _)| std::cmp::Reverse(*at));
    let Some(&(oldest, _)) = into.first() else {
        return Err("Put some changes into a commit first.".into());
    };
    let planned: Vec<PlannedCommit> = into
        .iter()
        .map(|(_, g)| PlannedCommit { message: "absorb".into(), units: g.units.clone(), ..Default::default() })
        .collect();
    let (drafts, left) = execute::drafts_of(ctx, head, &ch, &planned)?;
    commits.truncate(oldest + 1);
    let mut tip: Option<String> = None;
    let mut taken = 0;
    let stopped = |c: &Commit, files| StepConflict { hash: c.about.hash.clone(), subject: c.about.subject.clone(), files };
    let mut conflict = None;
    for (k, c) in commits.iter().enumerate().rev() {
        let mut new = match &tip {
            None => c.about.hash.clone(),
            Some(onto) => match replay(ctx, &c.about.hash, onto, Dates::Copied)? {
                Ok(new) => new,
                Err(files) => {
                    conflict = Some(stopped(c, files));
                    break;
                }
            },
        };
        if into.get(taken).is_some_and(|(at, _)| *at == k) {
            let before = if taken == 0 { head } else { &drafts[taken - 1] };
            match merge_trees(ctx, &new, &drafts[taken], Some(before))? {
                Ok(tree) => new = amend(ctx, &new, &tree, Dates::Copied)?,
                Err(files) => {
                    conflict = Some(stopped(c, files));
                    break;
                }
            }
            taken += 1;
        }
        tip = Some(new);
    }
    let tip = match (conflict, tip) {
        (None, Some(tip)) => {
            let tree = |rev: &str| ctx.rev(&format!("{rev}^{{tree}}"));
            let on_top = drafts.last().and_then(|d| tree(d));
            if on_top.is_none() || tree(&tip) != on_top {
                return Err("The files would not be the same afterwards, so nothing was changed.".into());
            }
            Ok(tip)
        }
        (Some(c), _) => Err(c),
        (None, None) => return Err("There is nothing to rewrite.".into()),
    };
    commits.reverse();
    let taking = into.iter().flat_map(|(_, g)| &g.units).collect::<HashSet<_>>().len();
    Ok(Rewritten { branch, head: now, old: commits, tip, into: into.len(), absorbed: taking, left })
}

/// What absorbing these groups would do. Writes objects, moves nothing.
pub fn check(ctx: &RepoCtx, head: &str, groups: &[Group], allow: Allow) -> Result<Check, String> {
    let r = rewrite(ctx, head, groups, allow)?;
    let commits = r.old.iter().map(|c| (c.about.hash.clone(), c.parents.clone(), c.about.subject.clone())).collect();
    Ok(Check { receipt: receipt::rewriting(ctx, &r.branch, commits)?, conflict: r.tip.err() })
}

/// Put the groups into their commits, as one undoable step. The index and the files stay as they
/// are.
pub fn apply(ctx: &RepoCtx, head: &str, groups: &[Group], allow: Allow) -> Result<String, String> {
    let _lane = ctx.write_lane();
    let r = rewrite(ctx, head, groups, allow)?;
    let tip = r.tip.map_err(|c| format!("\"{}\" conflicts in {}. Nothing was changed.", c.subject, c.files.join(", ")))?;
    let changes = if r.absorbed == 1 { "change" } else { "changes" };
    let commits = if r.into == 1 { "commit" } else { "commits" };
    let what = format!("{} {changes} into {} {commits}", r.absorbed, r.into);
    let onto = r.old.first().and_then(|c| c.parents.first()).cloned();
    land(
        ctx,
        Landing {
            label: &format!("Absorb {what}"),
            refs: vec![RefChange::branch(&r.branch, Some(r.head.clone()), Some(tip.clone()))],
            here: Some(&r.branch),
            back: TakeBack::Branch,
            // Without a commit below them there is nothing to compare from.
            rewrite: onto.map(|onto| Rewrite {
                onto,
                old: r.head,
                new: vec![NewTip { branch: r.branch.clone(), tip: tip.clone() }],
            }),
            parents: Vec::new(),
        },
        || ctx.run(&["reset", "--soft", "-q", &tip]).map(|_| ()),
    )?;
    let left = match r.left {
        0 => String::new(),
        1 => " 1 change is still staged.".into(),
        n => format!(" {n} changes are still staged."),
    };
    Ok(format!("Absorbed {what}.{left}"))
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::services::changes::Hunk;

    /// A commit that replaced `old` (start, count) by `new` in a file.
    fn commit(hunks: &[(u32, u32, u32, u32)]) -> FileChange {
        let hunk = |&(old_start, old_count, new_start, new_count): &(u32, u32, u32, u32)| Hunk {
            id: String::new(),
            header: String::new(),
            old_start,
            old_count,
            new_start,
            new_count,
            lines: Vec::new(),
        };
        FileChange {
            path: "a.ts".into(),
            old_path: None,
            status: Status::Modified,
            whole: false,
            hunks: hunks.iter().map(hunk).collect(),
            old_text: String::new(),
            new_text: String::new(),
        }
    }

    #[test]
    fn a_change_moves_past_lines_it_does_not_touch() {
        // Two lines added after line 2 (now 3 and 4), and line 10 (now 12) removed.
        let f = commit(&[(2, 0, 3, 2), (10, 1, 11, 0)]);
        let one = |place: Stretch| {
            let mut places = [place];
            (past(&f, &mut places), places[0])
        };
        assert_eq!(one((2, 3)).0, Some(Meets::Lines), "line 3");
        assert_eq!(one((3, 3)).0, Some(Meets::Lines), "between lines 3 and 4");
        assert_eq!(one((1, 2)).0, Some(Meets::Next), "line 2");
        assert_eq!(one((4, 4)).0, Some(Meets::Next), "after line 4");
        assert_eq!(one((11, 12)).0, Some(Meets::Next), "after the removed line");
        assert_eq!(one((0, 1)), (None, (0, 1)));
        assert_eq!(one((6, 7)), (None, (4, 5)), "line 7 was line 5");
        assert_eq!(one((19, 20)), (None, (18, 19)), "line 20 was line 19");
    }
}
