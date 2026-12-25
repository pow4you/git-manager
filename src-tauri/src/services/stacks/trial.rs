//! The trial rebase (M51): would each stack still apply on the branch it starts from? Asked after
//! every fetch, so it has to be cheap. It works on trees and writes no commits: one
//! `git merge-tree --stdin` replays the next commit of every branch at the same time, so it takes
//! as many git calls as the longest stack has commits, however many branches there are. An answer is
//! remembered until a branch of the stack or its base moves.

use std::collections::{BTreeSet, HashMap, HashSet};
use std::sync::{Mutex, MutexGuard};

use serde::Serialize;

use super::{Member, Stack};
use crate::core::repo_ctx::RepoCtx;
use crate::services::changes::engine::id_of;

/// At most this many branches are tried, the ones with the newest commits.
pub(super) const MOST_BRANCHES: usize = 300;
/// A branch with more commits of its own than this is not tried.
const MOST_COMMITS: usize = 60;
/// How many of the base's newest commits are compared with the changes of conflicting branches.
const MOST_LOOKED_AT: usize = 1000;
/// How often a stack is tried again without the commits that are there already.
const TRIES: usize = 3;

/// How a branch would come out of a rebase.
#[derive(Serialize, Debug, Clone, PartialEq, Default)]
#[serde(rename_all = "camelCase")]
pub struct Fit {
    /// The branch.
    pub branch: String,
    /// The branch its stack goes on, as shown: `main`.
    pub base: String,
    /// `current` (nothing to do), `clean`, `landed` (the base has all of its changes),
    /// `conflicts`, `waits` (a branch below it conflicts) or `untried` (too many commits).
    pub state: &'static str,
    /// For `conflicts`: the commit that would not apply.
    pub subject: String,
    /// For `conflicts`: the files.
    pub files: Vec<String>,
    /// For `waits`: the branch below that conflicts.
    pub below: Option<String>,
}

/// What earlier trials found, by stack. The lock is held while one runs, so two never do the same.
#[derive(Default)]
struct Tried(Mutex<HashMap<String, Vec<Fit>>>);

/// Names a stack by everything the answer depends on.
fn key(stack: &Stack) -> String {
    let mut parts = vec![stack.base.branch.as_str(), &stack.base.tip];
    for m in &stack.members {
        parts.extend([m.name.as_str(), &m.tip, m.parent.as_deref().unwrap_or_default()]);
    }
    id_of(&parts)
}

/// Whether a branch is on its new base already: its commits follow from the tip of what is below.
pub(super) fn stands(m: &Member, below: &str) -> bool {
    let mut at = below;
    m.own.iter().all(|c| {
        let follows = c.parents.len() == 1 && c.parents[0] == at;
        at = &c.hash;
        follows
    }) && m.tip == at
}

/// Where the replay of one branch is.
struct Replay<'a> {
    member: &'a Member,
    /// The tree after the commits so far; None until the branch below is done.
    tree: Option<String>,
    /// The tree it started from.
    start: String,
    /// The commits still to replay, oldest first.
    left: std::vec::IntoIter<&'a super::Commit>,
    fit: Option<Fit>,
}

