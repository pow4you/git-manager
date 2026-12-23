//! Following rewrites: which new commit is which old one, worked out from the refs that moved.
//! The timeline calls [`follow`] for every move it sees, by the app or by anything else, so no
//! operation has to report what it rewrote. One that knows something git cannot tell says so
//! before the refs move ([`copying`], [`replaced`]).
//!
//! Old commits are those a ref had and has no more, new ones those it has now and nothing had
//! before. They are paired by what a rewrite leaves alone, the surest first:
//! 1. author, author date and subject, then author and date alone (a reworded commit);
//! 2. the same patch (new dates, `--reset-author`);
//! 3. an old one whose files are those of several new ones in a row together: a split;
//! 4. `git range-diff`, for the few left;
//! 5. an old one whose lines are in the new version of another one: a squash.
//!
//! What is left was dropped, or is new.

use std::collections::{BTreeSet, HashMap, HashSet};
use std::hash::{DefaultHasher, Hash, Hasher};

use super::table::{Did, Link};
use super::{Known, table};
use crate::core::git;
use crate::core::lanes::git_dirs;
use crate::core::repo_ctx::RepoCtx;
use crate::core::repo_state::now;
use crate::services::rewrite::patches;
use crate::services::undo::RefChange;

/// At most this many commits are looked at on either side.
const MOST: &str = "--max-count=5000";
/// The patches are read of at most this many commits.
const MOST_PATCHES: usize = 400;
/// `git range-diff` compares at most this many pairs.
const MOST_COMPARED: usize = 20;
/// At most this many steps of a branch are followed one by one.
const MOST_STEPS: usize = 50;
/// What the reflog says of a step that only added commits.
const ONLY_ADDS: [&str; 5] = ["commit: ", "commit (initial)", "commit (merge)", "merge ", "pull: Fast-forward"];

/// The commits `sources` are about to be copied; with `keep` a copy is the same change, else one of
/// its own that is linked to it.
pub fn copying(ctx: &RepoCtx, sources: Vec<String>, keep: bool) {
    let known = ctx.shared::<Known>();
    known.told().copies.insert(super::key(ctx), (sources, keep));
}

/// The commit `new` is about to replace `old`.
pub fn replaced(ctx: &RepoCtx, old: &str, new: &str) {
    let known = ctx.shared::<Known>();
    known.told().pairs.insert(new.to_string(), old.to_string());
}

/// Refs moved, by the operation `how`: the commits they have now are versions of the ones they
/// had. The caller has the write lane.
pub fn follow(ctx: &RepoCtx, moved: &[RefChange], how: &str) -> Result<(), String> {
    // A tag never holds the only copy of a branch's work.
    let moved: Vec<&RefChange> = moved.iter().filter(|c| !c.name.starts_with("refs/tags/")).collect();
    for c in moved.iter().filter(|c| !c.name.starts_with("refs/remotes/")) {
        let steps = steps(ctx, c);
        if steps.len() > 1 {
            for s in steps.iter().filter(|s| !ONLY_ADDS.iter().any(|a| s.how.starts_with(a))) {
                let step = RefChange { name: c.name.clone(), before: Some(s.old.clone()), after: Some(s.new.clone()) };
                follow_together(ctx, &[&step], &s.how)?;
            }
        }
    }
    follow_together(ctx, &moved, how)
}

/// One line of a ref's reflog.
struct Step {
    old: String,
    new: String,
    how: String,
}

/// The steps a ref took from where it was to where it is, from its reflog file; none when that
/// does not say.
fn steps(ctx: &RepoCtx, c: &RefChange) -> Vec<Step> {
    let (Some(before), Some(after), Some((own, shared))) = (&c.before, &c.after, git_dirs(ctx.path())) else {
        return Vec::new();
    };
    let dir = if c.name == "HEAD" { own } else { shared };
    let text = std::fs::read(dir.join("logs").join(&c.name)).unwrap_or_default();
    let text = String::from_utf8_lossy(&text);
    let mut steps = Vec::new();
    let mut at = after.clone();
    for line in text.lines().rev().take(MOST_STEPS) {
        let (who, how) = line.split_once('\t').unwrap_or((line, ""));
        let mut f = who.splitn(3, ' ');
        let (Some(old), Some(new)) = (f.next(), f.next()) else { break };
        if new != at {
            break;
        }
        at = old.to_string();
        steps.push(Step { old: old.to_string(), new: new.to_string(), how: how.to_string() });
        if old == before {
            steps.reverse();
            return steps;
        }
    }
    Vec::new()
}

