//! Messages for planned commits: dependency updates, moves, renames, "Add X and use it in Y",
//! formatting and comments, and otherwise the file-by-file templates of `suggest`.

use std::collections::{BTreeMap, BTreeSet};

use super::units::{Block, Changes, Kind, is_manifest, last_part};
use crate::services::changes::suggest::{self, FileSummary, Status, Suggestion, Touched, and_list, file_name, topic};

/// The longest summary line a suggestion uses.
const SUMMARY_MAX: usize = 72;
/// Lines listed in a commit's description.
const DESCRIBE_MAX: usize = 25;


/// `s` when it fits in a summary line.
fn fits(s: String) -> Option<String> {
    (s.len() <= SUMMARY_MAX).then_some(s)
}

/// The files of some paths by name (`a.ts, b.ts and c.ts`), or a count past three.
fn files_phrase(paths: &[&str]) -> String {
    let names: Vec<String> = dedup(paths.iter().map(|p| file_name(p).to_string()));
    if names.len() > 3 {
        format!("{} files", names.len())
    } else {
        and_list(&names)
    }
}

/// Items in first-seen order without repeats.
fn dedup(items: impl Iterator<Item = String>) -> Vec<String> {
    let mut out: Vec<String> = Vec::new();
    for i in items {
        if !out.contains(&i) {
            out.push(i);
        }
    }
    out
}

/// A version without range operators or a `v` prefix (`^3.5` → `3.5`).
fn clean_version(v: &str) -> &str {
    v.trim_start_matches(['^', '~', '=', '>', '<', ' ', 'v'])
}

/// `"vue": "^3.5.13"` or `vue = "3.5"` or `vue = { version = "3.5" }`.
fn dependency_line(text: &str) -> Option<(String, String)> {
    let t = text.trim().trim_end_matches(',');
    let looks_like_version = |v: &str| {
        v.chars()
            .next()
            .is_some_and(|c| c.is_ascii_digit() || "^~=<>*".contains(c))
            || v.starts_with("workspace:")
    };
    if let Some(rest) = t.strip_prefix('"') {
        let (name, rest) = rest.split_once('"')?;
        let v = rest.trim_start().strip_prefix(':')?.trim();
        let v = v.strip_prefix('"')?.split('"').next()?;
        return looks_like_version(v).then(|| (name.to_string(), v.to_string()));
    }
    let (name, rest) = t.split_once('=')?;
    let name = name.trim();
    if name.is_empty() || name.contains(' ') || name.starts_with('[') {
        return None;
    }
    let rest = rest.trim();
    let v = if let Some(inner) = rest.strip_prefix('{') {
        let at = inner.find("version")?;
        inner[at..].split('"').nth(1)?
    } else {
        rest.strip_prefix('"')?.split('"').next()?
    };
    looks_like_version(v).then(|| (name.to_string(), v.to_string()))
}

/// `Bump vue to 3.5` style summaries when the blocks are dependency changes in manifests.
fn dependency_summary(ch: &Changes, blocks: &[&Block]) -> Option<String> {
    let mut plus: BTreeMap<String, String> = BTreeMap::new();
    let mut minus: BTreeMap<String, String> = BTreeMap::new();
    for b in blocks.iter().filter(|b| is_manifest(&b.path)) {
        for &a in &b.atoms {
            let atom = &ch.atoms[a];
            if let Some((n, v)) = dependency_line(&atom.text) {
                if atom.removal {
                    minus.insert(n, v);
                } else {
                    plus.insert(n, v);
                }
            }
        }
    }
    let mut updated: Vec<(String, String)> = Vec::new();
    let mut added: Vec<String> = Vec::new();
    for (n, v) in &plus {
        match minus.get(n) {
            Some(old) if old != v => updated.push((n.clone(), clean_version(v).to_string())),
            Some(_) => {}
            None => added.push(n.clone()),
        }
    }
    let removed: Vec<String> = minus
        .keys()
        .filter(|n| !plus.contains_key(*n))
        .cloned()
        .collect();
    let total = updated.len() + added.len() + removed.len();
    let names: Vec<String> = updated
        .iter()
        .map(|(n, _)| n.clone())
        .chain(added.iter().cloned())
        .chain(removed.iter().cloned())
        .collect();
    let s = match (updated.as_slice(), added.as_slice(), removed.as_slice()) {
        (_, _, _) if total == 0 => return None,
        ([(n, v)], [], []) => format!("Update {n} to {v}"),
        ([], [n], []) => format!("Add dependency {n}"),
        ([], [], [n]) => format!("Remove dependency {n}"),
        (_, [], []) if total <= 3 => format!("Update {}", and_list(&names)),
        ([], _, []) if total <= 3 => format!("Add dependencies {}", and_list(&names)),
        ([], [], _) if total <= 3 => format!("Remove dependencies {}", and_list(&names)),
        _ if total <= 3 => format!("Update dependencies ({})", names.join(", ")),
        _ => format!("Update {total} dependencies"),
    };
    fits(s)
}

