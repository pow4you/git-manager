//! Undo log for operations that move or delete refs: reshape, resplit and merge.
//!
//! Every finished operation records the refs it changed with their value before and after.
//! Undo puts them back, but only while every ref is still where the operation left it, so
//! work done afterwards is never thrown away. The commits a ref pointed to before are kept
//! alive by a backup ref under `refs/git-manager/undo/` (a deleted branch loses its reflog).
//!
//! The log is `<git dir>/git-manager/undo.json`, newest last, at most `MAX_ENTRIES` long.

use std::path::Path;

use serde::{Deserialize, Serialize};

use crate::git;
use crate::git::rev;
use crate::reshape::{current_branch, ensure_idle, now, read_json, state_dir, write_json};

/// How many operations the undo log keeps.
const MAX_ENTRIES: usize = 20;

/// One ref changed by an operation. `None` means the ref did not exist (before) or was
/// deleted (after).
#[derive(Serialize, Deserialize, Debug, Clone, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct RefChange {
    /// The full ref name, e.g. `refs/heads/main`.
    pub name: String,
    /// Where the ref pointed before; None when it did not exist.
    pub before: Option<String>,
    /// Where it points after; None when it was deleted.
    pub after: Option<String>,
}

impl RefChange {
    /// A change of the local branch `name`.
    pub fn branch(name: &str, before: Option<String>, after: Option<String>) -> Self {
        RefChange {
            name: format!("refs/heads/{name}"),
            before,
            after,
        }
    }

    /// The same change the other way round.
    pub fn reversed(&self) -> Self {
        RefChange {
            name: self.name.clone(),
            before: self.after.clone(),
            after: self.before.clone(),
        }
    }

    /// The `git update-ref --stdin` line that makes this change only from `before`.
    fn line(&self) -> Option<String> {
        let name = &self.name;
        match (&self.before, &self.after) {
            (Some(b), Some(a)) => Some(format!("update {name} {a} {b}\n")),
            (None, Some(a)) => Some(format!("create {name} {a}\n")),
            (Some(b), None) => Some(format!("delete {name} {b}\n")),
            (None, None) => None,
        }
    }
}

/// Moves refs in one `git update-ref --stdin` transaction. Each ref moves only from its
/// `before` value, so nothing moves at all when any of them moved since it was read. The reflog
/// says `git-manager: <label>`. Records nothing: see [`move_refs`].
pub fn apply(repo: &Path, label: &str, changes: &[RefChange]) -> Result<(), String> {
    let script: String = changes.iter().filter_map(RefChange::line).collect();
    if script.is_empty() {
        return Ok(());
    }
    let reflog = format!("git-manager: {label}");
    git::run_with_input(repo, &["update-ref", "-m", &reflog, "--stdin"], script.as_bytes()).map(|_| ())
}

/// [`apply`] the changes, then record them as one undo step.
pub fn move_refs(repo: &Path, label: &str, changes: Vec<RefChange>) -> Result<(), String> {
    apply(repo, label, &changes)?;
    record(repo, label, changes)
}

/// One operation in the undo log.
#[derive(Serialize, Deserialize, Debug, Clone)]
#[serde(rename_all = "camelCase")]
struct Entry {
    /// What the operation did, e.g. "Rename a to b"; shown on the Undo button.
    label: String,
    /// When it finished, unix seconds.
    time: i64,
    /// Every ref it changed.
    refs: Vec<RefChange>,
    /// Refs that keep the old commits reachable until the entry is dropped.
    backup_refs: Vec<String>,
    /// A `reset --mixed` of the checked-out branch: undone the same way, so the work tree (which
    /// still holds the reset commits as changes) is left alone.
    #[serde(default)]
    mixed: bool,
    /// For a mixed entry: a commit holding every change, which the checked-out branch goes
    /// through (`reset --keep`) before going back, so changes the operation took out of the work
    /// tree come back as uncommitted changes.
    #[serde(default)]
    via: Option<String>,
}

/// Entries written by M3, which only knew single-branch changes.
#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct LegacyEntry {
    /// What the operation did.
    label: String,
    /// The one branch it changed.
    branch: String,
    /// The branch tip before.
    before: String,
    /// The branch tip after.
    after: String,
    /// When it finished, unix seconds.
    time: i64,
    /// The ref that kept `before` reachable.
    backup_ref: String,
}

/// An entry in either format, for reading old logs.
#[derive(Deserialize)]
#[serde(untagged)]
enum AnyEntry {
    /// The current format.
    Current(Entry),
    /// The M3 format, converted on load.
    Legacy(LegacyEntry),
}

/// Read the undo log, converting old entries; empty when there is none.
fn load(repo: &Path) -> Vec<Entry> {
    let Some(raw) = state_dir(repo)
        .ok()
        .and_then(|d| read_json::<Vec<AnyEntry>>(&d.join("undo.json")))
    else {
        return Vec::new();
    };
    raw.into_iter()
        .map(|e| match e {
            AnyEntry::Current(e) => e,
            AnyEntry::Legacy(l) => Entry {
                label: l.label,
                time: l.time,
                refs: vec![RefChange::branch(&l.branch, Some(l.before), Some(l.after))],
                backup_refs: vec![l.backup_ref],
                mixed: false,
                via: None,
            },
        })
        .collect()
}

/// Write the undo log.
fn save(repo: &Path, entries: &[Entry]) -> Result<(), String> {
    write_json(&state_dir(repo)?.join("undo.json"), &entries)
}

