//! Recorded conflict resolutions (M49): `git rerere`. Every git command of the app runs with it on
//! (`core/git.rs`), without touching anyone's config: git remembers how a conflict was resolved and
//! writes the same resolution into the file the next time the same conflict comes up. The file
//! stays in conflict for git until it is ticked, so nothing goes on without being looked at.
//!
//! git keeps a folder per conflict in `rr-cache`, named by its two sides: `preimage` is the file
//! with the conflict, `postimage` the resolved one and `thisimage` the conflict it was last used
//! for (`preimage.1` and so on for the same two sides in another file). It does not keep which file
//! that was, nor tell which files it has just resolved. The names are noted here
//! ([`note_names`]); the files are found by making the conflict of the step again in memory
//! ([`resolved`]) and looking for it among the `thisimage`s.

use std::collections::{BTreeMap, BTreeSet, HashMap, HashSet};
use std::fs;
use std::path::PathBuf;

use serde::{Deserialize, Serialize};
use similar::TextDiff;

use crate::core::repo_ctx::RepoCtx;
use crate::core::repo_state::{git_path, kind_in_progress, read_json, write_json};
use crate::services::rewrite::reshape::{self, OperationState};
use crate::services::undo::timeline;

/// Lines of a recording that are sent for display.
const MAX_LINES: usize = 200;

/// A file of the step in progress that was resolved from a recording.
#[derive(Serialize, Deserialize, Debug, Clone, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct Resolved {
    /// The file.
    pub path: String,
    /// When the conflict was recorded, unix seconds.
    pub recorded: i64,
    /// The file was changed after git resolved it.
    pub edited: bool,
}

/// A recorded resolution.
#[derive(Serialize, Debug, Clone, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct Recording {
    /// Its name for [`forget`]: the conflict's id, with a number after a dot for a second file.
    pub id: String,
    /// The file it was recorded in, when the app was there.
    pub path: Option<String>,
    /// When, unix seconds.
    pub recorded: i64,
    /// From the conflict (`-`) to its resolution (`+`), as the lines of a diff.
    pub diff: Vec<String>,
    /// Lines left out of `diff`.
    pub more: usize,
}

/// The folder git keeps the recordings in, which linked worktrees share.
fn folder(ctx: &RepoCtx) -> Result<PathBuf, String> {
    let dir = ctx.run(&["rev-parse", "--path-format=absolute", "--git-common-dir"])?;
    Ok(PathBuf::from(dir.trim()).join("rr-cache"))
}

/// The file with the names of the files recordings were made in, by id.
fn names_file(ctx: &RepoCtx) -> Result<PathBuf, String> {
    Ok(folder(ctx)?.with_file_name("git-manager").join("recordings.json"))
}

fn names(ctx: &RepoCtx) -> BTreeMap<String, String> {
    names_file(ctx).ok().and_then(|f| read_json(&f)).unwrap_or_default()
}

/// The conflicts git waits for a resolution of: the file by id.
fn waiting(ctx: &RepoCtx) -> BTreeMap<String, String> {
    let list = git_path(ctx, "MERGE_RR").ok().and_then(|f| fs::read(f).ok()).unwrap_or_default();
    String::from_utf8_lossy(&list)
        .split('\0')
        .filter_map(|l| l.split_once('\t').map(|(id, path)| (id.to_string(), path.to_string())))
        .collect()
}

/// Note which files the conflicts of the step in progress are in, for the list.
fn note_names(ctx: &RepoCtx, waiting: &BTreeMap<String, String>) {
    let mut all = names(ctx);
    if waiting.iter().all(|(id, path)| all.get(id) == Some(path)) {
        return;
    }
    all.extend(waiting.clone());
    if let Ok(file) = names_file(ctx) {
        let _ = file.parent().map(fs::create_dir_all);
        let _ = write_json(&file, &all);
    }
}

/// One conflict as git records it: a file of a folder in `rr-cache`, by what it is.
struct Kept {
    id: String,
    dir: PathBuf,
    /// `.1` and so on for another file with the same two sides, else empty.
    variant: String,
}

impl Kept {
    fn file(&self, what: &str) -> PathBuf {
        self.dir.join(format!("{what}{}", self.variant))
    }

    /// The text of one of its files, with plain line ends.
    fn text(&self, what: &str) -> Option<String> {
        let bytes = fs::read(self.file(what)).ok()?;
        Some(String::from_utf8_lossy(&bytes).replace("\r\n", "\n"))
    }

    /// When the conflict was recorded: git writes the `preimage` once.
    fn recorded(&self) -> i64 {
        let made = fs::metadata(self.file("preimage")).and_then(|m| m.modified()).ok();
        made.and_then(|t| t.duration_since(std::time::UNIX_EPOCH).ok()).map_or(0, |d| d.as_secs() as i64)
    }
}

