//! Weak links between changed files: the ones that changed together before, and tests named after
//! what they test. They only place a block that has no link of its own; they never join two commits.
//!
//! The history is read by name only (no contents, so a partial clone has all of it), at most
//! [`COMMITS`] commits back, and kept per repository. When the branch has moved on, only the new
//! commits are read.

use std::collections::HashMap;
use std::path::PathBuf;
use std::sync::{Arc, Mutex};

use super::units::Changes;
use crate::core::repo_ctx::RepoCtx;
use crate::services::changes::reading::{EMPTY_TREE, is_test, tested_stem};
use crate::services::changes::symbols;

/// Commits read back from the checked-out one.
const COMMITS: usize = 1000;
/// Commits that change more files than this say little about any two of them.
const MAX_FILES: usize = 30;
/// A pair of files counts from this many commits that changed both.
const TIMES: usize = 3;
/// Changed files beyond this many are not compared.
const MAX_CHANGED: usize = 400;

/// Which commits changed each file, for the last commits of a branch.
#[derive(Default, Debug, Clone)]
pub struct Together {
    /// The commit it was read from.
    tip: String,
    /// Commits read so far; the next one gets this number.
    count: u32,
    /// The numbers of the commits that changed each path, ascending.
    of: HashMap<String, Vec<u32>>,
}

/// The histories read in this run, by repository folder.
#[derive(Default)]
struct Known(Mutex<HashMap<PathBuf, Arc<Together>>>);

impl Together {
    /// Add the commits of a [`log`].
    fn add(&mut self, log: &str) {
        for commit in log.split('\u{1}').rev() {
            let paths: Vec<&str> = commit.split(['\0', '\n']).skip(1).filter(|p| !p.is_empty()).collect();
            if (1..=MAX_FILES).contains(&paths.len()) {
                for p in paths {
                    self.of.entry(p.to_string()).or_default().push(self.count);
                }
                self.count += 1;
            }
        }
    }

    /// From a [`log`] of a longer history: the last commits up to `tip` only.
    pub(super) fn before(log: &str, tip: &str) -> Together {
        let mut out = Together::default();
        let from = log.find(&format!("\u{1}{tip}")).unwrap_or(log.len());
        let rest = &log[from..];
        let end = rest.match_indices('\u{1}').nth(COMMITS).map_or(rest.len(), |(i, _)| i);
        out.add(&rest[..end]);
        out
    }

    /// How many of the commits that changed `a` changed `b` too, and how many changed `a`.
    fn times(&self, a: &str, b: &str) -> (usize, usize) {
        let (Some(a), Some(b)) = (self.of.get(a), self.of.get(b)) else {
            return (0, 0);
        };
        (a.iter().filter(|c| b.binary_search(c).is_ok()).count(), a.len())
    }
}

/// The names of the files the last `count` commits up to `tip` changed, without those up to
/// `since`: newest first, each after `\x01` and its hash.
pub(super) fn log(ctx: &RepoCtx, tip: &str, since: Option<&str>, count: usize) -> Result<String, String> {
    let count = count.min(i32::MAX as usize).to_string();
    let since = since.map(|s| format!("^{s}"));
    let mut args = vec!["log", "--no-merges", "--no-renames", "--name-only", "-z", "--format=%x01%H", "-n", &count, tip];
    args.extend(since.as_deref());
    args.push("--");
    ctx.run(&args)
}

/// The files that changed together up to `tip`; empty when the history cannot be read.
pub fn load(ctx: &RepoCtx, tip: &str) -> Arc<Together> {
    if tip == EMPTY_TREE {
        return Arc::default();
    }
    let all = ctx.shared::<Known>();
    let known = all.0.lock().unwrap_or_else(|e| e.into_inner()).get(ctx.path()).cloned();
    if let Some(k) = known.as_ref().filter(|k| k.tip == tip) {
        return k.clone();
    }
    // Only the new commits when the branch moved on; everything after a rewrite or a switch, and
    // once twice as many as wanted have gathered.
    let base = known.filter(|k| {
        (k.count as usize) < 2 * COMMITS && ctx.is_ancestor(&k.tip, tip).unwrap_or(false)
    });
    let Ok(names) = log(ctx, tip, base.as_ref().map(|k| k.tip.as_str()), COMMITS) else {
        return Arc::default();
    };
    let mut read = base.as_deref().cloned().unwrap_or_default();
    read.add(&names);
    read.tip = tip.to_string();
    let read = Arc::new(read);
    all.0.lock().unwrap_or_else(|e| e.into_inner()).insert(ctx.path().to_path_buf(), read.clone());
    read
}

/// Why a file may belong with another.
#[derive(Debug, Clone, PartialEq)]
pub enum Hint {
    /// It is a test named after the other, or the other way round.
    Named,
    /// So many of the commits that changed it changed the other too, of so many.
    Before(usize, usize),
}

/// A weak link from one changed file to another.
#[derive(Debug, Clone)]
pub struct Weak {
    /// Index of the file.
    pub from: usize,
    /// Index of the file it may belong with.
    pub to: usize,
    /// How strong it is, 0 to 1.
    pub strength: f64,
    /// Why.
    pub hint: Hint,
}

/// The weak links between the changed files, strongest first.
pub fn weak(ch: &Changes, history: &Together) -> Vec<Weak> {
    let mut out = Vec::new();
    if ch.files.len() > MAX_CHANGED {
        return out;
    }
    let about = |test: &str, code: &str| {
        is_test(test) && !is_test(code) && symbols::stem(code).eq_ignore_ascii_case(&tested_stem(test))
    };
    for (from, a) in ch.files.iter().enumerate() {
        for (to, b) in ch.files.iter().enumerate().filter(|&(to, _)| to != from) {
            if about(&a.path, &b.path) || about(&b.path, &a.path) {
                out.push(Weak { from, to, strength: 1.0, hint: Hint::Named });
                continue;
            }
            let (both, all) = history.times(&a.path, &b.path);
            // Two files that changed together three times out of three are less sure than nine
            // out of nine.
            let strength = both as f64 / (all + 1) as f64;
            if both >= TIMES && strength >= 0.5 {
                out.push(Weak { from, to, strength, hint: Hint::Before(both, all) });
            }
        }
    }
    out.sort_by(|a, b| b.strength.total_cmp(&a.strength).then((a.from, a.to).cmp(&(b.from, b.to))));
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn commits_are_counted_per_file_and_large_ones_left_out() {
        let mut t = Together::default();
        let many: String = (0..=MAX_FILES).map(|i| format!("f{i}\0")).collect();
        t.add(&format!("\u{1}h\0a.ts\0b.ts\0\u{1}h\0a.ts\0\u{1}h\0{many}a.ts\0b.ts\0"));
        assert_eq!(t.times("a.ts", "b.ts"), (1, 2));
        assert_eq!(t.times("b.ts", "a.ts"), (1, 1));
        // Newer commits are added on top.
        t.add("\u{1}h\0a.ts\0b.ts\0");
        assert_eq!(t.times("a.ts", "b.ts"), (2, 3));
        assert_eq!(t.times("a.ts", "none"), (0, 0));
    }
}
