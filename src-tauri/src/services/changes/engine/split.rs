//! Commits: the blocks of the uncommitted changes grouped into commits that each build on the
//! ones before them, by evidence only.
//!
//! The rules, in order:
//! 1. Blocks with a mutual link (the same rename, a move, a manifest and its lock file) and
//!    blocks of the same aside kind (formatting, comments, docs) form one commit.
//! 2. A block that stands alone and is used by others goes with every block using it: a helper
//!    and its callers are one change ("Add X and use it in a and b").
//! 3. A commit that uses exactly one other commit joins it; one that uses two or more stays a
//!    commit of its own, after them.
//! 4. A block without any link joins the commit holding the other changes of its file, or the
//!    change nearest to it when they went to several commits. Otherwise a weak link places it: a
//!    test goes with the file it is named after, and a file with the one it changed together with
//!    before (see `together`). A file whose blocks have no links and that is the only change in its
//!    folder is a commit. Everything else is left uncommitted until placed.
//!
//!    None of this joins two commits: only strong links do.
//! 5. Commits are ordered so that whatever a commit uses comes before it; imports go with the
//!    first commit that needs them.

use std::collections::{BTreeMap, BTreeSet, HashMap};

use super::evidence::{Edge, Why, is_aside, refers};
use super::together::{Hint, Weak};
use super::units::{Changes, Kind};
use crate::services::changes::reading::{Groups, and_list, dir_of, file_name, is_test, tested_stem};
use crate::services::changes::symbols;

/// How the blocks were grouped.
pub struct Split {
    /// Commits in order, each a list of block indices.
    pub commits: Vec<Vec<usize>>,
    /// The commit of each block; None when it is left uncommitted.
    pub place: Vec<Option<usize>>,
    /// Why each block is where it is.
    pub reasons: Vec<String>,
}

/// Why a block joined its commit, when not by a link of its own.
#[derive(Clone, Copy, PartialEq)]
enum Joined {
    /// A link of its own (a use, call, test or import) joined it.
    Link,
    /// Rule 4: no link, but every other change in its file is in that commit.
    ByFile,
    /// Rule 4: no link, but the change nearest to it in its file is in that commit.
    Near,
    /// Rule 4: a weak link, by its index.
    Weak(usize),
    /// Rule 4: the only change in its folder.
    Lone,
}

/// Order of a commit by what it holds: dependencies first, then code, tests, formatting,
/// comments and docs.
fn rank(kinds: &BTreeSet<Kind>) -> u8 {
    match kinds.iter().collect::<Vec<_>>().as_slice() {
        [Kind::Dependency] => 0,
        [Kind::Test] => 2,
        [Kind::Format] => 3,
        [Kind::Comment] => 4,
        [Kind::Docs] => 5,
        _ => 1,
    }
}

/// The size of each group, keyed by its root.
fn sizes(g: &mut Groups, n: usize) -> HashMap<usize, usize> {
    let mut out: HashMap<usize, usize> = HashMap::new();
    for i in 0..n {
        *out.entry(g.find(i)).or_default() += 1;
    }
    out
}

/// The rules that join blocks beyond the links themselves, so each can be measured on its own
/// (see `trial`).
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Join {
    /// Rule 2: a helper goes with every block using it.
    Helpers,
    /// Rule 4: a block without links joins the one commit of its file.
    SameFile,
    /// Rule 4: in a file that goes to several commits, a block without links joins the commit of
    /// the change nearest to it.
    Nearest,
    /// Rule 3: a commit joins the one commit it uses.
    OneUsed,
    /// Rule 4: a block without links goes where the files its own changes with went.
    History,
    /// Rule 4: a test without links goes with the file it is named after, and the other way round.
    Named,
    /// Rule 4: the only changed file of a folder is a commit.
    LoneFile,
}

/// Lines between two blocks of one file.
fn gap(ch: &Changes, a: usize, b: usize) -> usize {
    let lines = |b: usize| ch.blocks[b].atoms.iter().map(|&x| ch.atoms[x].at);
    lines(a)
        .flat_map(|x| lines(b).map(move |y| x.abs_diff(y)))
        .min()
        .unwrap_or(usize::MAX)
}

