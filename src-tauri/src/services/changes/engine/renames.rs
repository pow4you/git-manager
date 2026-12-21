//! Renamed files among the changes. The changes are read without renames: a renamed file is a
//! deleted and a new one, so each can go to a commit of its own. The messages want to say
//! "renamed", so this pairs them up again, by the rule git uses: at least half of the larger file
//! is the same.

use std::collections::{HashMap, HashSet};

use super::units;
use crate::core::repo_ctx::RepoCtx;
use crate::services::changes::reading::{self, FileChange, Status};

/// How much of the larger file must be the same.
const ALIKE: f64 = 0.5;
/// With more pairs of a deleted and a new file than this, only identical files are paired.
const MAX_PAIRS: usize = 10_000;

/// A deleted and a new file that are one renamed file.
#[derive(Debug, Clone)]
pub struct Rename {
    /// Index of the deleted file.
    pub from: usize,
    /// Index of the new file.
    pub to: usize,
    /// The two as one change.
    pub change: FileChange,
}

/// The lines of a text, each with how often it occurs.
fn lines(text: &str) -> HashMap<&str, usize> {
    let mut out = HashMap::new();
    for l in text.split_inclusive('\n') {
        *out.entry(l).or_default() += 1;
    }
    out
}

/// How much of the larger text the two have in common, 0 to 1.
fn likeness(a: &HashMap<&str, usize>, b: &HashMap<&str, usize>, larger: usize) -> f64 {
    let same: usize = a
        .iter()
        .filter_map(|(l, n)| b.get(l).map(|m| l.len() * n.min(m)))
        .sum();
    same as f64 / larger.max(1) as f64
}

/// The renamed files of the changes since `head`; `staged` tells where the new ones are read.
pub fn find(ctx: &RepoCtx, files: &[FileChange], head: &str, staged: bool) -> Vec<Rename> {
    let with = |s: Status| -> Vec<usize> { (0..files.len()).filter(|&i| files[i].status == s).collect() };
    let (gone, new) = (with(Status::Deleted), with(Status::Added));
    if gone.is_empty() || new.is_empty() {
        return Vec::new();
    }
    // Files without text are only paired when they are identical.
    let blank = |list: &[usize]| -> Vec<usize> { list.iter().copied().filter(|&i| files[i].whole).collect() };
    let (gone_blank, new_blank) = (blank(&gone), blank(&new));
    let mut bytes: HashMap<usize, Vec<u8>> = HashMap::new();
    if !gone_blank.is_empty() && !new_blank.is_empty() {
        let mut read = |list: &[usize], rev: &str| {
            let specs: Vec<String> = list.iter().map(|&i| format!("{rev}:{}", files[i].path)).collect();
            let found = reading::blobs(ctx, &specs).unwrap_or_default();
            bytes.extend(list.iter().zip(found).filter_map(|(&i, b)| Some((i, b?))));
        };
        read(&gone_blank, head);
        if staged {
            read(&new_blank, "");
        } else {
            bytes.extend(new_blank.iter().filter_map(|&i| {
                Some((i, std::fs::read(ctx.path().join(&files[i].path)).ok()?))
            }));
        }
    }

    let gone_lines: Vec<_> = gone.iter().map(|&i| lines(&files[i].old_text)).collect();
    let new_lines: Vec<_> = new.iter().map(|&i| lines(&files[i].new_text)).collect();
    let few = gone.len() * new.len() <= MAX_PAIRS;
    let mut pairs: Vec<(f64, bool, usize, usize)> = Vec::new();
    for (g, &from) in gone.iter().enumerate() {
        for (n, &to) in new.iter().enumerate() {
            let (a, b) = (&files[from], &files[to]);
            let score = if a.whole || b.whole {
                let same = bytes.get(&from).is_some_and(|x| !x.is_empty() && bytes.get(&to) == Some(x));
                f64::from(u8::from(same))
            } else if a.old_text == b.new_text {
                1.0
            } else {
                let (x, y) = (a.old_text.len(), b.new_text.len());
                // The smaller one cannot have more in common than its own size.
                if !few || (x.min(y) as f64) < ALIKE * x.max(y) as f64 {
                    continue;
                }
                likeness(&gone_lines[g], &new_lines[n], x.max(y))
            };
            if score >= ALIKE {
                let same_name = reading::file_name(&a.path) == reading::file_name(&b.path);
                pairs.push((score, same_name, from, to));
            }
        }
    }
    // The most alike first, then the same file name, then the order of the files.
    pairs.sort_by(|a, b| b.0.total_cmp(&a.0).then(b.1.cmp(&a.1)).then((a.2, a.3).cmp(&(b.2, b.3))));
    let mut used: HashSet<usize> = HashSet::new();
    let mut out: Vec<Rename> = Vec::new();
    for (_, _, from, to) in pairs {
        if used.contains(&from) || used.contains(&to) {
            continue;
        }
        used.extend([from, to]);
        let (a, b) = (&files[from], &files[to]);
        out.push(Rename {
            from,
            to,
            change: FileChange {
                path: b.path.clone(),
                old_path: Some(a.path.clone()),
                status: Status::Renamed,
                whole: a.whole || b.whole,
                hunks: units::hunks_between(&a.old_text, &b.new_text),
                old_text: a.old_text.clone(),
                new_text: b.new_text.clone(),
            },
        });
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn half_of_the_larger_text_makes_a_rename() {
        let like = |a: &str, b: &str| likeness(&lines(a), &lines(b), a.len().max(b.len()));
        assert_eq!(like("one\ntwo\n", "one\ntwo\n"), 1.0);
        assert_eq!(like("one\ntwo\n", "one\nsix\n"), 0.5);
        assert!(like("one\ntwo\n", "one\nsix\nten\n") < ALIKE);
        // A line counts as often as both have it.
        assert_eq!(like("x\nx\nx\nx\n", "x\ny\ny\ny\n"), 0.25);
    }
}