/// Replay every branch of these stacks in memory; `skip` holds commits whose change is there already.
fn replay(ctx: &RepoCtx, stacks: &[&Stack], skip: &HashSet<String>) -> Result<Vec<Vec<Fit>>, String> {
    // The trees the bases and the branches that stay are at.
    let mut wanted: Vec<&str> = stacks.iter().map(|s| s.base.tip.as_str()).collect();
    wanted.extend(stacks.iter().flat_map(|s| s.members.iter().map(|m| m.tip.as_str())));
    let input: String = wanted.iter().map(|t| format!("{t}^{{tree}}\n")).collect();
    let trees = ctx.run_with_input(&["cat-file", "--batch-check=%(objectname)"], input.as_bytes())?;
    let tree_of: HashMap<&str, &str> = wanted.iter().copied().zip(trees.lines()).collect();

    let mut all: Vec<Vec<Replay>> = stacks
        .iter()
        .map(|s| {
            s.members
                .iter()
                .map(|m| Replay {
                    member: m,
                    tree: None,
                    start: String::new(),
                    left: m
                        .own
                        .iter()
                        .filter(|c| c.parents.len() == 1 && !skip.contains(&c.hash))
                        .collect::<Vec<_>>()
                        .into_iter(),
                    fit: None,
                })
                .collect()
        })
        .collect();
    loop {
        // The next commit of every branch that can go on.
        let mut asked: Vec<(usize, usize, &super::Commit)> = Vec::new();
        let mut input = String::new();
        for (s, stack) in stacks.iter().enumerate() {
            for i in 0..stack.members.len() {
                settle(stack, &mut all[s], i, &tree_of);
                let r = &mut all[s][i];
                if r.fit.is_some() {
                    continue;
                }
                // None before the branch below is done.
                let Some(tree) = &r.tree else { continue };
                if let Some(c) = r.left.next() {
                    input.push_str(&format!("{} -- {tree} {}\n", c.parents[0], c.hash));
                    asked.push((s, i, c));
                }
            }
        }
        if asked.is_empty() {
            break;
        }
        let out = ctx.run_with_input(
            &["merge-tree", "--write-tree", "--stdin", "--name-only", "--no-messages"],
            input.as_bytes(),
        )?;
        let answers = parse(&out);
        if answers.len() != asked.len() {
            return Err("Git answered fewer merges than it was asked.".into());
        }
        for ((s, i, c), (tree, files)) in asked.into_iter().zip(answers) {
            let r = &mut all[s][i];
            if files.is_empty() {
                r.tree = Some(tree);
            } else {
                // The hash for now; the subjects are read together at the end.
                r.fit = Some(Fit { state: "conflicts", subject: c.hash.clone(), files, ..Fit::default() });
            }
        }
    }
    Ok(stacks
        .iter()
        .zip(all)
        .map(|(stack, replays)| {
            let fits = replays.into_iter().map(|r| Fit {
                branch: r.member.name.clone(),
                base: stack.base.branch.clone(),
                ..r.fit.unwrap_or_default()
            });
            fits.collect()
        })
        .collect())
}

/// Start a branch once what is below it is done, and end it once it has no commits left. A stack's
/// branches are in order, so what is below was settled just before.
fn settle(stack: &Stack, all: &mut [Replay], i: usize, tree_of: &HashMap<&str, &str>) {
    if all[i].fit.is_some() {
        return;
    }
    let fit = |state| Some(Fit { state, ..Fit::default() });
    if all[i].tree.is_none() {
        let member = all[i].member;
        let below = member.parent.as_ref().and_then(|p| all.iter().position(|r| r.member.name == *p));
        let (tree, moved, tip) = match below {
            None => (tree_of[stack.base.tip.as_str()].to_string(), false, stack.base.tip.as_str()),
            Some(b) => match &all[b].fit {
                None => return,
                Some(f) if f.state == "untried" => {
                    all[i].fit = fit("untried");
                    return;
                }
                Some(f) if matches!(f.state, "conflicts" | "waits") => {
                    let name = f.below.clone().unwrap_or_else(|| all[b].member.name.clone());
                    all[i].fit = Some(Fit { state: "waits", below: Some(name), ..Fit::default() });
                    return;
                }
                Some(f) => {
                    let tree = all[b].tree.clone().unwrap_or_default();
                    (tree, f.state != "current", all[b].member.tip.as_str())
                }
            },
        };
        let r = &mut all[i];
        if member.own.len() > MOST_COMMITS {
            r.fit = fit("untried");
        } else if !moved && stands(member, tip) {
            r.tree = Some(tree_of[member.tip.as_str()].to_string());
            r.fit = fit("current");
            return;
        }
        r.tree = Some(tree.clone());
        r.start = tree;
    }
    let r = &mut all[i];
    if r.fit.is_none() && r.left.as_slice().is_empty() {
        r.fit = fit(if r.tree.as_ref() == Some(&r.start) { "landed" } else { "clean" });
    }
}

/// The answers of `merge-tree --stdin`: the tree, and the files that conflict.
fn parse(out: &str) -> Vec<(String, Vec<String>)> {
    let mut fields = out.split('\0');
    let mut answers = Vec::new();
    // "<clean>\0<tree>\0<file>\0...\0": an empty name ends an answer.
    while let (Some(clean), Some(tree)) = (fields.next(), fields.next()) {
        let mut files: Vec<String> = Vec::new();
        for f in fields.by_ref().take_while(|f| !f.is_empty()) {
            if !files.iter().any(|x| x == f) {
                files.push(f.to_string());
            }
        }
        answers.push((tree.to_string(), if clean == "1" { Vec::new() } else { files }));
    }
    answers
}

/// The ways a change is recognised in another commit: its patch, or its author, date and subject
/// when it was amended.
#[derive(Default)]
struct Known(HashSet<String>);