/// A commit, with what a rewrite leaves alone.
#[derive(Clone, Debug)]
struct Commit {
    hash: String,
    /// Its parent when it has one, not for a merge.
    parent: Option<String>,
    /// Author email and author date.
    author: String,
    subject: String,
}

/// What a commit changes.
#[derive(Default, Clone, Debug)]
pub struct Patch {
    /// The same for the same changes, wherever they are made (`git patch-id`).
    pub id: String,
    files: BTreeSet<String>,
    /// The added lines, hashed, and the removed ones.
    added: HashSet<u64>,
    removed: HashSet<u64>,
}

impl Patch {
    /// Whether most of the lines this changes are changed in `after` and were not in `before`, which
    /// `after` was rewritten from.
    fn went_into(&self, before: &Patch, after: &Patch) -> bool {
        if before.id == after.id || !self.files.is_subset(&after.files) {
            return false;
        }
        let added = self.added.iter().filter(|l| !before.added.contains(l)).map(|l| after.added.contains(l));
        // A line that `before` added is just not there any more.
        let removed = self.removed.iter().map(|l| match before.added.contains(l) {
            true => !after.added.contains(l),
            false => after.removed.contains(l),
        });
        let found: Vec<bool> = added.chain(removed).collect();
        match found.is_empty() {
            true => !self.files.is_subset(&before.files),
            false => found.iter().filter(|f| **f).count() * 2 > found.len(),
        }
    }
}

/// These refs as one move: a commit that went from one branch to another left the one and is new
/// on the other.
fn follow_together(ctx: &RepoCtx, moved: &[&RefChange], how: &str) -> Result<(), String> {
    let mut old: Vec<String> = Vec::new();
    let mut seen = HashSet::new();
    // Each local branch on its own: what it lost counts, also when another one still has it.
    let (remote, local): (Vec<&RefChange>, Vec<&RefChange>) =
        moved.iter().partition(|c| c.name.starts_with("refs/remotes/"));
    let mut lost = |changes: &[&RefChange]| -> Result<(), String> {
        let before: Vec<&str> = changes.iter().filter_map(|c| c.before.as_deref()).collect();
        let after: Vec<&str> = changes.iter().filter_map(|c| c.after.as_deref()).collect();
        if !before.is_empty() {
            let gone = list(ctx, &before, &after, &[])?;
            old.extend(gone.into_iter().filter(|h| seen.insert(h.clone())));
        }
        Ok(())
    };
    // A branch that is gone takes nothing with it that another one has.
    let (deleted, others): (Vec<&RefChange>, Vec<&RefChange>) = local.into_iter().partition(|c| c.after.is_none());
    for c in others.iter().filter(|c| c.before.is_some()) {
        lost(&[c])?;
    }
    if others.iter().any(|c| c.before.is_none()) {
        lost(&deleted)?;
    }
    // A remote branch that was deleted was merged, most likely.
    let forced: Vec<&RefChange> = remote.into_iter().filter(|c| c.before.is_some() && c.after.is_some()).collect();
    lost(&forced)?;
    let told = ctx.shared::<Known>().told().copies.get(&super::key(ctx)).cloned();
    if old.is_empty() && told.is_none() {
        return Ok(());
    }

    let after: Vec<&str> = moved.iter().filter_map(|c| c.after.as_deref()).collect();
    if after.is_empty() {
        return Ok(());
    }
    let before: Vec<&str> = moved.iter().filter_map(|c| c.before.as_deref()).collect();
    let mut new = list(ctx, &after, &before, moved)?;
    let table = super::table(ctx);
    let known = table.known(&new)?;
    let back: HashSet<&str> = known.iter().map(|(_, change)| change.as_str()).collect();
    new.retain(|h| !known.iter().any(|(k, _)| k == h));
    if new.is_empty() {
        return Ok(());
    }
    // A change that has one of its versions back (Undo) needs no new one.
    let changes: HashMap<String, String> = table.known(&old)?.into_iter().collect();
    old.retain(|h| !back.contains(changes.get(h).cloned().unwrap_or_else(|| table::first_id(h)).as_str()));

    let mut pool = Pool { old: read(ctx, &old)?, new: read(ctx, &new)?, ..Pool::default() };
    {
        let shared = ctx.shared::<Known>();
        let pairs = &mut shared.told().pairs;
        for n in &pool.new {
            if let Some(o) = pairs.remove(&n.hash) {
                pool.pairs.push((o, n.hash.clone()));
            }
        }
    }
    let mut did = Did::default();
    if let Some((sources, keep)) = told {
        pool.copied(ctx, &sources, keep, &mut did)?;
    }
    pool.pair(ctx, &mut did)?;
    did.versions.extend(pool.pairs);
    if did == Did::default() {
        return Ok(());
    }
    table.write(how, now(), &did)
}

