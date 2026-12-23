//! What changed in the patches (M42): after a rebase, a reshape or a resplit, the old commits next
//! to the new ones, compared by `git range-diff`. Moving a commit changes its hash but not its
//! patch; only a commit whose own change or message is different shows a difference.
//!
//! `range-diff` pairs commits by how alike their patches are, so a small commit that another one
//! was squashed into would look gone. Rewriting keeps a commit's author and author date, so what
//! is not the same is paired by those first, and git's guess only fills in the rest.
//!
//! The undo entry of the operation says what to compare (see [`undo::Rewrite`]), and its backup
//! refs keep the old commits.

use std::collections::{HashMap, HashSet};

use serde::Serialize;

use crate::core::repo_ctx::RepoCtx;
use crate::services::undo;

/// For two commits known to belong together: git pairs them however little they have in common.
const PAIR_ANYWAY: &str = "--creation-factor=999";

/// How an old commit and a new one relate.
#[derive(Serialize, Debug, Clone, Copy, PartialEq)]
#[serde(rename_all = "camelCase")]
pub enum Change {
    /// The same patch and message.
    Same,
    /// The patch or the message is different.
    Changed,
    /// No new commit matches the old one: dropped, squashed, or the other side already had it.
    Gone,
    /// No old commit matches the new one.
    New,
}

/// An old commit and the new one it became.
#[derive(Serialize, Debug, Clone, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct PatchPair {
    /// How they relate.
    pub change: Change,
    /// The old commit's full hash.
    pub old: Option<String>,
    /// The new commit's full hash.
    pub new: Option<String>,
    /// The branch the new commit is on.
    pub branch: Option<String>,
    /// The new commit's subject line, or the old one's when it is gone.
    pub subject: String,
    /// For a changed one, the difference between the two patches: the first character of a line
    /// says whether only the old (`-`) or the new (`+`) patch has it.
    pub diff: String,
}

impl PatchPair {
    /// No commit on either side.
    fn none() -> Self {
        PatchPair { change: Change::New, old: None, new: None, branch: None, subject: String::new(), diff: String::new() }
    }
}

/// The comparison for one operation.
#[derive(Serialize, Debug)]
#[serde(rename_all = "camelCase")]
pub struct PatchChanges {
    /// The operation, as Undo names it.
    pub label: String,
    /// The old commits in their order, each with what it became, then the new ones without an
    /// old one.
    pub pairs: Vec<PatchPair>,
}

/// Reads `git range-diff` output with full hashes: a line per pair
/// (`1:  <hash> ! 2:  <hash> subject`, dashes for a missing side), each changed one followed by
/// its diff, indented by four spaces.
fn parse(out: &str, branch: &str) -> Vec<PatchPair> {
    let mut pairs: Vec<PatchPair> = Vec::new();
    for line in out.lines() {
        if let Some(diff) = line.strip_prefix("    ")
            && let Some(p) = pairs.last_mut().filter(|p| p.change == Change::Changed)
        {
            p.diff.push_str(diff);
            p.diff.push('\n');
            continue;
        }
        let mut rest = line;
        let mut word = || {
            rest = rest.trim_start();
            let (w, after) = rest.split_once(' ').unwrap_or((rest, ""));
            rest = after;
            w
        };
        let (_, old, sign, _, new) = (word(), word(), word(), word(), word());
        let change = match sign {
            "=" => Change::Same,
            "!" => Change::Changed,
            "<" => Change::Gone,
            ">" => Change::New,
            _ => continue,
        };
        let hash = |h: &str| (!h.starts_with('-')).then(|| h.to_string());
        pairs.push(PatchPair {
            change,
            old: hash(old),
            new: hash(new),
            branch: hash(new).map(|_| branch.to_string()),
            subject: rest.to_string(),
            diff: String::new(),
        });
    }
    pairs
}

/// Compares two ranges of commits; `branch` is the one the new ones are on.
fn range_diff(ctx: &RepoCtx, old: &str, new: &str, branch: &str, args: &[&str]) -> Result<Vec<PatchPair>, String> {
    let mut all = vec!["-c", "core.abbrev=40", "range-diff", "--no-color", "--no-notes"];
    all.extend(args);
    all.extend([old, new]);
    Ok(parse(&ctx.run(&all)?, branch))
}

/// The one commit `hash` as a range.
fn alone(hash: &str) -> String {
    format!("{hash}^..{hash}")
}

/// Whether git takes the patches of two commits for versions of each other.
pub(crate) fn are_alike(ctx: &RepoCtx, old: &str, new: &str) -> bool {
    range_diff(ctx, &alone(old), &alone(new), "", &[])
        .is_ok_and(|p| p.iter().any(|p| matches!(p.change, Change::Same | Change::Changed)))
}

/// The difference between the patches and messages of two commits, in the form of
/// [`PatchPair::diff`]; empty when there is none.
pub(crate) fn between(ctx: &RepoCtx, old: &str, new: &str) -> Result<String, String> {
    Ok(range_diff(ctx, &alone(old), &alone(new), "", &[PAIR_ANYWAY])?.pop().map(|p| p.diff).unwrap_or_default())
}

/// The pairs settled so far; each commit is in one at most.
#[derive(Default)]
struct Pairs {
    /// By the old commit.
    of: HashMap<String, PatchPair>,
    /// The new commits that have an old one.
    new: HashSet<String>,
}

impl Pairs {
    /// Settles a pair, unless one of its commits already has another.
    fn take(&mut self, p: PatchPair) {
        let (Some(old), Some(new)) = (p.old.clone(), p.new.clone()) else {
            return;
        };
        if !self.of.contains_key(&old) && self.new.insert(new) {
            self.of.insert(old, p);
        }
    }
}

