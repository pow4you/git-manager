//! Trying the split on real history: a run of commits is put back together as if none of it was
//! committed, split again, and compared with how it really was committed.
//!
//! Which commit a changed line came from is followed line by line through the run's own diffs, so
//! the answer does not depend on anything the engine reads. `checks/split_eval.rs` picks the runs
//! and prints the scores.

use std::collections::{BTreeMap, BTreeSet, HashMap};

use super::evidence::{self, Edge, Why};
use super::renames;
use super::split::{self, Join};
use super::together::{self, Together, Weak};
use super::units::{self, Changes, Kind};
use crate::core::repo_ctx::RepoCtx;
use crate::services::changes::reading::{self, Status, dir_of};

/// A rule the split works by: a kind of link, or a way of joining blocks.
#[derive(Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Debug)]
pub(crate) enum Rule {
    /// A name another block adds.
    Uses,
    /// Call sites of a changed signature.
    Calls,
    /// A test and what it tests.
    Tests,
    /// A new use of a changed definition.
    Follows,
    /// A definition removed with its uses.
    Drops,
    /// Markup and the style rules for its classes.
    Styles,
    /// Code and the keys of data files it names.
    Keys,
    /// Imports and what they serve.
    Imports,
    /// The same rename.
    Rename,
    /// Imports of a renamed file.
    Paths,
    /// Lines that moved.
    Moved,
    /// A manifest and its lock file.
    Lockfile,
    /// Formatting, comments and docs each gather.
    Asides,
    /// Rule 2.
    Helpers,
    /// Rule 3.
    OneUsed,
    /// Rule 4, blocks.
    SameFile,
    /// Rule 4, blocks of files that go to several commits.
    Nearest,
    /// Rule 4, files that changed together before.
    History,
    /// Rule 4, tests by name.
    Named,
    /// Rule 4, files.
    LoneFile,
}

impl Rule {
    /// Every rule, in the order they are printed.
    pub(crate) const ALL: [Rule; 20] = [
        Rule::Uses,
        Rule::Calls,
        Rule::Tests,
        Rule::Follows,
        Rule::Drops,
        Rule::Styles,
        Rule::Keys,
        Rule::Imports,
        Rule::Rename,
        Rule::Paths,
        Rule::Moved,
        Rule::Lockfile,
        Rule::Asides,
        Rule::Helpers,
        Rule::OneUsed,
        Rule::SameFile,
        Rule::Nearest,
        Rule::History,
        Rule::Named,
        Rule::LoneFile,
    ];

    /// The rule behind a link.
    fn of(why: &Why) -> Rule {
        match why {
            Why::Uses(_) => Rule::Uses,
            Why::Calls(_) => Rule::Calls,
            Why::Tests(_) | Why::Runs(_) => Rule::Tests,
            Why::Follows(_) => Rule::Follows,
            Why::Drops(_) => Rule::Drops,
            Why::Styles(_) => Rule::Styles,
            Why::Key(_) => Rule::Keys,
            Why::ImportsFor => Rule::Imports,
            Why::Rename(..) => Rule::Rename,
            Why::Path(_) => Rule::Paths,
            Why::Moved => Rule::Moved,
            Why::Lockfile => Rule::Lockfile,
            Why::Kind(_) => Rule::Asides,
        }
    }

    /// The rule as a way of joining blocks, when it is one.
    fn join(self) -> Option<Join> {
        match self {
            Rule::Helpers => Some(Join::Helpers),
            Rule::OneUsed => Some(Join::OneUsed),
            Rule::SameFile => Some(Join::SameFile),
            Rule::Nearest => Some(Join::Nearest),
            Rule::History => Some(Join::History),
            Rule::Named => Some(Join::Named),
            Rule::LoneFile => Some(Join::LoneFile),
            _ => None,
        }
    }
}