/// Every conflict that has a resolution.
fn kept(ctx: &RepoCtx) -> Vec<Kept> {
    let Ok(folders) = folder(ctx).and_then(|f| fs::read_dir(f).map_err(|e| e.to_string())) else {
        return Vec::new();
    };
    let mut out = Vec::new();
    for dir in folders.flatten().map(|d| d.path()) {
        let Some(name) = dir.file_name().map(|n| n.to_string_lossy().into_owned()) else { continue };
        for file in fs::read_dir(&dir).into_iter().flatten().flatten() {
            if let Some(variant) = file.file_name().to_string_lossy().strip_prefix("postimage") {
                out.push(Kept { id: format!("{name}{variant}"), dir: dir.clone(), variant: variant.to_string() });
            }
        }
    }
    out
}

/// A file with conflicts as git records it: without the names of the two sides and the version
/// they came from, and with the two in alphabetical order. None when it has no conflict.
fn recorded_form(text: &str) -> Option<String> {
    let marker = |l: &str, c: char| {
        let l = l.trim_end_matches('\n');
        l.len() >= 7 && l.chars().take(7).all(|x| x == c) && l[7..].chars().next().is_none_or(|x| x == ' ')
    };
    enum At {
        Outside,
        Ours,
        Base,
        Theirs,
    }
    let (mut at, mut found) = (At::Outside, false);
    let (mut out, mut ours, mut theirs) = (String::new(), String::new(), String::new());
    for l in text.split_inclusive('\n') {
        match at {
            At::Outside if marker(l, '<') => (at, found) = (At::Ours, true),
            At::Outside => out.push_str(l),
            At::Ours if marker(l, '|') => at = At::Base,
            At::Ours | At::Base if marker(l, '=') => at = At::Theirs,
            At::Ours => ours.push_str(l),
            At::Base => {}
            At::Theirs if marker(l, '>') => {
                let (first, second) = if ours <= theirs { (&ours, &theirs) } else { (&theirs, &ours) };
                out.push_str(&format!("<<<<<<<\n{first}=======\n{second}>>>>>>>\n"));
                (ours, theirs) = (String::new(), String::new());
                at = At::Outside;
            }
            At::Theirs => theirs.push_str(l),
        }
    }
    found.then_some(out)
}

/// The merge the step in progress made: its base (None: worked out from the two), ours and theirs.
fn merge_of(ctx: &RepoCtx) -> Option<(Option<String>, String, String)> {
    let head = ctx.rev("HEAD")?;
    let parent = |c: &str| ctx.rev(&format!("{c}^1"));
    match kind_in_progress(ctx).ok()? {
        "merge" => Some((None, head, ctx.rev("MERGE_HEAD")?)),
        "rebase" => {
            let c = ctx.rev("REBASE_HEAD")?;
            Some((Some(parent(&c)?), head, c))
        }
        "cherry-pick" => {
            let c = ctx.rev("CHERRY_PICK_HEAD")?;
            Some((Some(parent(&c)?), head, c))
        }
        "revert" => {
            let c = ctx.rev("REVERT_HEAD")?;
            Some((Some(c.clone()), head, parent(&c)?))
        }
        _ => None,
    }
}

/// The files with conflicts of the step in progress, ticked since or not.
fn in_conflict(ctx: &RepoCtx) -> BTreeSet<String> {
    ["-u", "--resolve-undo"]
        .iter()
        .flat_map(|how| {
            let listed = ctx.try_run(&["ls-files", how, "-z"]).unwrap_or_default();
            let paths = listed.split('\0').filter_map(|l| l.split_once('\t').map(|(_, p)| p.to_string()));
            paths.collect::<Vec<_>>()
        })
        .collect()
}

/// What git made of the conflict `now` with a recording: the three-way merge it does itself.
fn applied(ctx: &RepoCtx, k: &Kept) -> Option<String> {
    let file = |what: &str| k.file(what).to_string_lossy().into_owned();
    let (now, before, after) = (file("thisimage"), file("preimage"), file("postimage"));
    let text = ctx.try_run(&["merge-file", "-p", "-q", &now, &before, &after])?;
    Some(text.replace("\r\n", "\n"))
}