/// Group the blocks into commits by their links (see the module docs for the rules), and
/// say why each block is where it is.
pub fn split(ch: &Changes, edges: &[Edge], weak: &[Weak]) -> Split {
    split_without(ch, edges, weak, None)
}

/// [`split`] with one rule turned off.
pub(super) fn split_without(ch: &Changes, edges: &[Edge], weak: &[Weak], off: Option<Join>) -> Split {
    let on = |rule: Join| off != Some(rule);
    let n = ch.blocks.len();
    let is_import = |i: usize| ch.blocks[i].import_for.is_some();
    let mut g = Groups::new(n);
    let mut linked: Vec<bool> = ch.blocks.iter().map(|b| is_aside(b.kind)).collect();
    for e in edges {
        linked[e.from] = true;
        linked[e.to] = true;
    }

    // 1. Mutual links.
    for e in edges.iter().filter(|e| !e.why.directed()) {
        g.union(e.from, e.to);
    }
    // Uses between blocks, imports left out (they are placed last).
    let uses: Vec<&Edge> = edges
        .iter()
        .filter(|e| e.why.directed() && e.why != Why::ImportsFor)
        .collect();

    // 2. Helpers that stand alone go with every user.
    let size = sizes(&mut g, n);
    let alone_at_start: Vec<bool> = (0..n).map(|i| size[&g.find(i)] == 1).collect();
    for e in &uses {
        if on(Join::Helpers) && alone_at_start[e.to] {
            g.union(e.from, e.to);
        }
    }

    // 3. A commit that uses one other commit joins it.
    if on(Join::OneUsed) {
        let mut targets: BTreeMap<usize, BTreeSet<usize>> = BTreeMap::new();
        for e in &uses {
            let (user, def) = (g.find(e.from), g.find(e.to));
            if user != def {
                targets.entry(user).or_default().insert(def);
            }
        }
        for (user, defs) in targets {
            if let [one] = defs.iter().copied().collect::<Vec<_>>()[..] {
                g.union(user, one);
            }
        }
    }

    // 4. Blocks without links.
    let mut joined: Vec<Joined> = vec![Joined::Link; n];
    let size = sizes(&mut g, n);
    let single = |g: &mut Groups, i: usize| size[&g.find(i)] == 1;
    let codeish = |i: usize| matches!(ch.blocks[i].kind, Kind::Code | Kind::Test | Kind::Config);
    let mut by_file: Vec<(usize, usize, Joined)> = Vec::new();
    for i in 0..n {
        if !on(Join::SameFile) || linked[i] || !single(&mut g, i) || !codeish(i) {
            continue;
        }
        let mut homes: BTreeSet<usize> = BTreeSet::new();
        for j in 0..n {
            if j != i
                && ch.blocks[j].file == ch.blocks[i].file
                && !is_import(j)
                && (linked[j] || !single(&mut g, j))
            {
                homes.insert(g.find(j));
            }
        }
        if let [home] = homes.iter().copied().collect::<Vec<_>>()[..] {
            by_file.push((i, home, Joined::ByFile));
        } else if on(Join::Nearest)
            && let Some(home) = (0..n)
                .filter(|&j| {
                    j != i
                        && ch.blocks[j].file == ch.blocks[i].file
                        && !is_import(j)
                        && (linked[j] || !single(&mut g, j))
                })
                .min_by_key(|&j| gap(ch, i, j))
        {
            by_file.push((i, home, Joined::Near));
        }
    }
    for (i, home, how) in by_file {
        g.union(i, home);
        joined[i] = how;
    }
    // Each block still alone goes with a block of the file its own has the strongest weak link to.
    let size = sizes(&mut g, n);
    let single = |g: &mut Groups, i: usize| size[&g.find(i)] == 1;
    let mut by_weak: Vec<(usize, usize, usize)> = Vec::new();
    for i in 0..n {
        if linked[i] || is_import(i) || !single(&mut g, i) {
            continue;
        }
        let best = weak.iter().enumerate().find_map(|(w, link)| {
            let allowed = on(if link.hint == Hint::Named { Join::Named } else { Join::History });
            if !allowed || link.from != ch.blocks[i].file {
                return None;
            }
            let there = (0..n).filter(|&j| ch.blocks[j].file == link.to && !is_import(j));
            // The largest commit the other file is in.
            let to = there.max_by_key(|&j| (size[&g.find(j)], std::cmp::Reverse(j)))?;
            Some((i, to, w))
        });
        by_weak.extend(best);
    }
    for (i, to, w) in by_weak {
        g.union(i, to);
        linked[i] = true;
        linked[to] = true;
        joined[i] = Joined::Weak(w);
    }
    let size = sizes(&mut g, n);
    let single = |g: &mut Groups, i: usize| size[&g.find(i)] == 1;
    let mut per_dir: HashMap<&str, usize> = HashMap::new();
    for f in &ch.files {
        *per_dir.entry(dir_of(&f.path)).or_default() += 1;
    }
    for (fi, f) in ch.files.iter().enumerate() {
        let of_file: Vec<usize> = (0..n).filter(|&i| ch.blocks[i].file == fi).collect();
        if !on(Join::LoneFile) || of_file.is_empty() || per_dir[dir_of(&f.path)] != 1 {
            continue;
        }
        if of_file.iter().all(|&i| !linked[i] && single(&mut g, i)) {
            for w in of_file.windows(2) {
                g.union(w[0], w[1]);
            }
            for &i in &of_file {
                joined[i] = Joined::Lone;
            }
        }
    }

    // Which sets are commits: anything with a link, or grouped by rule 4. Imports wait.
    let committed = |set: &[usize]| -> bool {
        set.len() > 1 || joined[set[0]] == Joined::Lone || (linked[set[0]] && !is_import(set[0]))
    };
    let mut sets: Vec<Vec<usize>> = g
        .sets()
        .into_iter()
        .filter(|s| !s.iter().all(|&i| is_import(i)) && committed(s))
        .collect();
    sets.sort_by_key(|s| {
        let kinds: BTreeSet<Kind> = s.iter().map(|&i| ch.blocks[i].kind).collect();
        (rank(&kinds), s[0])
    });

    // 5. Order by what each commit uses.
    let mut sets = in_order(sets, n, &uses);
    let mut place: Vec<Option<usize>> = vec![None; n];
    for (ci, s) in sets.iter().enumerate() {
        for &i in s {
            place[i] = Some(ci);
        }
    }
    // Imports go with the first commit that needs them; those serving nothing in a commit
    // follow rule 4.
    let waiting: Vec<usize> = (0..n).filter(|&i| is_import(i) && place[i].is_none()).collect();
    for i in waiting {
        let targets = ch.blocks[i].import_for.clone().unwrap_or_default();
        let first = targets.iter().filter_map(|&t| place[t]).min();
        let home = first.or_else(|| {
            if !targets.is_empty() {
                return None;
            }
            let homes: BTreeSet<usize> = (0..n)
                .filter(|&j| j != i && ch.blocks[j].file == ch.blocks[i].file)
                .filter_map(|j| place[j])
                .collect();
            match homes.iter().copied().collect::<Vec<_>>()[..] {
                [one] if on(Join::SameFile) => {
                    joined[i] = Joined::ByFile;
                    Some(one)
                }
                _ => None,
            }
        });
        if let Some(c) = home {
            place[i] = Some(c);
            sets[c].push(i);
            sets[c].sort_unstable();
        }
    }
    let reasons = reasons(ch, edges, weak, &place, &joined);
    Split {
        commits: sets,
        place,
        reasons,
    }
}