/// Delete the backup refs of an entry that leaves the log.
fn drop_backups(repo: &Path, entry: &Entry) {
    for r in &entry.backup_refs {
        let _ = git::run(repo, &["update-ref", "-d", r]);
    }
}

/// Record a finished operation. Refs that did not actually change are left out; nothing is
/// recorded if none changed.
pub fn record(repo: &Path, label: &str, changes: Vec<RefChange>) -> Result<(), String> {
    record_entry(repo, label, changes, false, None)
}

/// Record a `reset --mixed` of the checked-out branch.
pub fn record_reset(repo: &Path, label: &str, change: RefChange) -> Result<(), String> {
    record_entry(repo, label, vec![change], true, None)
}

/// Record an operation that moved the checked-out branch like `reset --mixed` (the work tree
/// keeps its changes) along with other refs, such as new branches.
pub fn record_mixed(repo: &Path, label: &str, changes: Vec<RefChange>) -> Result<(), String> {
    record_entry(repo, label, changes, true, None)
}

/// Record an operation that took some committed changes out of the work tree: undoing it brings
/// the checked-out branch back through `via` (which holds every change) and then to where it was,
/// so all of the changes are uncommitted again.
pub fn record_via(
    repo: &Path,
    label: &str,
    changes: Vec<RefChange>,
    via: &str,
) -> Result<(), String> {
    record_entry(repo, label, changes, true, Some(via.to_string()))
}

/// Record an entry (see [`record`]); `mixed` and `via` describe a `reset --mixed`.
fn record_entry(
    repo: &Path,
    label: &str,
    changes: Vec<RefChange>,
    mixed: bool,
    via: Option<String>,
) -> Result<(), String> {
    let refs: Vec<RefChange> = changes
        .into_iter()
        .filter(|c| c.before != c.after)
        .collect();
    if refs.is_empty() {
        return Ok(());
    }
    let time = now();
    let mut backup_refs = Vec::new();
    for (i, c) in refs.iter().enumerate() {
        if let Some(before) = &c.before {
            let name = format!(
                "refs/git-manager/undo/{time}-{i}-{}",
                &before[..before.len().min(12)]
            );
            git::run(repo, &["update-ref", &name, before])?;
            backup_refs.push(name);
        }
    }
    if let Some(v) = &via {
        let name = format!("refs/git-manager/undo/{time}-via-{}", &v[..v.len().min(12)]);
        git::run(repo, &["update-ref", &name, v])?;
        backup_refs.push(name);
    }
    let mut log = load(repo);
    log.push(Entry {
        label: label.to_string(),
        time,
        refs,
        backup_refs,
        mixed,
        via,
    });
    while log.len() > MAX_ENTRIES {
        let old = log.remove(0);
        drop_backups(repo, &old);
    }
    save(repo, &log)
}

/// A branch name without `refs/heads/`.
fn short(name: &str) -> &str {
    name.strip_prefix("refs/heads/").unwrap_or(name)
}

/// Why the newest entry cannot be undone right now, if it cannot.
fn blocker(repo: &Path, entry: &Entry) -> Option<String> {
    let head = current_branch(repo).ok().map(|b| format!("refs/heads/{b}"));
    for c in &entry.refs {
        if rev(repo, &c.name) != c.after {
            return Some(format!(
                "{} has changed since \"{}\"; undoing now would lose that work.",
                short(&c.name),
                entry.label
            ));
        }
        if let Some(branch) = c.name.strip_prefix("refs/heads/")
            && let Some(w) = crate::worktrees::checked_out_elsewhere(repo, branch)
        {
            return Some(format!(
                "{branch} is checked out in the worktree {}; undo it there.",
                w.path
            ));
        }
        if c.before.is_none() && head.as_deref() == Some(c.name.as_str()) {
            return Some(format!(
                "Undo would delete {}, which is checked out. Switch to another branch first.",
                short(&c.name)
            ));
        }
    }
    None
}

/// Label of the operation Undo would revert, while it can still be undone.
pub fn last_label(repo: &Path) -> Option<String> {
    let log = load(repo);
    let entry = log.last()?;
    blocker(repo, entry).is_none().then(|| entry.label.clone())
}

/// Put every ref of the newest operation back where it was.
pub fn undo_last(repo: &Path) -> Result<String, String> {
    ensure_idle(repo)?;
    let mut log = load(repo);
    let entry = log.last().cloned().ok_or("Nothing to undo.")?;
    if let Some(why) = blocker(repo, &entry) {
        return Err(why);
    }
    let head = current_branch(repo).ok().map(|b| format!("refs/heads/{b}"));
    // The checked-out branch goes through `reset --keep`, which refuses rather than overwrite
    // uncommitted changes; do it first so a refusal leaves everything untouched.
    if let Some(c) = entry
        .refs
        .iter()
        .find(|c| head.as_deref() == Some(c.name.as_str()))
        && let Some(before) = &c.before
    {
        if let Some(v) = &entry.via {
            git::run(repo, &["reset", "--keep", "-q", v])?;
        }
        let mode = if entry.mixed { "--mixed" } else { "--keep" };
        git::run(repo, &["reset", mode, "-q", before])?;
    }
    let back: Vec<RefChange> = entry
        .refs
        .iter()
        .filter(|c| head.as_deref() != Some(c.name.as_str()))
        .map(RefChange::reversed)
        .collect();
    apply(repo, &format!("undo {}", entry.label), &back)?;
    log.pop();
    drop_backups(repo, &entry);
    save(repo, &log)?;
    Ok(format!("Undid \"{}\"", entry.label))
}