/// The message for a set of blocks.
pub fn message(ch: &Changes, members: &[usize]) -> Suggestion {
    let blocks: Vec<&Block> = members.iter().map(|&i| &ch.blocks[i]).collect();
    if blocks.is_empty() {
        return Suggestion {
            summary: String::new(),
            description: String::new(),
        };
    }
    let paths: Vec<&str> = blocks.iter().map(|b| b.path.as_str()).collect();
    let kinds: BTreeSet<Kind> = blocks.iter().map(|b| b.kind).collect();
    let only = |k: Kind| kinds.len() == 1 && kinds.contains(&k);
    let summary = if only(Kind::Format) {
        fits(format!("Format {}", files_phrase(&paths)))
    } else if only(Kind::Comment) {
        fits(format!("Update comments in {}", files_phrase(&paths)))
    } else if kinds.iter().all(|k| *k == Kind::Dependency) {
        dependency_summary(ch, &blocks)
    } else {
        None
    };
    let summary = summary
        .or_else(|| move_summary(&blocks))
        .or_else(|| rename_summary(&blocks))
        .or_else(|| definer_summary(&blocks));
    let summary = summary.unwrap_or_else(|| suggest::message(&file_summaries(ch, &blocks)).summary);
    let description = if blocks.len() == 1 {
        String::new()
    } else {
        let mut lines: Vec<String> = blocks
            .iter()
            .map(|b| {
                if b.file_block || b.symbol == b.label || b.label.contains(&b.symbol) {
                    format!("- {}: {}", b.path, b.label)
                } else {
                    format!("- {}, {}: {}", b.path, b.symbol, b.label)
                }
            })
            .collect();
        lines = dedup(lines.into_iter());
        if lines.len() > DESCRIBE_MAX {
            let more = lines.len() - DESCRIBE_MAX + 1;
            lines.truncate(DESCRIBE_MAX - 1);
            lines.push(format!("- and {more} more"));
        }
        lines.join("\n")
    };
    Suggestion {
        summary,
        description,
    }
}