/// Order the commits so that a commit comes after every commit whose names it uses, keeping
/// the given order otherwise. In a cycle the earliest goes first.
fn in_order(sets: Vec<Vec<usize>>, n: usize, uses: &[&Edge]) -> Vec<Vec<usize>> {
    let mut of: Vec<Option<usize>> = vec![None; n];
    for (ci, s) in sets.iter().enumerate() {
        for &i in s {
            of[i] = Some(ci);
        }
    }
    let mut needs: Vec<BTreeSet<usize>> = vec![BTreeSet::new(); sets.len()];
    for e in uses {
        if let (Some(user), Some(def)) = (of[e.from], of[e.to])
            && user != def
        {
            needs[user].insert(def);
        }
    }
    let mut done = vec![false; sets.len()];
    let mut order = Vec::with_capacity(sets.len());
    while order.len() < sets.len() {
        let next = (0..sets.len())
            .find(|&c| !done[c] && needs[c].iter().all(|&d| done[d]))
            .or_else(|| (0..sets.len()).find(|&c| !done[c]))
            .unwrap_or_default();
        done[next] = true;
        order.push(next);
    }
    let mut sets: Vec<Option<Vec<usize>>> = sets.into_iter().map(Some).collect();
    order.into_iter().filter_map(|c| sets[c].take()).collect()
}

