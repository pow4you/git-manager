//! `--split-eval`: how well the split of uncommitted changes matches how people really committed
//! (M47).
//!
//! Run as `scripts/split-eval` (its fixed set of repositories) or
//! `git-manager --split-eval [--wrong <rule>] <repo>[@<commit>]...`. In each repository, runs of
//! two to four commits are put back together, split again and compared (see
//! `services/changes/engine/trial.rs`). Only the built-in grammars are read, so the same commits
//! give the same scores on every computer.
//!
//! Every other run is held back: its score is printed apart from the first one, so a rule that
//! only fits the runs it was made on shows.

use std::collections::{BTreeMap, HashMap, HashSet};
use std::path::Path;
use std::sync::Mutex;
use std::sync::atomic::{AtomicUsize, Ordering};
use std::time::Instant;

use crate::core::repo_ctx::RepoCtx;
use crate::services::changes::engine::trial::{self, Rule, Score, Trial};
use crate::services::changes::symbols;

/// Runs taken from one repository, spread over its history.
const RUNS: usize = 60;
/// With this many runs a repository counts fully in the score over all of them.
const FULL: usize = 20;
/// Pairs of merged branches taken from one repository.
const PAIRS: usize = 15;
/// Commits that change more files or lines than this are imports or generated code.
const MAX_FILES: usize = 40;
/// See [`MAX_FILES`].
const MAX_LINES: usize = 1500;
/// Lines of the last table.
const MISSED: usize = 16;
/// Runs worked on at the same time.
const WORKERS: usize = 6;

/// Commits to put back together, and the commit before them.
struct Run {
    /// The parent of the first commit.
    base: String,
    /// The commits, oldest first.
    commits: Vec<String>,
}

/// What one repository gave.
struct Scores {
    /// Its folder name.
    name: String,
    /// Its runs, each with its first commit.
    trials: Vec<(String, Trial)>,
    /// How well merged branches were told apart.
    branches: Vec<Score>,
}

/// Score every repository on the command line and print the tables.
pub fn run(args: &[String]) {
    let mut repos = Vec::new();
    let mut wrong = None;
    let mut args = args.iter().filter(|a| *a != "--split-eval");
    while let Some(a) = args.next() {
        if a == "--wrong" {
            wrong = args.next().cloned();
        } else {
            repos.push(a.clone());
        }
    }
    if repos.is_empty() {
        eprintln!("usage: git-manager --split-eval [--wrong <rule>] <repo>[@<commit>]...");
        return;
    }
    symbols::only_built_in();
    let started = Instant::now();
    let mut all = Vec::new();
    for repo in &repos {
        let (path, at) = repo.rsplit_once('@').unwrap_or((repo, "HEAD"));
        match score(Path::new(path), at) {
            Ok(s) => all.push(s),
            Err(e) => eprintln!("{path}: {e}"),
        }
    }
    report(&all);
    if let Some(rule) = wrong {
        for s in &all {
            for (first, t) in &s.trials {
                for w in t.wrong.iter().filter(|w| rule == "all" || format!("{:?}", w.rule).eq_ignore_ascii_case(&rule)) {
                    println!("{} {first} {}", s.name, w.text);
                }
            }
        }
    }
    println!("\n{:.0} s", started.elapsed().as_secs_f64());
}

/// Runs of commits, each the only parent of the next, spread evenly over the history of `at`.
fn runs(ctx: &RepoCtx, at: &str) -> Result<Vec<Run>, String> {
    let log = ctx.run(&["log", "--no-merges", "--no-renames", "--numstat", "--format=format:%x01%H %P", at])?;
    // Each commit to split, by the commit after it.
    let mut parent: HashMap<String, String> = HashMap::new();
    let mut order: Vec<String> = Vec::new();
    for rec in log.split('\u{1}').skip(1) {
        let mut lines = rec.lines();
        let Some((hash, before)) = lines.next().and_then(|l| l.split_once(' ')) else { continue };
        let (mut files, mut changed) = (0, 0);
        for l in lines.filter(|l| !l.is_empty()) {
            files += 1;
            changed += l.split('\t').take(2).filter_map(|n| n.parse::<usize>().ok()).sum::<usize>();
        }
        if !before.is_empty() && changed > 0 && files <= MAX_FILES && changed <= MAX_LINES {
            parent.insert(hash.to_string(), before.to_string());
            order.push(hash.to_string());
        }
    }
    let mut used: HashSet<String> = HashSet::new();
    let mut out: Vec<Run> = Vec::new();
    for tip in order {
        let want = 2 + out.len() % 3;
        let mut commits = Vec::new();
        let mut at = tip;
        while commits.len() < want
            && !used.contains(&at)
            && let Some(before) = parent.get(&at)
        {
            commits.push(std::mem::replace(&mut at, before.clone()));
        }
        if commits.len() == want {
            used.extend(commits.iter().cloned());
            commits.reverse();
            out.push(Run { base: at, commits });
        }
    }
    Ok(spread(out, RUNS))
}