/// How well some grouping matches the real commits, 0 to 1 (B-cubed: per block, how much of its
/// commit belongs there, and how much of its real commit is there).
#[derive(Clone, Copy, Default, Debug, PartialEq)]
pub(crate) struct Score {
    /// Blocks in one commit that belong together.
    pub(crate) apart: f64,
    /// Blocks that belong together that are in one commit.
    pub(crate) together: f64,
}

impl Score {
    /// Both in one number (their harmonic mean).
    pub(crate) fn both(self) -> f64 {
        let sum = self.apart + self.together;
        if sum == 0.0 { 0.0 } else { 2.0 * self.apart * self.together / sum }
    }
}

/// Compare a grouping with the real one; both give each item's group, None for an item on its
/// own.
pub(crate) fn compare(got: &[Option<usize>], real: &[usize]) -> Score {
    let n = real.len();
    if n == 0 {
        return Score::default();
    }
    let same = |i: usize, j: usize| i == j || (got[i].is_some() && got[i] == got[j]);
    let (mut apart, mut together) = (0.0, 0.0);
    for i in 0..n {
        let mine = (0..n).filter(|&j| same(i, j)).count();
        let theirs = (0..n).filter(|&j| real[i] == real[j]).count();
        let both = (0..n).filter(|&j| same(i, j) && real[i] == real[j]).count();
        apart += both as f64 / mine as f64;
        together += both as f64 / theirs as f64;
    }
    Score {
        apart: apart / n as f64,
        together: together / n as f64,
    }
}

/// A link that joins blocks of different real commits.
#[derive(Debug, Clone)]
pub(crate) struct Wrong {
    /// The rule that made it.
    pub(crate) rule: Rule,
    /// The two blocks and the name between them, in words.
    pub(crate) text: String,
}

/// What came out of one run of commits.
#[derive(Debug, Clone)]
pub(crate) struct Trial {
    /// Blocks the changes were cut into.
    pub(crate) blocks: usize,
    /// Changed lines whose block is mostly another commit's, and all changed lines.
    pub(crate) mixed: (usize, usize),
    /// Blocks left uncommitted.
    pub(crate) left: usize,
    /// The engine's split.
    pub(crate) split: Score,
    /// The split without each rule.
    pub(crate) without: BTreeMap<Rule, Score>,
    /// Everything as one commit, for comparison.
    pub(crate) one: Score,
    /// One commit per file, for comparison.
    pub(crate) per_file: Score,
    /// One commit per folder, for comparison.
    pub(crate) per_folder: Score,
    /// Links per rule: between blocks of one real commit, and all.
    pub(crate) links: BTreeMap<Rule, (usize, usize)>,
    /// Pairs of blocks of different commits, in both the split and the real history: those in
    /// the real order, and all.
    pub(crate) order: (usize, usize),
    /// Links between blocks of different real commits.
    pub(crate) wrong: Vec<Wrong>,
    /// What keeps blocks of one real commit apart: how much of the missing `together` is between
    /// blocks of these kinds and places (see [`apart_by`]).
    pub(crate) missed: BTreeMap<String, f64>,
}

/// Which commit of the run each changed line came from.
#[derive(Default)]
struct Origins {
    /// For a removed line, by path and line number in the base.
    removed: HashMap<(String, u32), usize>,
    /// For each line at the end of the run, by path; None for a line of the base.
    now: HashMap<String, Vec<Line>>,
    /// Lines each commit changed, by path.
    touched: HashMap<String, BTreeMap<usize, usize>>,
}

/// Where a line at some point of the run came from.
#[derive(Clone, Copy, Debug, PartialEq)]
enum Line {
    /// The base, with its line number there.
    Base(u32),
    /// A commit of the run.
    Commit(usize),
}