/// Which commits each commit uses, from the links between their blocks (for the brancher).
pub fn commit_needs(split: &Split, edges: &[Edge]) -> Vec<BTreeSet<usize>> {
    let mut needs = vec![BTreeSet::new(); split.commits.len()];
    for e in edges.iter().filter(|e| e.why.directed()) {
        // An import block serves its target: the target's commit needs the import's.
        let (user, def) = if e.why == Why::ImportsFor {
            (e.to, e.from)
        } else {
            (e.from, e.to)
        };
        if let (Some(u), Some(d)) = (split.place[user], split.place[def])
            && u != d
        {
            needs[u].insert(d);
        }
    }
    needs
}

// ---------------------------------------------------------------------------------------------
// Reasons

/// The name an edge is about: the used or called symbol, else the target block's symbol.
fn what(e: &Edge, ch: &Changes) -> String {
    match &e.why {
        Why::Uses(n) | Why::Calls(n) | Why::Tests(n) | Why::Runs(n) | Why::Follows(n) | Why::Drops(n) | Why::Styles(n) | Why::Key(n) => n.clone(),
        _ => ch.blocks[e.to].symbol.clone(),
    }
}

/// One sentence per block on why it is in its commit, or why it is left out.
fn reasons(
    ch: &Changes,
    edges: &[Edge],
    weak: &[Weak],
    place: &[Option<usize>],
    joined: &[Joined],
) -> Vec<String> {
    let blocks = &ch.blocks;
    let short = |i: usize| file_name(&blocks[i].path).to_string();
    (0..blocks.len())
        .map(|i| {
            let Some(here) = place[i] else {
                if blocks[i].import_for.as_ref().is_some_and(|t| !t.is_empty()) {
                    return "Imports for changes that are left uncommitted.".into();
                }
                let mut text = "No link to other changes found.".to_string();
                let grouped = |j: usize| j != i && place[j].is_some();
                let path = &blocks[i].path;
                let tested = is_test(path).then(|| tested_stem(path));
                if let Some(j) = (0..blocks.len()).find(|&j| grouped(j) && blocks[j].file == blocks[i].file) {
                    text.push_str(&format!(" Same file as {}.", blocks[j].symbol));
                } else if let Some(j) = (0..blocks.len()).find(|&j| {
                    grouped(j)
                        && tested
                            .as_deref()
                            .is_some_and(|t| symbols::stem(&blocks[j].path).eq_ignore_ascii_case(t))
                }) {
                    text.push_str(&format!(" Its name matches {}.", short(j)));
                } else if let Some(j) =
                    (0..blocks.len()).find(|&j| grouped(j) && dir_of(&blocks[j].path) == dir_of(path))
                {
                    text.push_str(&format!(" Same folder as {}.", short(j)));
                }
                return text;
            };
            match joined[i] {
                Joined::Lone => return "Only change in its folder.".into(),
                Joined::ByFile => {
                    return "No link found; every other change in this file is in this commit.".into();
                }
                Joined::Near => {
                    return "No link found; the change nearest to it in this file is in this commit.".into();
                }
                Joined::Weak(w) => {
                    let other = file_name(&ch.files[weak[w].to].path);
                    return match weak[w].hint {
                        Hint::Named => format!("No link found; its name matches {other}."),
                        Hint::Before(both, all) => format!(
                            "No link found; {both} of the last {all} commits that changed this file changed {other} too."
                        ),
                    };
                }
                Joined::Link => {}
            }
            let mut mine: Vec<&Edge> = edges
                .iter()
                .filter(|e| {
                    (e.from == i && place[e.to] == Some(here)) || (e.to == i && place[e.from] == Some(here))
                })
                .collect();
            // A commit of its own after the commits it uses.
            if mine.is_empty() {
                let mut seen: Vec<Option<usize>> = Vec::new();
                let mut parts: Vec<String> = Vec::new();
                for e in edges
                    .iter()
                    .filter(|e| e.from == i && e.why.directed() && place[e.to] != Some(here))
                {
                    if seen.contains(&place[e.to]) {
                        continue;
                    }
                    seen.push(place[e.to]);
                    parts.push(format!("{} ({})", what(e, ch), short(e.to)));
                }
                if parts.len() > 1 {
                    parts.truncate(3);
                    return format!("Uses {}, which are committed before it.", and_list(&parts));
                }
                mine = edges.iter().filter(|e| e.from == i || e.to == i).collect();
            }
            if mine.is_empty() {
                return match blocks[i].kind {
                    Kind::Format => "Formatting only.".into(),
                    Kind::Comment => "Comments only.".into(),
                    Kind::Docs => "Documentation.".into(),
                    _ => String::new(),
                };
            }
            mine.sort_by_key(|e| (matches!(e.why, Why::Kind(_)), e.to == i));
            let e = mine[0];
            let other = if e.from == i { e.to } else { e.from };
            let op = short(other);
            match (&e.why, e.from == i) {
                (Why::Uses(n), true) => format!("Uses {n} from {op}."),
                (Why::Uses(n), false) => format!("Adds {n}, used in {op}."),
                (Why::Calls(n), true) => format!("Updates calls to {n}."),
                (Why::Calls(n), false) => format!("Changes {n}, called in {op}."),
                (Why::Tests(n), true) => format!("Tests {n}."),
                (Why::Tests(_), false) => format!("Tested in {op}."),
                (Why::Runs(n), true) => format!("Runs {n} in {op}, by its coverage."),
                (Why::Runs(n), false) => format!("Changes {n}, which {op} runs."),
                (Why::Follows(n), true) => format!("Uses {n}, which changes in {op}."),
                (Why::Follows(n), false) => format!("Changes {n}, used in {op}."),
                (Why::Drops(n), true) => format!("Removes {n}, no longer used in {op}."),
                (Why::Drops(n), false) => format!("No longer uses {n}, removed from {op}."),
                (Why::Styles(n), true) => format!("Has the class {n}, styled in {op}."),
                (Why::Styles(n), false) => format!("Styles {n}, used in {op}."),
                (Why::Key(n), true) => format!("Reads {n} from {op}."),
                (Why::Key(n), false) => format!("Holds {n}, read in {op}."),
                (Why::ImportsFor, true) => format!("Imports for {}.", blocks[other].symbol),
                (Why::ImportsFor, false) => "Its imports come with it.".into(),
                (Why::Rename(r, a), _) => format!("Same rename: {r} to {a}."),
                (Why::Path(n), true) => format!("Imports {n} from its new place."),
                (Why::Path(n), false) => format!("Moves {n}, imported in {op}."),
                (Why::Moved, true) => format!("Moved to {op}."),
                (Why::Moved, false) => format!("Moved from {op}."),
                (Why::Lockfile, _) => "Manifest and lock file change together.".into(),
                (Why::Kind(Kind::Format), _) => "Formatting only.".into(),
                (Why::Kind(Kind::Comment), _) => "Comments only.".into(),
                (Why::Kind(_), _) => "Documentation.".into(),
            }
        })
        .collect()
}

/// Names each block uses that other blocks define, where it can reach them (for the order
/// check on the review sheet).
pub fn name_uses(ch: &Changes) -> Vec<BTreeMap<String, Vec<usize>>> {
    let mut defined: HashMap<&str, Vec<usize>> = HashMap::new();
    for (i, b) in ch.blocks.iter().enumerate() {
        for d in &b.defines {
            defined.entry(d.as_str()).or_default().push(i);
        }
    }
    ch.blocks
        .iter()
        .enumerate()
        .map(|(i, b)| {
            let mut out: BTreeMap<String, Vec<usize>> = BTreeMap::new();
            if !matches!(b.kind, Kind::Code | Kind::Test | Kind::Config) {
                return out;
            }
            for n in &b.plus {
                let by: Vec<usize> = defined
                    .get(n.as_str())
                    .into_iter()
                    .flatten()
                    .copied()
                    .filter(|&j| {
                        let d = &ch.blocks[j];
                        j != i && refers(ch, b, d, n, d.touched.public.contains(n))
                    })
                    .collect();
                if !by.is_empty() {
                    out.insert(n.clone(), by);
                }
            }
            out
        })
        .collect()
}