/// "Move slugify to text.ts": definitions removed in some blocks and added in others.
fn move_summary(blocks: &[&Block]) -> Option<String> {
    let names = |list: &[(&'static str, String)]| -> BTreeSet<String> {
        list.iter().map(|(_, n)| last_part(n).to_string()).collect()
    };
    let gone: BTreeSet<String> = blocks
        .iter()
        .flat_map(|b| names(&b.touched.removed))
        .collect();
    let new: BTreeSet<String> = blocks
        .iter()
        .flat_map(|b| names(&b.touched.added))
        .collect();
    let moved: Vec<String> = gone.intersection(&new).cloned().collect();
    if moved.is_empty() {
        return None;
    }
    let part = |b: &Block| {
        names(&b.touched.removed)
            .iter()
            .chain(&names(&b.touched.added))
            .any(|n| moved.contains(n))
    };
    if !blocks.iter().all(|b| b.import_for.is_some() || part(b)) {
        return None;
    }
    let targets: Vec<String> = dedup(
        blocks
            .iter()
            .filter(|b| names(&b.touched.added).iter().any(|n| moved.contains(n)))
            .map(|b| file_name(&b.path).to_string()),
    );
    let mut shown = moved.clone();
    shown.truncate(2);
    let what = if moved.len() > 2 {
        format!("{} and {} more", shown.join(", "), moved.len() - 2)
    } else {
        and_list(&shown)
    };
    fits(format!("Move {what} to {}", and_list(&targets))).or_else(|| fits(format!("Move {what}")))
}

/// `Rename a to b` when most code blocks make the same rename.
fn rename_summary(blocks: &[&Block]) -> Option<String> {
    let code: Vec<&&Block> = blocks
        .iter()
        .filter(|b| matches!(b.kind, Kind::Code | Kind::Test) && b.import_for.is_none())
        .collect();
    let pairs: Vec<&(String, String)> = code.iter().filter_map(|b| b.rename.as_ref()).collect();
    let first = pairs.first()?;
    if pairs.len() < 2 || pairs.iter().any(|p| p != first) || pairs.len() * 2 < code.len() {
        return None;
    }
    let files = dedup(blocks.iter().map(|b| b.path.clone())).len();
    let base = format!("Rename {} to {}", first.0, first.1);
    fits(if files > 1 {
        format!("{base} ({files} files)")
    } else {
        base
    })
}

/// Whether block `user` uses the name `n` that block `def` adds.
fn uses_from(user: &Block, def: &Block, n: &str) -> bool {
    user.plus.contains(n) && suggest::reaches(&user.path, &def.path, def.touched.public.contains(n))
}

/// "Add highlightMatch and use it in search and results": one block adds names that the
/// others use.
fn definer_summary(blocks: &[&Block]) -> Option<String> {
    let defining: Vec<(usize, Vec<String>)> = blocks
        .iter()
        .enumerate()
        .filter_map(|(i, d)| {
            let used: Vec<String> = d
                .defines
                .iter()
                .filter(|n| {
                    blocks
                        .iter()
                        .enumerate()
                        .any(|(j, u)| j != i && uses_from(u, d, n))
                })
                .cloned()
                .collect();
            (!used.is_empty()).then_some((i, used))
        })
        .collect();
    let [(d, names)] = defining.as_slice() else {
        return None;
    };
    let users: Vec<String> = dedup(
        blocks
            .iter()
            .enumerate()
            .filter(|(j, u)| *j != *d && names.iter().any(|n| uses_from(u, blocks[*d], n)))
            .map(|(_, u)| topic(&u.path)),
    );
    let mut names = names.clone();
    names.truncate(2);
    let what = and_list(&names);
    let it = if names.len() == 1 { "it" } else { "them" };
    fits(format!("Add {what} and use {it} in {}", and_list(&users)))
        .or_else(|| fits(format!("Add {what} and use {it} in {} files", users.len())))
}

/// What happened to each file of the blocks (added, removed, changed), in order.
fn file_summaries(ch: &Changes, blocks: &[&Block]) -> Vec<FileSummary> {
    let mut by_file: Vec<(usize, Touched, bool)> = Vec::new();
    for b in blocks {
        match by_file.iter_mut().find(|(f, _, _)| *f == b.file) {
            Some((_, t, whole)) => {
                t.merge(&b.touched);
                *whole |= b.file_block;
            }
            None => by_file.push((b.file, b.touched.clone(), b.file_block)),
        }
    }
    by_file.sort_by_key(|(f, _, _)| *f);
    by_file
        .into_iter()
        .map(|(f, touched, whole)| {
            let file = &ch.files[f];
            FileSummary {
                path: file.path.clone(),
                old_path: file.old_path.clone(),
                status: if whole { file.status } else { Status::Modified },
                touched,
            }
        })
        .collect()
}
#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn dependency_lines_from_json_and_toml() {
        assert_eq!(
            dependency_line(r#"    "vue": "^3.5.13","#),
            Some(("vue".into(), "^3.5.13".into()))
        );
        assert_eq!(dependency_line(r#"  "name": "card","#), None);
        assert_eq!(
            dependency_line(r#"serde = { version = "1.0", features = ["derive"] }"#),
            Some(("serde".into(), "1.0".into()))
        );
        assert_eq!(
            dependency_line(r#"notify-rust = "4.19.0""#),
            Some(("notify-rust".into(), "4.19.0".into()))
        );
    }
}