/// Options that make every patch come out alike, whatever the user's settings.
const PLAIN: [&str; 9] = [
    "-p", "-U3", "--no-color", "--no-ext-diff", "--no-textconv", "--no-renames", "--no-relative",
    "--diff-algorithm=myers", "--full-index",
];

/// The patch ids of the patches in `diff`, by the commit or tree named above each.
fn patch_ids(ctx: &RepoCtx, diff: &[u8]) -> Result<HashMap<String, String>, String> {
    let out = ctx.run_with_input(&["patch-id", "--stable"], diff)?;
    Ok(out.lines().filter_map(|l| l.split_once(' ')).map(|(id, of)| (of.to_string(), id.to_string())).collect())
}

/// The commits of the stacks with a conflict whose change the base or the branch below has
/// already: squash merges, cherry-picks, and commits that were amended there. The same question as
/// `same_changes` in `history/marks.rs`, asked for all branches together: a handful of git calls,
/// where that takes several per branch. It reads patches as text, so it does not tell two changes
/// of a binary file apart; a sync asks `same_changes`.
fn there_already(ctx: &RepoCtx, stacks: &[&Stack], fits: &[Vec<Fit>]) -> Result<HashSet<String>, String> {
    // Every commit of these stacks: its patch and who made it.
    let own: Vec<&str> = stacks
        .iter()
        .flat_map(|s| s.members.iter().flat_map(|m| m.own.iter().filter(|c| c.parents.len() == 1).map(|c| c.hash.as_str())))
        .collect();
    let input: String = own.iter().map(|h| format!("{h}\n")).collect();
    let tree_args = [&["diff-tree", "--stdin", "--root", "-r"], &PLAIN[..]].concat();
    let ids = patch_ids(ctx, &ctx.run_with_input_raw(&tree_args, input.as_bytes())?)?;
    let who = |out: String| -> HashMap<String, String> {
        out.lines().filter_map(|l| l.split_once(' ')).map(|(h, w)| (h.to_string(), w.to_string())).collect()
    };
    const WHO: &str = "--format=%H %ae%x00%at%x00%s";
    let made = who(ctx.run_with_input(&["log", "--no-walk=unsorted", "--stdin", WHO], input.as_bytes())?);
    let has = |known: &Known, hash: &str| {
        [ids.get(hash), made.get(hash)].into_iter().flatten().any(|x| known.0.contains(x))
    };

    // Everything a branch changes as one patch, as a squash merge brings it. The tip is named
    // first, so that each patch has a name of its own; the diff is turned round again.
    let forks: Vec<(&Member, &str)> = stacks
        .iter()
        .flat_map(|s| &s.members)
        .filter_map(|m| Some((m, m.own.first()?.parents.first()?.as_str())))
        .collect();
    let input: String = forks.iter().flat_map(|(m, fork)| [format!("{}^{{tree}}\n", m.tip), format!("{fork}^{{tree}}\n")]).collect();
    let trees = ctx.run_with_input(&["cat-file", "--batch-check=%(objectname)"], input.as_bytes())?;
    let trees: Vec<&str> = trees.lines().collect();
    let (trees, _) = trees.as_chunks::<2>();
    let input: String = trees.iter().map(|[tip, fork]| format!("{tip} {fork}\n")).collect();
    let turned = [&tree_args[..], &["-R", "--src-prefix=b/", "--dst-prefix=a/"]].concat();
    let whole = patch_ids(ctx, &ctx.run_with_input_raw(&turned, input.as_bytes())?)?;
    let whole: HashMap<&str, &String> =
        forks.iter().zip(trees).filter_map(|((m, _), [tip, _])| Some((m.name.as_str(), whole.get(*tip)?))).collect();

    let mut skip = HashSet::new();
    let bases: BTreeSet<&str> = stacks.iter().map(|s| s.base.tip.as_str()).collect();
    for base in bases {
        // A commit with the change that conflicts touches the same file.
        let of_base = || stacks.iter().zip(fits).filter(move |(s, _)| s.base.tip == base);
        let files: BTreeSet<&str> = of_base().flat_map(|(_, f)| f).flat_map(|f| f.files.iter().map(String::as_str)).collect();
        let most = format!("--max-count={MOST_LOOKED_AT}");
        let paths: Vec<String> = files.iter().map(|f| format!(":(top,literal){f}")).collect();
        // Past this many, a command line could get too long.
        let paths: Vec<&str> = if paths.len() > 200 { Vec::new() } else { paths.iter().map(String::as_str).collect() };
        let log = [&["log", "--no-merges", "--full-diff", &most, "--format=commit %H", "--src-prefix=a/", "--dst-prefix=b/"], &PLAIN[..], &[base, "--"], &paths].concat();
        let there = patch_ids(ctx, &ctx.run_raw(&log)?)?;
        let log = [&["log", "--no-merges", &most, WHO, base, "--"][..], &paths].concat();
        let made_there = who(ctx.run(&log)?);
        let known = Known(there.into_values().chain(made_there.into_values()).collect());
        for (stack, _) in of_base() {
            for m in &stack.members {
                let below = m.parent.as_ref().and_then(|p| stack.members.iter().find(|x| x.name == *p));
                let below = Known(
                    below
                        .into_iter()
                        .flat_map(|b| &b.own)
                        .flat_map(|c| [ids.get(&c.hash), made.get(&c.hash)])
                        .flatten()
                        .cloned()
                        .collect(),
                );
                let squashed = whole.get(m.name.as_str()).is_some_and(|id| known.0.contains(*id));
                let gone = m.own.iter().filter(|c| squashed || has(&known, &c.hash) || has(&below, &c.hash));
                skip.extend(gone.map(|c| c.hash.clone()));
            }
        }
    }
    Ok(skip)
}