impl Origins {
    /// Follow the lines of `files` (path and number of lines in the base) through the patches of
    /// the run's commits, oldest first.
    fn follow(files: &HashMap<String, usize>, patches: &[Vec<reading::FileChange>]) -> Origins {
        let mut out = Origins::default();
        for (path, lines) in files {
            out.now.insert(path.clone(), (1..=*lines as u32).map(Line::Base).collect());
        }
        for (commit, patch) in patches.iter().enumerate() {
            for f in patch {
                let Some(lines) = out.now.get_mut(&f.path) else { continue };
                let mut hunks: Vec<_> = f.hunks.iter().collect();
                hunks.sort_by_key(|h| std::cmp::Reverse(h.old_start));
                let mut changed = 0;
                for h in hunks {
                    let count = h.old_count as usize;
                    let at = if count == 0 { h.old_start as usize } else { h.old_start as usize - 1 };
                    let (at, end) = (at.min(lines.len()), (at + count).min(lines.len()));
                    let gone: Vec<Line> = lines
                        .splice(at..end, std::iter::repeat_n(Line::Commit(commit), h.new_count as usize))
                        .collect();
                    for l in gone {
                        if let Line::Base(no) = l {
                            out.removed.insert((f.path.clone(), no), commit);
                        }
                    }
                    changed += count + h.new_count as usize;
                }
                *out.touched.entry(f.path.clone()).or_default().entry(commit).or_default() += changed.max(1);
            }
        }
        out
    }

    /// How many lines of block `b` came from each commit.
    fn votes(&self, ch: &Changes, b: usize) -> BTreeMap<usize, usize> {
        let block = &ch.blocks[b];
        if block.atoms.is_empty() {
            return self.touched.get(&block.path).cloned().unwrap_or_default();
        }
        let mut votes = BTreeMap::new();
        for a in block.atoms.iter().map(|&a| &ch.atoms[a]) {
            let from = if a.removal {
                a.old_no.and_then(|no| self.removed.get(&(block.path.clone(), no)).copied())
            } else {
                let line = a
                    .new_no
                    .and_then(|no| self.now.get(&block.path)?.get(no as usize - 1).copied());
                match line {
                    Some(Line::Commit(c)) => Some(c),
                    _ => None,
                }
            };
            if let Some(c) = from {
                *votes.entry(c).or_default() += 1;
            }
        }
        votes
    }
}

/// The group of each block when blocks with the same `key` are one commit.
fn grouped<K: Ord>(ch: &Changes, key: impl Fn(&units::Block) -> K) -> Vec<Option<usize>> {
    let mut keys: BTreeMap<K, usize> = BTreeMap::new();
    ch.blocks
        .iter()
        .map(|b| {
            let next = keys.len();
            Some(*keys.entry(key(b)).or_insert(next))
        })
        .collect()
}

/// The names of the files each commit up to `at` changed.
pub(crate) fn names(ctx: &RepoCtx, at: &str) -> Result<String, String> {
    together::log(ctx, at, None, usize::MAX)
}

/// Put the commits after `base` up to the last of `commits` (oldest first, each the parent of the
/// next) back together, split them again and compare. `names` is [`names`] of the whole history, of
/// which only the part before `base` is used. None when fewer than two of them are still
/// visible in the result.
pub(crate) fn run(ctx: &RepoCtx, names: &str, base: &str, commits: &[String]) -> Result<Option<Trial>, String> {
    let Some(tip) = commits.last() else { return Ok(None) };
    const DIFF: [&str; 4] = ["-U0", "--no-renames", "--no-color", "--no-ext-diff"];
    let range = format!("{base}..{tip}");
    let mut args = vec!["-c", "core.quotepath=off", "diff"];
    args.extend(DIFF);
    args.extend([base, tip.as_str()]);
    let patch = ctx.run(&args)?;
    let mut args = vec!["-c", "core.quotepath=off", "log", "--reverse", "--format=format:%x01"];
    args.extend(DIFF);
    args.push(&range);
    let log = ctx.run(&args)?;
    let patches: Vec<Vec<reading::FileChange>> = log.split('\u{1}').skip(1).map(reading::patch_files).collect();

    let mut files = reading::read_patch(ctx, &patch, base)?;
    for f in files.iter_mut().filter(|f| f.hunks.is_empty()) {
        f.whole = true;
    }
    files.sort_by(|a, b| a.path.cmp(&b.path));
    let sizes: HashMap<String, usize> = files
        .iter()
        .map(|f| {
            let lines = if f.status == Status::Added { 0 } else { reading::split_lines(&f.old_text).0.len() };
            (f.path.clone(), lines)
        })
        .collect();
    let origins = Origins::follow(&sizes, &patches);
    let renames = renames::find(ctx, &files, base, true);
    let mut ch = units::read(ctx, files);
    ch.renames = renames;
    let weak = together::weak(&ch, &Together::before(names, base));
    Ok(ctx.compute(|| judge(&ch, &weak, &origins)))
}