/// The commits of `of` that `without` does not have, nor any branch that is not among `moved` when
/// that has some; oldest first.
fn list(ctx: &RepoCtx, of: &[&str], without: &[&str], moved: &[&RefChange]) -> Result<Vec<String>, String> {
    let mut input: String = of.iter().map(|h| format!("{h}\n")).collect();
    input.extend(without.iter().map(|h| format!("^{h}\n")));
    let mut args: Vec<String> = ["rev-list", "--topo-order", "--reverse", MOST, "--stdin"].map(String::from).to_vec();
    if !moved.is_empty() {
        args.push("--not".into());
        for (kind, flag) in [("refs/heads/", "--branches"), ("refs/remotes/", "--remotes")] {
            let names = moved.iter().filter_map(|c| c.name.strip_prefix(kind));
            args.extend(names.map(|n| format!("--exclude={n}")));
            args.push(flag.into());
        }
        // What `--not` turned round is over before the hashes on stdin.
        args.push("--not".into());
    }
    let args: Vec<&str> = args.iter().map(String::as_str).collect();
    Ok(ctx.run_with_input(&args, input.as_bytes())?.lines().map(str::to_string).collect())
}

/// Reads `hashes`, in their order.
fn read(ctx: &RepoCtx, hashes: &[String]) -> Result<Vec<Commit>, String> {
    if hashes.is_empty() {
        return Ok(Vec::new());
    }
    let args = ["log", "--no-walk=unsorted", "--stdin", "--format=%H%x1f%P%x1f%ae %at%x1f%s%x1e"];
    let out = ctx.run_with_input(&args, (hashes.join("\n") + "\n").as_bytes())?;
    Ok(git::records(&out, '\x1e')
        .filter_map(|r| {
            let mut f = r.trim_start().splitn(4, '\x1f');
            let (hash, parents) = (f.next()?.to_string(), f.next()?);
            let parent = (!parents.is_empty() && !parents.contains(' ')).then(|| parents.to_string());
            Some(Commit { hash, parent, author: f.next()?.to_string(), subject: f.next()?.to_string() })
        })
        .collect())
}

/// What a patch is read with: the same whatever the user's config says.
const PLAIN: [&str; 6] = ["-p", "--no-color", "--no-ext-diff", "--no-textconv", "--no-renames", "--full-index"];

/// The patches of `hashes`, those that have one. None at all when git cannot say, as in a partial
/// clone without the files' contents.
pub fn patches_of(ctx: &RepoCtx, hashes: &[&str]) -> HashMap<String, Patch> {
    if hashes.is_empty() || hashes.len() > MOST_PATCHES {
        return HashMap::new();
    }
    let mut args = vec!["-c", "core.quotepath=off", "log", "--no-walk=unsorted", "--stdin", "--format=commit %H"];
    args.extend(PLAIN);
    let Ok(text) = ctx.run_with_input(&args, (hashes.join("\n") + "\n").as_bytes()) else {
        return HashMap::new();
    };
    let ids: HashMap<String, String> = ctx
        .run_with_input(&["patch-id", "--stable"], text.as_bytes())
        .unwrap_or_default()
        .lines()
        .filter_map(|l| l.split_once(' '))
        .map(|(id, hash)| (hash.to_string(), id.to_string()))
        .collect();
    let mut out: HashMap<String, Patch> = HashMap::new();
    let mut at = String::new();
    for line in text.lines() {
        if let Some(hash) = line.strip_prefix("commit ") {
            at = hash.to_string();
            if let Some(id) = ids.get(hash) {
                out.insert(at.clone(), Patch { id: id.clone(), ..Patch::default() });
            }
        } else if let Some(p) = out.get_mut(&at) {
            if line.starts_with("diff --git ") {
                p.files.insert(line.to_string());
            } else if line.starts_with(['+', '-']) && line[1..].trim().len() > 2 && !line.starts_with("+++ ") && !line.starts_with("--- ") {
                let mut h = DefaultHasher::new();
                line[1..].hash(&mut h);
                let side = if line.starts_with('+') { &mut p.added } else { &mut p.removed };
                side.insert(h.finish());
            }
        }
    }
    out
}