/// What stays the same when a commit is rewritten.
struct Identity {
    /// Author email and author date.
    author: String,
    /// The subject line, which rewording changes.
    subject: String,
}

/// The identities of `hashes`.
fn identities(ctx: &RepoCtx, hashes: &[&str]) -> Result<HashMap<String, Identity>, String> {
    if hashes.is_empty() {
        return Ok(HashMap::new());
    }
    let out = ctx.run_with_input(
        &["log", "--no-walk", "--stdin", "--format=%H%x1f%ae %at%x1f%s"],
        (hashes.join("\n") + "\n").as_bytes(),
    )?;
    Ok(out
        .lines()
        .filter_map(|l| {
            let mut f = l.splitn(3, '\x1f').map(str::to_string);
            Some((f.next()?, Identity { author: f.next()?, subject: f.next()? }))
        })
        .collect())
}

/// Pairs the commits that are not the same anywhere by who wrote them and when: first those with
/// the same subject too, then those that are the only ones left with that author and date.
fn by_identity(olds: &[&str], news: &[&str], who: &HashMap<String, Identity>) -> Vec<(String, String)> {
    let mut pairs: Vec<(String, String)> = Vec::new();
    let author = |h: &str| who.get(h).map(|i| i.author.as_str());
    let subject = |h: &str| who.get(h).map(|i| i.subject.as_str());
    for with_subject in [true, false] {
        let (mut taken_old, mut taken_new): (HashSet<String>, HashSet<String>) =
            pairs.iter().cloned().unzip();
        for old in olds {
            let free_new: Vec<&&str> = news
                .iter()
                .filter(|n| !taken_new.contains(**n) && author(n).is_some() && author(n) == author(old))
                .collect();
            let alone = free_new.len() == 1
                && olds.iter().filter(|o| !taken_old.contains(**o) && author(o) == author(old)).count() == 1;
            let found = match with_subject {
                true => free_new.iter().find(|n| subject(n) == subject(old)),
                false => free_new.first().filter(|_| alone),
            };
            if let Some(new) = found.filter(|_| !taken_old.contains(*old)) {
                taken_old.insert(old.to_string());
                taken_new.insert(new.to_string());
                pairs.push((old.to_string(), new.to_string()));
            }
        }
    }
    pairs
}

/// Compares the patches before and after the newest operation, if it rewrote commits.
pub fn changes(ctx: &RepoCtx) -> Result<PatchChanges, String> {
    let (label, r) = undo::last_rewrite(ctx).ok_or("The last operation did not rewrite commits.")?;
    let before = format!("{}..{}", r.onto, r.old);
    let old = ctx.run(&["rev-list", "--reverse", "--topo-order", "--no-merges", &before])?;
    let old: Vec<&str> = old.lines().collect();
    let mut found = Vec::new();
    for new in &r.new {
        found.extend(range_diff(ctx, &before, &format!("{}..{}", r.onto, new.tip), &new.branch, &[])?);
    }

    let mut pairs = Pairs::default();
    for p in found.iter().filter(|p| p.change == Change::Same) {
        pairs.take(p.clone());
    }

    let olds: Vec<&str> = old.iter().copied().filter(|h| !pairs.of.contains_key(*h)).collect();
    let news: Vec<&PatchPair> =
        found.iter().filter(|p| p.new.as_ref().is_some_and(|n| !pairs.new.contains(n))).collect();
    let new_hashes: Vec<&str> = news.iter().filter_map(|p| p.new.as_deref()).collect();
    let who = identities(ctx, &[olds.as_slice(), new_hashes.as_slice()].concat())?;
    for (o, n) in by_identity(&olds, &new_hashes, &who) {
        let guessed = news.iter().find(|p| p.new.as_ref() == Some(&n) && p.old.as_ref() == Some(&o));
        let pair = match guessed {
            Some(p) => Some((*p).clone()),
            None => {
                let on = news.iter().find(|p| p.new.as_ref() == Some(&n)).and_then(|p| p.branch.clone());
                range_diff(ctx, &alone(&o), &alone(&n), &on.unwrap_or_default(), &[PAIR_ANYWAY])?.pop()
            }
        };
        if let Some(p) = pair {
            pairs.take(p);
        }
    }
    for p in news.iter().filter(|p| p.change == Change::Changed) {
        pairs.take((*p).clone());
    }

    let subject = |h: &str| who.get(h).map(|i| i.subject.clone()).unwrap_or_default();
    let mut out: Vec<PatchPair> = Vec::new();
    for h in old {
        out.push(match pairs.of.remove(h) {
            // git names a pair by its old commit; the window by what it is called now.
            Some(p) if p.change == Change::Changed => {
                let now = p.new.as_deref().map(subject).filter(|s| !s.is_empty());
                PatchPair { subject: now.unwrap_or_else(|| p.subject.clone()), ..p }
            }
            Some(p) => p,
            None => PatchPair { change: Change::Gone, old: Some(h.to_string()), subject: subject(h), ..PatchPair::none() },
        });
    }
    let mut seen = HashSet::new();
    for p in news {
        let Some(h) = p.new.clone().filter(|h| !pairs.new.contains(h) && seen.insert(h.clone())) else {
            continue;
        };
        let subject = subject(&h);
        out.push(PatchPair { change: Change::New, new: Some(h), branch: p.branch.clone(), subject, ..PatchPair::none() });
    }
    Ok(PatchChanges { label, pairs: out })
}