fn lock<T>(m: &Mutex<T>) -> MutexGuard<'_, T> {
    m.lock().unwrap_or_else(|e| e.into_inner())
}

/// How every branch of these stacks would come out.
fn try_stacks(ctx: &RepoCtx, stacks: &[&Stack]) -> Result<Vec<Vec<Fit>>, String> {
    let mut skip = HashSet::new();
    let mut fits = replay(ctx, stacks, &skip)?;
    for _ in 0..TRIES {
        let stuck: Vec<usize> = (0..stacks.len()).filter(|&i| fits[i].iter().any(|f| f.state == "conflicts")).collect();
        if stuck.is_empty() {
            break;
        }
        let some: Vec<&Stack> = stuck.iter().map(|&i| stacks[i]).collect();
        let theirs: Vec<Vec<Fit>> = stuck.iter().map(|&i| fits[i].clone()).collect();
        let before = skip.len();
        skip.extend(there_already(ctx, &some, &theirs)?);
        if skip.len() == before {
            break;
        }
        for (i, again) in stuck.into_iter().zip(replay(ctx, &some, &skip)?) {
            fits[i] = again;
        }
    }
    let stopped = |f: &&mut Fit| f.state == "conflicts";
    let hashes: Vec<String> = fits.iter_mut().flatten().filter(stopped).map(|f| f.subject.clone()).collect();
    let subjects = super::subjects(ctx, hashes.iter().map(String::as_str))?;
    for f in fits.iter_mut().flatten().filter(stopped) {
        f.subject = subjects.get(&f.subject).cloned().unwrap_or_default();
    }
    Ok(fits)
}

/// How every branch would come out of a rebase onto the branch its stack starts from; `fixed`: see
/// [`super::load`]. Only stacks that changed since the last time are tried again.
pub fn all(ctx: &RepoCtx, fixed: &[String]) -> Result<Vec<Fit>, String> {
    let stacks = super::load(ctx, fixed, None, MOST_BRANCHES)?;
    let tried = ctx.shared::<Tried>();
    let mut tried = lock(&tried.0);
    let keys: Vec<String> = stacks.iter().map(key).collect();
    let new: Vec<usize> = (0..stacks.len()).filter(|&i| !tried.contains_key(&keys[i])).collect();
    if !new.is_empty() {
        // Other repositories' answers go with the old ones; they are quick to find again.
        if tried.len() > 4 * MOST_BRANCHES {
            tried.clear();
        }
        let some: Vec<&Stack> = new.iter().map(|&i| &stacks[i]).collect();
        for (i, fits) in new.into_iter().zip(try_stacks(ctx, &some)?) {
            tried.insert(keys[i].clone(), fits);
        }
    }
    Ok(keys.iter().filter_map(|k| tried.get(k)).flatten().cloned().collect())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn merge_tree_answers_are_read() {
        let out = "1\0aaa\0\x000\0bbb\0a b.txt\0a b.txt\0c.txt\0\x001\0ccc\0\0";
        let answers = parse(out);
        assert_eq!(answers[0], ("aaa".into(), vec![]));
        assert_eq!(answers[1], ("bbb".into(), vec!["a b.txt".to_string(), "c.txt".into()]));
        assert_eq!(answers[2], ("ccc".into(), vec![]));
    }
}