/// The files of the step in progress that were resolved from a recording; none when nothing is in
/// progress.
pub fn resolved(ctx: &RepoCtx) -> Vec<Resolved> {
    let paths = in_conflict(ctx);
    if paths.is_empty() {
        return Vec::new();
    }
    let waiting = waiting(ctx);
    note_names(ctx, &waiting);
    let open: HashSet<&String> = waiting.values().collect();
    let kept = kept(ctx);
    let paths: Vec<&String> = paths.iter().filter(|p| !open.contains(p)).collect();
    if kept.is_empty() || paths.is_empty() {
        return Vec::new();
    }
    let uses: HashMap<String, &Kept> = kept.iter().filter_map(|k| Some((k.text("thisimage")?, k))).collect();
    let Some((base, ours, theirs)) = merge_of(ctx) else { return Vec::new() };
    let base = base.map(|b| format!("--merge-base={b}"));
    let mut args = vec!["merge-tree", "--write-tree", "--no-messages", "--name-only"];
    args.extend(base.as_deref());
    args.extend([ours.as_str(), theirs.as_str()]);
    let Ok((_, merged)) = ctx.run_status(&args) else { return Vec::new() };
    let tree = merged.lines().next().unwrap_or_default().trim();
    paths
        .into_iter()
        .filter_map(|path| {
            let conflict = ctx.try_run(&["cat-file", "blob", &format!("{tree}:{path}")])?.replace("\r\n", "\n");
            let k = uses.get(&recorded_form(&conflict)?)?;
            let now = fs::read(ctx.path().join(path)).ok();
            let now = now.map(|b| String::from_utf8_lossy(&b).replace("\r\n", "\n"));
            Some(Resolved { path: path.clone(), recorded: k.recorded(), edited: now != applied(ctx, k) })
        })
        .collect()
}

/// Bring the conflict in `path` back and forget the recording it was resolved with, so that the
/// next resolution is recorded in its place. Other files stay as they are.
pub fn undo(ctx: &RepoCtx, path: &str) -> Result<OperationState, String> {
    let _lane = ctx.write_lane();
    if !resolved(ctx).iter().any(|r| r.path == path) {
        return Err(format!("{path} was not resolved from a recording."));
    }
    timeline::before(ctx);
    let literal = [("GIT_LITERAL_PATHSPECS", "1")];
    ctx.run_env(&["rerere", "forget", "--", path], &literal)?;
    if ctx.run_env(&["ls-files", "-u", "--", path], &literal)?.trim().is_empty() {
        ctx.run(&["update-index", "--unresolve", "--", path])?;
    }
    ctx.run_env(&["checkout", "-q", "--merge", "--", path], &literal)?;
    reshape::state(ctx)
}

/// The recordings, newest first.
pub fn list(ctx: &RepoCtx) -> Result<Vec<Recording>, String> {
    let names = names(ctx);
    let mut out: Vec<Recording> = kept(ctx)
        .iter()
        .filter_map(|k| {
            let (before, after) = (k.text("preimage")?, k.text("postimage")?);
            let diff = TextDiff::from_lines(&before, &after);
            let text = diff.unified_diff().context_radius(2).to_string();
            let mut lines: Vec<String> = text.lines().map(str::to_string).collect();
            let more = lines.len().saturating_sub(MAX_LINES);
            lines.truncate(MAX_LINES);
            Some(Recording {
                id: k.id.clone(),
                path: names.get(&k.id).cloned(),
                recorded: k.recorded(),
                diff: lines,
                more,
            })
        })
        .collect();
    out.sort_by(|a, b| b.recorded.cmp(&a.recorded).then_with(|| (&a.path, &a.id).cmp(&(&b.path, &b.id))));
    Ok(out)
}

/// Delete these recordings. Commits made with them stay as they are.
pub fn forget(ctx: &RepoCtx, ids: &[String]) -> Result<(), String> {
    let _lane = ctx.write_lane();
    let mut names = names(ctx);
    for k in kept(ctx).iter().filter(|k| ids.contains(&k.id)) {
        // The resolution last: with it gone the recording is.
        for what in ["thisimage", "preimage", "postimage"] {
            match fs::remove_file(k.file(what)) {
                Err(e) if e.kind() != std::io::ErrorKind::NotFound => {
                    return Err(format!("Could not delete the recording: {e}"));
                }
                _ => {}
            }
        }
        // Only when no other file has the same conflict.
        let _ = fs::remove_dir(&k.dir);
        names.remove(&k.id);
    }
    let file = names_file(ctx)?;
    if file.exists() { write_json(&file, &names) } else { Ok(()) }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_conflict_is_recorded_without_names_and_in_order() {
        let text = "a\n<<<<<<< HEAD\nours\n||||||| 1a2b3c4\nbase\n=======\nmine\n>>>>>>> side\nz\n";
        let same = "a\n<<<<<<<\nmine\n=======\nours\n>>>>>>>\nz\n";
        assert_eq!(recorded_form(text).as_deref(), Some(same));
        assert_eq!(recorded_form(same).as_deref(), Some(same));
        assert_eq!(recorded_form("a\n=======\nb\n"), None);
    }
}