/// The old and new commits of one move, and which belong together so far.
#[derive(Default)]
struct Pool {
    old: Vec<Commit>,
    new: Vec<Commit>,
    pairs: Vec<(String, String)>,
    /// The commits settled some other way: parts, copies, squashed ones.
    settled: HashSet<String>,
    patches: HashMap<String, Patch>,
}

impl Pool {
    fn is_free(&self, hash: &str) -> bool {
        !self.settled.contains(hash) && !self.pairs.iter().any(|(o, n)| o == hash || n == hash)
    }

    fn free<'a>(&self, of: &'a [Commit]) -> Vec<&'a Commit> {
        let taken: HashSet<&String> =
            self.settled.iter().chain(self.pairs.iter().flat_map(|(o, n)| [o, n])).collect();
        of.iter().filter(|c| !taken.contains(&c.hash)).collect()
    }

    /// Pairs the free commits with the same key: those that are the only ones with it, and with
    /// `in_order` also as many as there are on both sides.
    fn by(&mut self, key: impl Fn(&Commit) -> Option<String>, in_order: bool) {
        let group = |of: Vec<&Commit>| {
            let mut all: HashMap<String, Vec<String>> = HashMap::new();
            for c in of {
                if let Some(k) = key(c) {
                    all.entry(k).or_default().push(c.hash.clone());
                }
            }
            all
        };
        let (old, new) = (group(self.free(&self.old)), group(self.free(&self.new)));
        for (k, olds) in old {
            if let Some(news) = new.get(&k).filter(|n| n.len() == olds.len() && (in_order || olds.len() == 1)) {
                self.pairs.extend(olds.into_iter().zip(news.iter().cloned()));
            }
        }
    }

    /// The copies the app was asked for, when they are among the new ones: they have the author,
    /// date and subject of their sources.
    fn copied(&mut self, ctx: &RepoCtx, sources: &[String], keep: bool, did: &mut Did) -> Result<(), String> {
        for from in read(ctx, sources)? {
            // One that also left a branch was moved, not copied.
            if self.old.iter().any(|c| c.hash == from.hash) {
                continue;
            }
            let copy = self
                .free(&self.new)
                .into_iter()
                .find(|n| n.hash != from.hash && n.author == from.author && n.subject == from.subject);
            let Some(copy) = copy.map(|c| c.hash.clone()) else { continue };
            ctx.shared::<Known>().told().copies.remove(&super::key(ctx));
            if keep {
                did.versions.push((from.hash, copy.clone()));
            } else {
                did.links.push((from.hash, copy.clone(), Link::Copied));
            }
            self.settled.insert(copy);
        }
        Ok(())
    }

    fn pair(&mut self, ctx: &RepoCtx, did: &mut Did) -> Result<(), String> {
        self.by(|c| Some(format!("{}\n{}", c.author, c.subject)), false);
        self.by(|c| Some(c.author.clone()), false);
        // With nothing left on the old side, a new one may still be a part of what was paired.
        let nothing_left = self.old.is_empty() || (self.free(&self.old).is_empty() && self.free(&self.new).is_empty());
        if nothing_left || self.old.len() + self.new.len() > MOST_PATCHES {
            return Ok(());
        }
        let all: Vec<&str> = self.old.iter().chain(&self.new).map(|c| c.hash.as_str()).collect();
        self.patches = patches_of(ctx, &all);
        let ids: HashMap<String, String> = self.patches.iter().map(|(h, p)| (h.clone(), p.id.clone())).collect();
        self.by(|c| ids.get(&c.hash).cloned(), true);
        self.by(|c| Some(format!("{}\n{}", c.author, c.subject)), true);
        self.split(ctx, did);
        self.alike(ctx);
        self.squashed(did);
        Ok(())
    }

    /// Old commits whose changes are in several new ones in a row.
    fn split(&mut self, ctx: &RepoCtx, did: &mut Did) {
        if self.free(&self.new).is_empty() {
            return;
        }
        for old in self.old.clone() {
            let Some(whole) = self.patches.get(&old.hash).cloned() else { continue };
            // A part may have been taken for the whole, when it kept the date.
            let taken = self.pairs.iter().position(|(o, _)| *o == old.hash);
            if self.settled.contains(&old.hash)
                || taken.is_some_and(|i| self.patches.get(&self.pairs[i].1).is_none_or(|p| p.id == whole.id))
            {
                continue;
            }
            let part = taken.map(|i| self.pairs[i].1.clone());
            let Some(run) = self.run(&whole, part.as_deref()) else { continue };
            if part.is_some() && !self.together(ctx, &run, &whole) {
                continue;
            }
            if let Some(i) = taken {
                self.pairs.remove(i);
            }
            self.settled.insert(old.hash.clone());
            for part in run {
                self.settled.insert(part.clone());
                did.links.push((old.hash.clone(), part, Link::Split));
            }
        }
    }

    /// Free new commits on top of each other (and `with`) that change only files `whole` changes,
    /// and all of those together.
    fn run(&self, whole: &Patch, with: Option<&str>) -> Option<Vec<String>> {
        let fits = |c: &Commit| {
            (with == Some(c.hash.as_str()) || self.is_free(&c.hash))
                && self.patches.get(&c.hash).is_some_and(|p| p.files.is_subset(&whole.files))
        };
        let mut run: Vec<&Commit> = Vec::new();
        let done = |run: &[&Commit]| {
            let files: BTreeSet<&String> = run.iter().flat_map(|c| &self.patches[&c.hash].files).collect();
            run.len() > 1 && files.len() == whole.files.len() && with.is_none_or(|w| run.iter().any(|c| c.hash == w))
        };
        for c in &self.new {
            let follows = run.last().is_some_and(|l| c.parent.as_ref() == Some(&l.hash));
            if !follows {
                if done(&run) {
                    break;
                }
                run.clear();
            }
            if fits(c) {
                run.push(c);
            }
        }
        done(&run).then(|| run.iter().map(|c| c.hash.clone()).collect())
    }

    /// Whether these commits in a row change exactly what `whole` does.
    fn together(&self, ctx: &RepoCtx, run: &[String], whole: &Patch) -> bool {
        let (Some(first), Some(last)) = (run.first(), run.last()) else { return false };
        let range = format!("{first}^");
        let mut args = vec!["diff"];
        args.extend(PLAIN);
        args.extend([range.as_str(), last.as_str(), "--"]);
        let id = ctx
            .run(&args)
            .and_then(|text| ctx.run_with_input(&["patch-id", "--stable"], text.as_bytes()))
            .unwrap_or_default();
        id.split(' ').next() == Some(whole.id.as_str())
    }

    /// Pairs what `git range-diff` finds alike, or what has the same subject and a file in common.
    fn alike(&mut self, ctx: &RepoCtx) {
        let mut left = MOST_COMPARED;
        for old in self.free(&self.old).into_iter().cloned().collect::<Vec<_>>() {
            let Some(was) = self.patches.get(&old.hash) else { continue };
            let mut near: Vec<Commit> = self
                .free(&self.new)
                .into_iter()
                .filter(|n| self.patches.get(&n.hash).is_some_and(|p| !p.files.is_disjoint(&was.files)))
                .cloned()
                .collect();
            near.sort_by_key(|n| n.subject != old.subject);
            let found = near.into_iter().find(|n| {
                if n.subject == old.subject {
                    return true;
                }
                if left == 0 || n.parent.is_none() || old.parent.is_none() {
                    return false;
                }
                left -= 1;
                patches::are_alike(ctx, &old.hash, &n.hash)
            });
            if let Some(n) = found {
                self.pairs.push((old.hash, n.hash));
            }
        }
    }

    /// Old commits that went into the new version of another one: most of their lines are in it,
    /// and were not in what it was before.
    fn squashed(&mut self, did: &mut Did) {
        for old in self.free(&self.old).into_iter().cloned().collect::<Vec<_>>() {
            let Some(was) = self.patches.get(&old.hash) else { continue };
            let into = self.pairs.iter().find(|(o, n)| {
                let (Some(before), Some(after)) = (self.patches.get(o), self.patches.get(n)) else { return false };
                was.went_into(before, after)
            });
            if let Some((_, n)) = into {
                did.links.push((old.hash.clone(), n.clone(), Link::Squashed));
                self.settled.insert(old.hash);
            }
        }
    }
}