/// At most `n` of a list, evenly spread.
fn spread<T>(list: Vec<T>, n: usize) -> Vec<T> {
    let len = list.len();
    let mut kept = 0;
    list.into_iter()
        .enumerate()
        .filter(|(i, _)| {
            let take = len <= n || i * n / len >= kept;
            kept += usize::from(take);
            take
        })
        .map(|(_, x)| x)
        .collect()
}

/// The commits of branches that were merged one after the other, in pairs.
fn pairs(ctx: &RepoCtx, at: &str) -> Result<Vec<[Vec<String>; 2]>, String> {
    let log = ctx.run(&["log", "--first-parent", "--merges", "-n", "200", "--format=%P", at])?;
    let mut sides: Vec<Vec<String>> = Vec::new();
    for line in log.lines() {
        let parents: Vec<&str> = line.split(' ').collect();
        let [main, side] = parents[..] else { continue };
        let range = format!("{main}..{side}");
        let own = ctx.run(&["rev-list", "--reverse", "--no-merges", "-n", "13", &range]).unwrap_or_default();
        let own: Vec<String> = own.lines().map(String::from).collect();
        if (1..=12).contains(&own.len()) {
            sides.push(own);
        }
    }
    let mut sides = sides.into_iter();
    let mut out = Vec::new();
    while let (Some(a), Some(b)) = (sides.next(), sides.next()) {
        // One commit each says nothing about keeping a branch together.
        if a.len() + b.len() > 2 && !a.iter().any(|c| b.contains(c)) {
            out.push([a, b]);
        }
    }
    Ok(spread(out, PAIRS))
}

/// Do `work` for every item on a few threads, results in order.
fn each<T: Sync, R: Send>(items: &[T], work: impl Fn(&T) -> R + Sync) -> Vec<R> {
    let next = AtomicUsize::new(0);
    let done: Mutex<BTreeMap<usize, R>> = Mutex::default();
    std::thread::scope(|s| {
        for _ in 0..WORKERS {
            s.spawn(|| {
                while let Some(item) = items.get(next.fetch_add(1, Ordering::Relaxed)) {
                    let i = items.iter().position(|x| std::ptr::eq(x, item)).unwrap_or_default();
                    let result = work(item);
                    done.lock().unwrap_or_else(|e| e.into_inner()).insert(i, result);
                }
            });
        }
    });
    done.into_inner().unwrap_or_else(|e| e.into_inner()).into_values().collect()
}

/// Every run and pair of branches of one repository.
fn score(repo: &Path, at: &str) -> Result<Scores, String> {
    let ctx = &RepoCtx::open(repo);
    let runs = runs(ctx, at)?;
    let names = trial::names(ctx, at)?;
    let trials = each(&runs, |r| trial::run(ctx, &names, &r.base, &r.commits).map(|t| t.map(|t| (r.commits[0].clone(), t))));
    let branches = each(&pairs(ctx, at)?, |sides| trial::branches(ctx, sides));
    let failed = trials.iter().filter(|t| t.is_err()).count() + branches.iter().filter(|b| b.is_err()).count();
    if failed > 0 {
        eprintln!("{}: {failed} runs could not be read", repo.display());
    }
    Ok(Scores {
        name: std::path::absolute(repo)
            .ok()
            .and_then(|p| Some(p.file_stem()?.to_string_lossy().into_owned()))
            .unwrap_or_default(),
        trials: trials.into_iter().filter_map(|t| t.ok().flatten()).collect(),
        branches: branches.into_iter().flatten().collect(),
    })
}

/// The mean of some numbers, in percent; `-` for none.
fn mean(numbers: impl Iterator<Item = f64>) -> Option<f64> {
    let all: Vec<f64> = numbers.collect();
    (!all.is_empty()).then(|| 100.0 * all.iter().sum::<f64>() / all.len() as f64)
}

/// A mean as text.
fn shown(n: Option<f64>) -> String {
    n.map_or("-".into(), |n| format!("{n:.1}"))
}

