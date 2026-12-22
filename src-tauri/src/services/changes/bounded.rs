//! Diffs a window can show at once (M44): a long diff comes as its first part with how much is left,
//! and "Show more" asks for a longer part; a large new file is only diffed when asked.
//!
//! What is cut keeps its place: hunks and lines are left out at the end only, and a hunk keeps the
//! id of the whole hunk. So lines picked in the part shown are the same lines in the whole diff,
//! which is what staging reads (see [`Selection`](super::Selection)).

use std::io::Read;

use super::{CommitFileDiff, FileDiff, Section};
use crate::core::repo_ctx::RepoCtx;

/// Lines of a section shown at first.
const FIRST: usize = 500;
/// Up to this many more lines are shown with them, rather than asked for.
const SLACK: usize = 100;
/// Characters of a line that are shown (a minified file has all of it on one).
const LINE: usize = 2000;
/// New files larger than this are only read when asked, in bytes.
const BIG_NEW_FILE: u64 = 1024 * 1024;
/// Git looks this far into a file for a zero byte, which makes it binary.
const SNIFFED: u64 = 8000;

/// Whether a file starts like a binary one, as git decides it. Reads only the start.
pub fn is_binary(path: &std::path::Path) -> std::io::Result<bool> {
    let mut start = Vec::new();
    std::fs::File::open(path)?.take(SNIFFED).read_to_end(&mut start)?;
    Ok(start.contains(&0))
}

/// The first part of [`file_diff`](super::file_diff): about `lines` lines of each section. A large
/// new file is not read without `big`; the answer has its size in `ask_first`.
pub fn file_diff(
    ctx: &RepoCtx,
    path: &str,
    untracked: bool,
    lines: Option<usize>,
    big: bool,
) -> Result<FileDiff, String> {
    let file = ctx.path().join(path);
    let size = std::fs::metadata(&file).map_or(0, |m| m.len());
    if untracked && !big && size > BIG_NEW_FILE && !is_binary(&file).unwrap_or(false) {
        return Ok(FileDiff {
            path: path.to_string(),
            staged: Section::default(),
            unstaged: Section::default(),
            untracked,
            ask_first: Some(size),
            line_staging: false,
        });
    }
    let mut diff = super::file_diff(ctx, path, untracked)?;
    cut(&mut diff.staged, lines.unwrap_or(FIRST));
    cut(&mut diff.unstaged, lines.unwrap_or(FIRST));
    Ok(diff)
}

/// The first part of [`commit_file_diff`](super::commit_file_diff): about `lines` lines.
pub fn commit_file_diff(
    ctx: &RepoCtx,
    hash: &str,
    path: &str,
    old_path: Option<&str>,
    lines: Option<usize>,
) -> Result<CommitFileDiff, String> {
    let mut diff = super::commit_file_diff(ctx, hash, path, old_path)?;
    cut(&mut diff.section, lines.unwrap_or(FIRST));
    Ok(diff)
}

/// Keep the first `lines` lines and the start of very long ones, and say how much is left out.
fn cut(section: &mut Section, lines: usize) {
    let total: usize = section.hunks.iter().map(|h| h.lines.len()).sum();
    let limit = if total <= lines + SLACK { total } else { lines };
    let mut kept = 0;
    for hunk in &mut section.hunks {
        hunk.lines.truncate(limit - kept);
        kept += hunk.lines.len();
        for line in &mut hunk.lines {
            if let Some((at, _)) = line.text.char_indices().nth(LINE) {
                line.cut = line.text[at..].chars().count();
                line.text.truncate(at);
            }
        }
    }
    section.hunks.retain(|h| !h.lines.is_empty());
    section.more_lines = total - kept;
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::services::changes::parse_diff;

    /// Hunks of `sizes` added lines.
    fn section(sizes: &[usize]) -> Section {
        let hunk = |n: &usize| format!("@@ -0,0 +1,{n} @@\n{}", "+x\n".repeat(*n));
        parse_diff(&sizes.iter().map(hunk).collect::<String>())
    }

    fn sizes(s: &Section) -> Vec<usize> {
        s.hunks.iter().map(|h| h.lines.len()).collect()
    }

    #[test]
    fn a_long_diff_keeps_its_first_lines_and_the_ids_of_its_hunks() {
        let mut s = section(&[600, 900, 10]);
        let id = s.hunks[1].id.clone();
        cut(&mut s, 1000);
        assert_eq!((sizes(&s), s.more_lines), (vec![600, 400], 510));
        assert_eq!(s.hunks[1].id, id);
        assert_eq!(s.hunks[1].new_count, 900);
    }

    #[test]
    fn a_few_lines_too_many_are_shown() {
        let mut s = section(&[1000, 100]);
        cut(&mut s, 1000);
        assert_eq!((sizes(&s), s.more_lines), (vec![1000, 100], 0));
    }

    #[test]
    fn very_long_lines_show_their_start() {
        let mut s = parse_diff(&format!("@@ -0,0 +1,2 @@\n+{}\n+short\n", "é".repeat(LINE + 7)));
        cut(&mut s, 1000);
        let lines = &s.hunks[0].lines;
        assert_eq!((lines[0].text.chars().count(), lines[0].cut), (LINE, 7));
        assert_eq!((lines[1].text.as_str(), lines[1].cut), ("short", 0));
    }
}