/// Two blocks of one real commit that the split keeps apart, in words: their kinds, how near they
/// are, and whether both are in a commit.
fn apart_by(ch: &Changes, place: &[Option<usize>], i: usize, j: usize) -> String {
    let (a, b) = (&ch.blocks[i], &ch.blocks[j]);
    let mut kinds = [format!("{:?}", a.kind), format!("{:?}", b.kind)];
    kinds.sort();
    let near = if a.file == b.file {
        "same file"
    } else if dir_of(&a.path) == dir_of(&b.path) {
        "same folder"
    } else {
        "elsewhere"
    };
    let left = match (place[i], place[j]) {
        (Some(_), Some(_)) => "two commits",
        (None, None) => "both left",
        _ => "one left",
    };
    format!("{}, {near}, {left}", kinds.join(" and "))
}

/// Split the changes and compare with where their lines came from.
fn judge(ch: &Changes, weak: &[Weak], origins: &Origins) -> Option<Trial> {
    let n = ch.blocks.len();
    let mut mixed = (0, 0);
    let mut real: Vec<usize> = Vec::with_capacity(n);
    // Blocks without a known origin (the same text removed and added again) are left out.
    let mut known: Vec<usize> = Vec::with_capacity(n);
    for b in 0..n {
        let votes = origins.votes(ch, b);
        let all: usize = votes.values().sum();
        if let Some((&commit, &most)) = votes.iter().max_by_key(|&(&c, &v)| (v, std::cmp::Reverse(c))) {
            mixed.0 += all - most;
            mixed.1 += all;
            real.push(commit);
            known.push(b);
        }
    }
    if real.iter().collect::<BTreeSet<_>>().len() < 2 {
        return None;
    }
    let mut origin: Vec<Option<usize>> = vec![None; n];
    for (&b, &commit) in known.iter().zip(&real) {
        origin[b] = Some(commit);
    }
    let score = |place: &[Option<usize>]| {
        let got: Vec<Option<usize>> = known.iter().map(|&b| place[b]).collect();
        compare(&got, &real)
    };

    let edges = evidence::edges(ch);
    let split = split::split(ch, &edges, weak);
    let without = Rule::ALL
        .into_iter()
        .map(|rule| {
            let kept: Vec<Edge> = edges.iter().filter(|e| Rule::of(&e.why) != rule).cloned().collect();
            (rule, score(&split::split_without(ch, &kept, weak, rule.join()).place))
        })
        .collect();

    let mut links: BTreeMap<Rule, (usize, usize)> = BTreeMap::new();
    let mut wrong = Vec::new();
    for e in &edges {
        let (Some(a), Some(b)) = (origin[e.from], origin[e.to]) else { continue };
        let rule = Rule::of(&e.why);
        let count = links.entry(rule).or_default();
        count.1 += 1;
        if a == b {
            count.0 += 1;
        } else {
            let name = |i: usize| format!("{}: {}", ch.blocks[i].path, ch.blocks[i].label);
            wrong.push(Wrong {
                rule,
                text: format!("[{a}] {} -> [{b}] {} ({:?})", name(e.from), name(e.to), e.why),
            });
        }
    }

    let mut order = (0, 0);
    for (x, &i) in known.iter().enumerate() {
        for (y, &j) in known.iter().enumerate().skip(x + 1) {
            let (Some(a), Some(b)) = (split.place[i], split.place[j]) else { continue };
            if a != b && real[x] != real[y] {
                order.1 += 1;
                order.0 += usize::from((a < b) == (real[x] < real[y]));
            }
        }
    }
    let mut missed: BTreeMap<String, f64> = BTreeMap::new();
    for (x, &i) in known.iter().enumerate() {
        let theirs: Vec<usize> = (0..known.len()).filter(|&y| real[y] == real[x]).collect();
        for &y in &theirs {
            let j = known[y];
            if i != j && (split.place[i].is_none() || split.place[i] != split.place[j]) {
                let share = 1.0 / (theirs.len() * known.len()) as f64;
                *missed.entry(apart_by(ch, &split.place, i, j)).or_default() += share;
            }
        }
    }
    let aside = |k: Kind| evidence::is_aside(k).then_some(k);
    Some(Trial {
        blocks: known.len(),
        mixed,
        left: known.iter().filter(|&&b| split.place[b].is_none()).count(),
        split: score(&split.place),
        without,
        one: score(&vec![Some(0); n]),
        per_file: score(&grouped(ch, |b| b.file)),
        per_folder: score(&grouped(ch, |b| (aside(b.kind), dir_of(&b.path).to_string()))),
        links,
        order,
        wrong,
        missed,
    })
}