/// A share as text, in percent.
fn share((part, all): (usize, usize)) -> String {
    shown((all > 0).then(|| 100.0 * part as f64 / all as f64))
}

/// The mean over repositories of the mean over their runs, so a long history does not outweigh a
/// short one. A repository with fewer than [`FULL`] runs counts for less.
fn over(all: &[Scores], of: impl Fn(&Trial) -> Score, half: Option<usize>) -> Option<f64> {
    let (mut sum, mut weight) = (0.0, 0.0);
    for s in all {
        let runs = s.trials.iter().enumerate().filter(|(i, _)| half.is_none_or(|h| i % 2 == h));
        if let Some(m) = mean(runs.map(|(_, (_, t))| of(t).both())) {
            let w = s.trials.len().min(FULL) as f64;
            sum += m * w;
            weight += w;
        }
    }
    (weight > 0.0).then(|| sum / weight)
}

/// Print the tables.
fn report(all: &[Scores]) {
    let add = |a: (usize, usize), b: (usize, usize)| (a.0 + b.0, a.1 + b.1);
    println!(
        "{:<16} {:>5} {:>6} {:>7} {:>9} {:>7} {:>7} {:>7} {:>7} {:>7} {:>7} {:>7} {:>8}",
        "repository", "runs", "score", "apart", "together", "left", "mixed", "order", "|one", "file", "folder", "|pairs", "branches"
    );
    for s in all {
        let of = |f: &dyn Fn(&Trial) -> f64| shown(mean(s.trials.iter().map(|(_, t)| f(t))));
        let sum = |f: &dyn Fn(&Trial) -> (usize, usize)| share(s.trials.iter().map(|(_, t)| f(t)).fold((0, 0), add));
        println!(
            "{:<16} {:>5} {:>6} {:>7} {:>9} {:>7} {:>7} {:>7} {:>7} {:>7} {:>7} {:>7} {:>8}",
            s.name,
            s.trials.len(),
            of(&|t| t.split.both()),
            of(&|t| t.split.apart),
            of(&|t| t.split.together),
            sum(&|t| (t.left, t.blocks)),
            sum(&|t| t.mixed),
            sum(&|t| t.order),
            of(&|t| t.one.both()),
            of(&|t| t.per_file.both()),
            of(&|t| t.per_folder.both()),
            s.branches.len(),
            shown(mean(s.branches.iter().map(|b| b.both()))),
        );
    }
    let split = |t: &Trial| t.split;
    println!(
        "\nscore {:.2} (first half {}, held back {}); one commit {}, per file {}, per folder {}",
        over(all, split, None).unwrap_or_default(),
        shown(over(all, split, Some(0))),
        shown(over(all, split, Some(1))),
        shown(over(all, |t| t.one, None)),
        shown(over(all, |t| t.per_file, None)),
        shown(over(all, |t| t.per_folder, None)),
    );
    println!("\n{:<10} {:>6} {:>7} {:>10} {:>11} {:>10}", "rule", "links", "right", "adds", "first half", "held back");
    for rule in Rule::ALL {
        let links = all
            .iter()
            .flat_map(|s| &s.trials)
            .filter_map(|(_, t)| t.links.get(&rule).copied())
            .fold((0, 0), add);
        let adds = |half: Option<usize>| {
            let with = over(all, split, half).unwrap_or_default();
            let without = over(all, |t| t.without.get(&rule).copied().unwrap_or_default(), half).unwrap_or_default();
            format!("{:+.2}", with - without)
        };
        println!(
            "{:<10} {:>6} {:>7} {:>10} {:>11} {:>10}",
            format!("{rule:?}"),
            links.1,
            share(links),
            adds(None),
            adds(Some(0)),
            adds(Some(1)),
        );
    }

    let runs: Vec<&Trial> = all.iter().flat_map(|s| &s.trials).map(|(_, t)| t).collect();
    let mut missed: BTreeMap<&str, f64> = BTreeMap::new();
    for (what, n) in runs.iter().flat_map(|t| &t.missed) {
        *missed.entry(what).or_default() += 100.0 * n / runs.len() as f64;
    }
    let mut missed: Vec<(&str, f64)> = missed.into_iter().collect();
    missed.sort_by(|a, b| b.1.total_cmp(&a.1));
    println!("\nblocks of one real commit kept apart, in points of `together`");
    for (what, n) in missed.iter().take(MISSED) {
        println!("{n:>6.2}  {what}");
    }
}
