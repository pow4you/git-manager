//! Added and deleted line counts per file, from `git diff --numstat -z`.

use std::collections::HashMap;
use std::path::Path;

use serde::{Deserialize, Serialize};

/// Lines added and deleted in one file (or a sum over files).
#[derive(Serialize, Deserialize, Debug, Clone, Copy, Default, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
pub struct LineCount {
    /// Lines added.
    pub added: u32,
    /// Lines deleted.
    pub deleted: u32,
    /// Git reports no line counts for binary files.
    pub binary: bool,
    /// The count stopped at a limit (very large untracked files).
    pub capped: bool,
}

impl LineCount {
    /// The sum of two counts; binary or capped when either is.
    pub fn plus(self, other: LineCount) -> LineCount {
        LineCount {
            added: self.added + other.added,
            deleted: self.deleted + other.deleted,
            binary: self.binary || other.binary,
            capped: self.capped || other.capped,
        }
    }
}

/// Parses `--numstat -z` output into counts keyed by the (new) path.
///
/// Records are `added\tdeleted\tpath\0`; renames and copies leave the path empty and follow
/// with `old\0new\0`. Binary files show `-` for both counts.
pub fn parse(out: &str) -> HashMap<String, LineCount> {
    let mut map = HashMap::new();
    let mut parts = out.split('\0');
    while let Some(rec) = parts.next() {
        if rec.is_empty() {
            continue;
        }
        let mut f = rec.splitn(3, '\t');
        let (Some(a), Some(d), Some(rest)) = (f.next(), f.next(), f.next()) else {
            continue;
        };
        let path = if rest.is_empty() {
            let _old = parts.next();
            match parts.next() {
                Some(new) => new.to_string(),
                None => continue,
            }
        } else {
            rest.to_string()
        };
        let binary = a == "-" || d == "-";
        let count = LineCount {
            added: a.parse().unwrap_or(0),
            deleted: d.parse().unwrap_or(0),
            binary,
            capped: false,
        };
        map.entry(path)
            .and_modify(|c: &mut LineCount| *c = c.plus(count))
            .or_insert(count);
    }
    map
}

/// Lines of an untracked file, all counted as added. Stops at `cap` lines and skips files
/// larger than a few megabytes, marking the count as capped.
pub fn untracked(path: &Path, cap: u32) -> LineCount {
    const MAX_BYTES: u64 = 4 * 1024 * 1024;
    let capped = LineCount {
        added: cap,
        capped: true,
        ..LineCount::default()
    };
    match std::fs::metadata(path) {
        Ok(m) if m.is_dir() => return LineCount::default(),
        Ok(m) if m.len() > MAX_BYTES => return capped,
        Err(_) => return LineCount::default(),
        _ => {}
    }
    let Ok(bytes) = std::fs::read(path) else {
        return LineCount::default();
    };
    if bytes.iter().take(8000).any(|&b| b == 0) {
        return LineCount {
            binary: true,
            ..LineCount::default()
        };
    }
    let mut lines = bytes.iter().filter(|&&b| b == b'\n').count() as u32;
    if bytes.last().is_some_and(|&b| b != b'\n') {
        lines += 1;
    }
    if lines > cap {
        return capped;
    }
    LineCount {
        added: lines,
        ..LineCount::default()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parses_plain_renamed_and_binary_records() {
        let out = "3\t1\tsrc/a.ts\0-\t-\timg.png\x000\t0\t\0old/b.ts\0new/b.ts\0";
        let m = parse(out);
        assert_eq!(
            m["src/a.ts"],
            LineCount {
                added: 3,
                deleted: 1,
                ..LineCount::default()
            }
        );
        assert!(m["img.png"].binary);
        assert_eq!(m["new/b.ts"], LineCount::default());
        assert!(!m.contains_key("old/b.ts"));
    }

    #[test]
    fn counts_untracked_lines() {
        let dir = std::env::temp_dir().join(format!("gm-numstat-{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        std::fs::write(dir.join("a.txt"), "1\n2\n3").unwrap();
        std::fs::write(dir.join("b.bin"), [0u8, 1, 2]).unwrap();
        std::fs::write(dir.join("c.txt"), "x\n".repeat(20)).unwrap();
        assert_eq!(untracked(&dir.join("a.txt"), 100).added, 3);
        assert!(untracked(&dir.join("b.bin"), 100).binary);
        let c = untracked(&dir.join("c.txt"), 10);
        assert_eq!((c.added, c.capped), (10, true));
        let _ = std::fs::remove_dir_all(&dir);
    }
}