/// How well commits of branches that were merged next to each other are told apart: `sides` holds
/// each branch's own commits, oldest first.
pub(crate) fn branches(ctx: &RepoCtx, sides: &[Vec<String>]) -> Result<Score, String> {
    let commits: Vec<String> = sides.iter().flatten().cloned().collect();
    let real: Vec<usize> = sides.iter().enumerate().flat_map(|(i, s)| s.iter().map(move |_| i)).collect();
    let feet = evidence::of_commits(ctx, &commits)?;
    if feet.len() != real.len() {
        return Err("Some commits could not be read.".into());
    }
    let mut got = vec![None; real.len()];
    for (g, set) in evidence::group_commits(&feet).iter().enumerate() {
        for &i in set {
            got[i] = Some(g);
        }
    }
    Ok(compare(&got, &real))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_grouping_is_scored_by_what_it_joins_and_what_it_parts() {
        let real = [0, 0, 1, 1];
        let exact = compare(&[Some(5), Some(5), Some(2), Some(2)], &real);
        assert_eq!((exact.apart, exact.together, exact.both()), (1.0, 1.0, 1.0));
        let one = compare(&[Some(0); 4], &real);
        assert_eq!((one.apart, one.together), (0.5, 1.0));
        // Blocks left uncommitted are each on their own.
        let none = compare(&[None; 4], &real);
        assert_eq!((none.apart, none.together), (1.0, 0.5));
    }

    #[test]
    fn lines_are_followed_through_the_commits_that_changed_them() {
        let patch = |text: &str| reading::patch_files(&format!("diff --git a/f b/f\n--- a/f\n+++ b/f\n{text}"));
        // Base a b c; first b becomes x y, then a goes and y becomes z.
        let patches = [
            patch("@@ -2 +2,2 @@\n-b\n+x\n+y\n"),
            patch("@@ -1 +0,0 @@\n-a\n@@ -3 +2 @@\n-y\n+z\n"),
        ];
        let o = Origins::follow(&HashMap::from([("f".to_string(), 3)]), &patches);
        assert_eq!(o.now["f"], [Line::Commit(0), Line::Commit(1), Line::Base(3)]);
        assert_eq!(o.removed[&("f".to_string(), 1)], 1);
        assert_eq!(o.removed[&("f".to_string(), 2)], 0);
    }
}
