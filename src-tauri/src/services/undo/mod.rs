//! Undo: the undo and redo log, and the archive ([`archive`]) of what deleting would otherwise
//! lose. See `README.md`.
//!
//! The log is for operations that move or delete refs: reshape, resplit and merge.
//!
//! Every finished operation records the refs it changed with their value before and after.
//! Undo puts them back, but only while every ref is still where the operation left it, so
//! work done afterwards is never thrown away. The commits a ref pointed to before are kept
//! alive by a backup ref under `refs/git-manager/undo/` (a deleted branch loses its reflog).
//!
//! The log is `<git dir>/git-manager/undo.json`, newest last, at most `MAX_ENTRIES` long.
//!
//! Write-ahead: an operation that knows where its refs will end up writes its entry first
//! ([`intend`]), marked pending, with the backup refs, then moves the refs and settles the entry
//! ([`Intent::done`]). A pending entry that no running operation owns (the app stopped, or the
//! operation failed or took itself back) is reconciled when the log is next read: refs still at
//! their old value never moved and leave the entry, and an entry with none left goes.
//!
//! Redo: an undone operation goes to `redo.json`, with backup refs that keep the commits it had
//! made, and can be applied again while every ref is still where Undo left it. A new operation
//! clears the list.
//!
//! Both walk the [`timeline`] (M48): every step they take is a point on it, and what they need of a
//! point (the uncommitted work a discard took away, everything as it was before going back) is a
//! snapshot like the timeline's. Redo never throws uncommitted work away again.

pub mod archive;
pub mod lost;
pub mod timeline;

use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::{Arc, Mutex, MutexGuard};

use serde::{Deserialize, Serialize};

use crate::core::repo_ctx::RepoCtx;
use crate::core::repo_state::{current_branch, ensure_idle, now, read_json, write_json};
use timeline::restore::{self, Place};

/// How many operations the undo log keeps.
const MAX_ENTRIES: usize = 100;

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

    /// Its name without `refs/heads/` and the like.
    pub fn short_name(&self) -> &str {
        let kinds = ["refs/heads/", "refs/remotes/", "refs/tags/"];
        kinds.iter().find_map(|k| self.name.strip_prefix(k)).unwrap_or(&self.name)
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
pub fn apply(ctx: &RepoCtx, label: &str, changes: &[RefChange]) -> Result<(), String> {
    let script: String = changes.iter().filter_map(RefChange::line).collect();
    if script.is_empty() {
        return Ok(());
    }
    let reflog = format!("git-manager: {label}");
    ctx.run_with_input(&["update-ref", "-m", &reflog, "--stdin"], script.as_bytes()).map(|_| ())
}

/// Moves the refs as one undo step: the entry is written first ([`intend`]), so it cannot be lost.
pub fn move_refs(ctx: &RepoCtx, label: &str, changes: Vec<RefChange>) -> Result<(), String> {
    let intent = intend(ctx, label, &changes)?;
    let moved = apply(ctx, label, &changes);
    intent.done()?;
    moved
}

/// The operations running in this process, for every repository.
#[derive(Default)]
struct Running {
    /// Ids of their pending entries, which a read of the log must leave alone.
    ids: Mutex<Vec<String>>,
    /// Makes entry ids unique within a second.
    made: AtomicU64,
}

impl Running {
    fn of(ctx: &RepoCtx) -> Arc<Self> {
        ctx.shared()
    }

    fn ids(&self) -> MutexGuard<'_, Vec<String>> {
        self.ids.lock().unwrap_or_else(|e| e.into_inner())
    }

    /// A new entry id: unix seconds, process and a counter.
    fn new_id(&self) -> String {
        format!("{}-{}-{}", now(), std::process::id(), self.made.fetch_add(1, Ordering::Relaxed))
    }
}

/// An undo entry written before its refs move. Call [`Intent::done`] after moving them, whether
/// or not that worked; if the app stops first, the next read of the log settles the entry.
#[must_use = "call done() once the refs have moved"]
pub struct Intent {
    ctx: RepoCtx,
    id: String,
    /// It redoes an operation that was undone.
    again: bool,
}

impl Intent {
    /// Settle the entry: refs that did not move leave it, and it goes if none moved.
    pub fn done(self) -> Result<(), String> {
        let mut log = load(&self.ctx);
        let Some(i) = log.iter().position(|e| e.id == self.id) else {
            return Ok(());
        };
        let label = log[i].label.clone();
        let moved = resolve(&self.ctx, &mut log[i]);
        if !moved {
            let e = log.remove(i);
            drop_backups(&self.ctx, &e);
        }
        save(&self.ctx, &log)?;
        let label = if self.again { format!("Redo {label}") } else { label };
        timeline::after(&self.ctx, &label, moved.then_some(&self.id));
        Ok(())
    }
}

impl Drop for Intent {
    fn drop(&mut self) {
        Running::of(&self.ctx).ids().retain(|i| i != &self.id);
    }
}

/// Write the undo entry for `changes` before moving them; see [`Intent`].
pub fn intend(ctx: &RepoCtx, label: &str, changes: &[RefChange]) -> Result<Intent, String> {
    intend_entry(ctx, label, changes.to_vec(), How::default())
}

/// [`intend`] for an operation that moves the checked-out branch like `reset --mixed` (the work
/// tree keeps its changes), along with other refs such as new branches.
pub fn intend_mixed(ctx: &RepoCtx, label: &str, changes: &[RefChange]) -> Result<Intent, String> {
    intend_entry(ctx, label, changes.to_vec(), How { mixed: true, ..How::default() })
}

/// [`intend`] for an operation that moves the checked-out branch like `reset --soft`: the index and
/// the work tree stay as they are, also when it is undone.
pub fn intend_soft(ctx: &RepoCtx, label: &str, changes: &[RefChange]) -> Result<Intent, String> {
    intend_entry(ctx, label, changes.to_vec(), How { soft: true, ..How::default() })
}

/// [`intend`] for an operation that takes some committed changes out of the work tree: undoing it
/// brings the checked-out branch (in `changes` also when it stays where it is) back through `via`,
/// which holds every change, and then to where it was, so all of the changes are uncommitted again.
pub fn intend_via(ctx: &RepoCtx, label: &str, changes: &[RefChange], via: &str) -> Result<Intent, String> {
    intend_entry(ctx, label, changes.to_vec(), How { mixed: true, via: Some(via.to_string()), ..How::default() })
}

fn intend_entry(
    ctx: &RepoCtx,
    label: &str,
    changes: Vec<RefChange>,
    how: How,
) -> Result<Intent, String> {
    timeline::before(ctx);
    let running = Running::of(ctx);
    let id = running.new_id();
    // Registered before it is written, so a read of the log meanwhile leaves it alone.
    running.ids().push(id.clone());
    let intent = Intent { ctx: ctx.clone(), id: id.clone(), again: false };
    write_entry(ctx, &id, label, changes, how, true, true)?;
    Ok(intent)
}

/// Settle a pending entry from where its refs are now; false when none of them moved. The branch
/// a `via` entry goes back through stays in it, also when it did not move.
fn resolve(ctx: &RepoCtx, entry: &mut Entry) -> bool {
    entry.refs.retain(|c| c.before == c.after || ctx.rev(&c.name) != c.before);
    entry.pending = false;
    entry.refs.iter().any(|c| c.before != c.after)
}

/// One operation in the undo log.
#[derive(Serialize, Deserialize, Debug, Clone)]
#[serde(rename_all = "camelCase")]
struct Entry {
    /// What the operation did, e.g. "Rename a to b"; shown on the Undo button.
    label: String,
    /// When it finished, unix seconds.
    time: i64,
    /// Unique in the log; ties a pending entry to its running operation. Empty in old logs.
    #[serde(default)]
    id: String,
    /// Written before its refs moved and not settled yet (see [`Intent`]).
    #[serde(default)]
    pending: bool,
    /// Every ref it changed.
    refs: Vec<RefChange>,
    /// Refs that keep the old commits reachable until the entry is dropped.
    backup_refs: Vec<String>,
    #[serde(flatten)]
    how: How,
    /// The commits it rewrote, when there is something to compare.
    #[serde(default)]
    rewrite: Option<Rewrite>,
}

/// What undoing an operation takes besides moving its refs back.
#[derive(Serialize, Deserialize, Debug, Clone, Default)]
#[serde(rename_all = "camelCase")]
struct How {
    /// A `reset --mixed` of the checked-out branch: undone the same way, so the work tree (which
    /// still holds the reset commits as changes) is left alone.
    #[serde(default)]
    mixed: bool,
    /// Like a `reset --soft` of the checked-out branch: undone the same way, so what is staged
    /// stays staged.
    #[serde(default)]
    soft: bool,
    /// For a mixed entry: a commit holding every change, which the checked-out branch goes
    /// through (`reset --keep`) before going back, so changes the operation took out of the work
    /// tree come back as uncommitted changes.
    #[serde(default)]
    via: Option<String>,
    /// The stash that holds the uncommitted changes it discarded.
    #[serde(default)]
    discarded: Option<String>,
    /// It went back to a point of the timeline: HEAD and the uncommitted work before and after.
    #[serde(default)]
    restored: Option<Restored>,
}

impl How {
    /// How `git reset` moves the checked-out branch for it, either way.
    fn reset(&self) -> &'static str {
        match (self.soft, self.mixed) {
            (true, _) => "--soft",
            (_, true) => "--mixed",
            _ => "--keep",
        }
    }

    /// The operation did something besides moving refs.
    fn is_more_than_refs(&self) -> bool {
        self.discarded.is_some() || self.restored.is_some()
    }

    /// The commits it needs, besides those the refs were at.
    fn commits(&self) -> Vec<String> {
        let places = self.restored.iter().flat_map(|r| r.from.commits().into_iter().chain(r.to.commits()));
        self.via.iter().chain(&self.discarded).cloned().chain(places).collect()
    }
}

/// The two ends of going back to a point of the timeline.
#[derive(Serialize, Deserialize, Debug, Clone)]
struct Restored {
    from: Place,
    to: Place,
}

/// Which commits an operation replaced by which: what `git range-diff` needs to compare the two
/// (see [`crate::services::rewrite::patches`]).
#[derive(Serialize, Deserialize, Debug, Clone, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct Rewrite {
    /// The commit the new ones are on top of; the old ones are those `old` has and it does not.
    pub onto: String,
    /// The tip of the old commits.
    pub old: String,
    /// The new tips: the branch itself, or the branches its commits went to.
    pub new: Vec<NewTip>,
}

/// A branch with rewritten commits.
#[derive(Serialize, Deserialize, Debug, Clone, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct NewTip {
    /// Its name.
    pub branch: String,
    /// Its tip after the operation.
    pub tip: String,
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

/// Read the undo log as written, converting old entries; empty when there is none.
fn read_log(ctx: &RepoCtx) -> Vec<Entry> {
    let Some(raw) = ctx.state_dir()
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
                how: How::default(),
                rewrite: None,
                id: String::new(),
                pending: false,
            },
        })
        .collect()
}

/// The undo log, with pending entries of operations that are no longer running settled (and
/// saved): the app stopped between writing one and moving its refs, or after. While another
/// action is changing the repository they are left for the next time.
fn load(ctx: &RepoCtx) -> Vec<Entry> {
    // Before reading, so that nobody adds an entry between reading and saving.
    let lane = ctx.try_write_lane();
    let mut log = read_log(ctx);
    if lane.is_none() {
        return log;
    }
    let busy = Running::of(ctx).ids().clone();
    let mut changed = false;
    log.retain_mut(|e| {
        if !e.pending || busy.contains(&e.id) {
            return true;
        }
        changed = true;
        let keep = resolve(ctx, e);
        if !keep {
            drop_backups(ctx, e);
        }
        keep
    });
    if changed {
        let _ = save(ctx, &log);
    }
    log
}

/// Write the undo log.
fn save(ctx: &RepoCtx, entries: &[Entry]) -> Result<(), String> {
    write_json(&ctx.state_dir()?.join("undo.json"), &entries)
}

/// Delete the backup refs of an entry that leaves the log.
fn drop_backups(ctx: &RepoCtx, entry: &Entry) {
    for r in &entry.backup_refs {
        let _ = ctx.run(&["update-ref", "-d", r]);
    }
}

/// Record a finished operation. Refs that did not actually change are left out; nothing is
/// recorded if none changed.
pub fn record(ctx: &RepoCtx, label: &str, changes: Vec<RefChange>) -> Result<(), String> {
    record_entry(ctx, label, changes, How::default())
}

/// Record a `reset --mixed` of the checked-out branch.
pub fn record_reset(ctx: &RepoCtx, label: &str, change: RefChange) -> Result<(), String> {
    record_entry(ctx, label, vec![change], How { mixed: true, ..How::default() })
}

/// Record that uncommitted changes were discarded; `stash` holds them.
pub fn record_discard(ctx: &RepoCtx, label: &str, stash: &str) -> Result<(), String> {
    record_entry(ctx, label, Vec::new(), How { discarded: Some(stash.to_string()), ..How::default() })
}

/// Record that everything went back to a point of the timeline.
pub fn record_restored(ctx: &RepoCtx, label: &str, changes: Vec<RefChange>, from: Place, to: Place) -> Result<(), String> {
    record_entry(ctx, label, changes, How { restored: Some(Restored { from, to }), ..How::default() })
}

/// The changes `stash` holds came back another way: Undo no longer offers to bring them back.
pub fn forget_discard(ctx: &RepoCtx, stash: &str) {
    let mut log = load(ctx);
    let Some(i) = log.iter().position(|e| e.how.discarded.as_deref() == Some(stash)) else { return };
    let e = log.remove(i);
    drop_backups(ctx, &e);
    let _ = save(ctx, &log);
}

/// Record an entry (see [`record`]).
fn record_entry(
    ctx: &RepoCtx,
    label: &str,
    changes: Vec<RefChange>,
    how: How,
) -> Result<(), String> {
    let id = Running::of(ctx).new_id();
    write_entry(ctx, &id, label, changes, how, false, true)?;
    timeline::after(ctx, label, Some(&id));
    Ok(())
}

/// Write an entry with its backup refs; `pending` for one written ahead of its refs moving.
/// `new_work` clears the redo list: a new operation, not a redo.
fn write_entry(
    ctx: &RepoCtx,
    id: &str,
    label: &str,
    changes: Vec<RefChange>,
    how: How,
    pending: bool,
    new_work: bool,
) -> Result<(), String> {
    let refs: Vec<RefChange> = changes
        .into_iter()
        .filter(|c| c.before != c.after || how.via.is_some())
        .collect();
    if refs.iter().all(|c| c.before == c.after) && !how.is_more_than_refs() {
        return Ok(());
    }
    if new_work {
        clear_redo(ctx);
    }
    let time = now();
    let mut backup_refs = Vec::new();
    for (i, c) in refs.iter().enumerate() {
        if let Some(before) = &c.before {
            let name = format!("refs/git-manager/undo/{id}-{i}-{}", &before[..before.len().min(12)]);
            ctx.run(&["update-ref", &name, before])?;
            backup_refs.push(name);
        }
    }
    for (i, c) in how.commits().iter().enumerate() {
        let name = format!("refs/git-manager/undo/{id}-via-{i}-{}", &c[..c.len().min(12)]);
        ctx.run(&["update-ref", &name, c])?;
        backup_refs.push(name);
    }
    let mut log = load(ctx);
    log.push(Entry {
        label: label.to_string(),
        time,
        refs,
        backup_refs,
        how,
        rewrite: None,
        id: id.to_string(),
        pending,
    });
    while log.len() > MAX_ENTRIES {
        let old = log.remove(0);
        drop_backups(ctx, &old);
    }
    save(ctx, &log)
}

/// Remember which commits the newest operation rewrote. Does nothing when that entry is not the
/// one that made the new tips (nothing moved, so nothing was recorded).
pub fn note_rewrite(ctx: &RepoCtx, rewrite: Rewrite) -> Result<(), String> {
    let mut log = load(ctx);
    let made = |c: &RefChange| rewrite.new.iter().any(|n| c.after.as_deref() == Some(&n.tip));
    match log.last_mut() {
        Some(e) if e.refs.iter().any(made) => e.rewrite = Some(rewrite),
        _ => return Ok(()),
    }
    save(ctx, &log)
}

/// The newest operation's label and the commits it rewrote, if it rewrote any.
pub fn last_rewrite(ctx: &RepoCtx) -> Option<(String, Rewrite)> {
    let entry = load(ctx).pop()?;
    Some((entry.label, entry.rewrite?))
}

/// The id of the newest operation if it rewrote commits, so the window can tell a new one.
pub fn last_rewrite_id(ctx: &RepoCtx) -> Option<String> {
    let entry = load(ctx).pop()?;
    entry.rewrite.map(|_| entry.id)
}

/// A branch name without `refs/heads/`.
fn short(name: &str) -> &str {
    name.strip_prefix("refs/heads/").unwrap_or(name)
}

/// Why the newest entry cannot be undone right now, if it cannot.
fn blocker(ctx: &RepoCtx, entry: &Entry) -> Option<String> {
    let head = current_branch(ctx).ok().map(|b| format!("refs/heads/{b}"));
    for c in &entry.refs {
        if ctx.rev(&c.name) != c.after {
            return Some(format!(
                "{} has changed since \"{}\"; undoing now would lose that work.",
                short(&c.name),
                entry.label
            ));
        }
        if let Some(branch) = c.name.strip_prefix("refs/heads/")
            && let Some(w) = crate::services::worktrees::checked_out_elsewhere(ctx, branch)
        {
            return Some(format!(
                "{branch} is checked out in the worktree {}; undo it there.",
                w.path
            ));
        }
        // Going back to a point moves HEAD too.
        if c.before.is_none() && entry.how.restored.is_none() && head.as_deref() == Some(c.name.as_str()) {
            return Some(format!(
                "Undo would delete {}, which is checked out. Switch to another branch first.",
                short(&c.name)
            ));
        }
    }
    None
}

/// The id of the operation Undo would take back, while it can.
fn next_undo(ctx: &RepoCtx) -> Option<String> {
    let entry = load(ctx).pop()?;
    (!entry.pending && blocker(ctx, &entry).is_none()).then_some(entry.id)
}

/// The ids of the operations that were undone and can be redone.
fn redo_ids(ctx: &RepoCtx) -> Vec<String> {
    redo_list(ctx).into_iter().map(|e| e.id).collect()
}

/// Files with unresolved conflicts.
fn conflicted(ctx: &RepoCtx) -> Vec<String> {
    let out = ctx.try_run(&["diff", "--name-only", "--diff-filter=U"]).unwrap_or_default();
    out.lines().map(str::to_string).collect()
}

/// Apply the changes a stash commit holds, staged ones staged again where that works. Git refuses
/// when they would overwrite other changes. Gives the files it left with conflicts.
fn apply_stash(ctx: &RepoCtx, stash: &str) -> Result<Vec<String>, String> {
    if ctx.run(&["stash", "apply", "-q", "--index", stash]).is_ok() {
        return Ok(Vec::new());
    }
    let files = conflicted(ctx);
    if !files.is_empty() {
        return Ok(files);
    }
    match ctx.run(&["stash", "apply", "-q", stash]) {
        Ok(_) => Ok(Vec::new()),
        Err(e) => Some(conflicted(ctx)).filter(|f| !f.is_empty()).ok_or(e),
    }
}

/// Go from one end of `Restored` to the other. Only while everything is as it was left there:
/// files that changed since would be lost.
fn travel(ctx: &RepoCtx, label: &str, changes: &[RefChange], from: &Place, to: &Place) -> Result<(), String> {
    if !restore::same_place(&restore::place(ctx)?, from) {
        return Err(format!("Something changed since \"{label}\". The timeline can bring back any moment."));
    }
    restore::go(ctx, label, changes, from, to, false).map(|_| ())
}

/// Label of the operation Undo would revert, while it can still be undone.
pub fn last_label(ctx: &RepoCtx) -> Option<String> {
    let log = load(ctx);
    let entry = log.last()?;
    (!entry.pending && blocker(ctx, entry).is_none()).then(|| entry.label.clone())
}

/// Put every ref of the newest operation back where it was.
pub fn undo_last(ctx: &RepoCtx) -> Result<String, String> {
    let _lane = ctx.write_lane();
    ensure_idle(ctx)?;
    let mut log = load(ctx);
    let entry = log.last().cloned().ok_or("Nothing to undo.")?;
    if entry.pending {
        return Err(format!("\"{}\" is still running.", entry.label));
    }
    if let Some(why) = blocker(ctx, &entry) {
        return Err(why);
    }
    timeline::before(ctx);
    let conflicts = take_back(ctx, &entry)?;
    log.pop();
    save(ctx, &log)?;
    // What was discarded is back; Redo would only throw it away again.
    match &entry.how.discarded {
        Some(stash) => archive::unkeep_stash(ctx, stash),
        None => keep_for_redo(ctx, &entry),
    }
    drop_backups(ctx, &entry);
    timeline::after(ctx, &format!("Undo {}", entry.label), None);
    Ok(match conflicts.is_empty() {
        true => format!("Undid \"{}\"", entry.label),
        false => format!("Undid \"{}\", with conflicts in {}", entry.label, conflicts.join(", ")),
    })
}

/// Put everything an operation changed back. Gives the files left with conflicts.
fn take_back(ctx: &RepoCtx, entry: &Entry) -> Result<Vec<String>, String> {
    if let Some(stash) = &entry.how.discarded {
        return apply_stash(ctx, stash);
    }
    if let Some(r) = &entry.how.restored {
        let back: Vec<RefChange> = entry.refs.iter().map(RefChange::reversed).collect();
        travel(ctx, &entry.label, &back, &r.to, &r.from)?;
        return Ok(Vec::new());
    }
    let head = current_branch(ctx).ok().map(|b| format!("refs/heads/{b}"));
    // The checked-out branch goes through `reset --keep`, which refuses rather than overwrite
    // uncommitted changes; do it first so a refusal leaves everything untouched.
    if let Some(c) = entry
        .refs
        .iter()
        .find(|c| head.as_deref() == Some(c.name.as_str()))
        && let Some(before) = &c.before
    {
        if let Some(v) = &entry.how.via {
            ctx.run(&["reset", "--keep", "-q", v])?;
        }
        ctx.run(&["reset", entry.how.reset(), "-q", before])?;
    }
    let back: Vec<RefChange> = entry
        .refs
        .iter()
        .filter(|c| head.as_deref() != Some(c.name.as_str()))
        .map(RefChange::reversed)
        .collect();
    apply(ctx, &format!("undo {}", entry.label), &back)?;
    Ok(Vec::new())
}

/// Put an undone operation on the redo list, with refs that keep the commits it made: nothing else
/// may keep them now.
fn keep_for_redo(ctx: &RepoCtx, entry: &Entry) {
    let id = Running::of(ctx).new_id();
    let mut redo = entry.clone();
    redo.backup_refs = Vec::new();
    let made = entry.refs.iter().filter_map(|c| c.after.clone());
    for (i, after) in made.chain(entry.how.commits()).enumerate() {
        let name = format!("refs/git-manager/redo/{id}-{i}-{}", &after[..after.len().min(12)]);
        if ctx.run(&["update-ref", &name, &after]).is_ok() {
            redo.backup_refs.push(name);
        }
    }
    let mut list = load_redo(ctx);
    list.push(redo);
    while list.len() > MAX_ENTRIES {
        let old = list.remove(0);
        drop_backups(ctx, &old);
    }
    let _ = save_redo(ctx, &list);
}

/// Operations undone, newest last.
fn load_redo(ctx: &RepoCtx) -> Vec<Entry> {
    ctx.state_dir()
        .ok()
        .and_then(|d| read_json::<Vec<Entry>>(&d.join("redo.json")))
        .unwrap_or_default()
}

fn save_redo(ctx: &RepoCtx, entries: &[Entry]) -> Result<(), String> {
    write_json(&ctx.state_dir()?.join("redo.json"), &entries)
}

/// Forget the redo list: a new operation started from here.
fn clear_redo(ctx: &RepoCtx) {
    let list = load_redo(ctx);
    if list.is_empty() {
        return;
    }
    for e in &list {
        drop_backups(ctx, e);
    }
    let _ = save_redo(ctx, &[]);
}

/// The redo list, tidied: an undone operation whose refs are already back at their redone
/// values (a pull brought the merge back, say) leaves it, and once a ref has moved anywhere else
/// (a commit from the terminal, an older build of this app that does not know the list) nothing
/// on it can be redone safely, so the whole list goes, as when new work starts here. While
/// another action is changing the repository, what leaves the list is only left out of the answer:
/// that action may be half done.
fn redo_list(ctx: &RepoCtx) -> Vec<Entry> {
    let lane = ctx.try_write_lane();
    let forget = |e: &Entry| {
        if lane.is_some() {
            drop_backups(ctx, e);
        }
    };
    let mut list = load_redo(ctx);
    let before = list.len();
    while let Some(top) = list.last() {
        let at: Vec<Option<String>> = top.refs.iter().map(|c| ctx.rev(&c.name)).collect();
        if top.refs.iter().zip(&at).all(|(c, a)| *a == c.before) {
            break;
        }
        if !top.refs.is_empty() && top.refs.iter().zip(&at).all(|(c, a)| *a == c.after) {
            let done = list.pop().expect("checked above");
            forget(&done);
            continue;
        }
        for e in list.drain(..) {
            forget(&e);
        }
    }
    if lane.is_some() && list.len() != before {
        let _ = save_redo(ctx, &list);
    }
    list
}

/// Why the newest undone operation cannot be redone right now, if it cannot.
fn redo_blocker(ctx: &RepoCtx, entry: &Entry) -> Option<String> {
    let head = current_branch(ctx).ok().map(|b| format!("refs/heads/{b}"));
    for c in &entry.refs {
        if ctx.rev(&c.name) != c.before {
            return Some(format!(
                "{} has changed since \"{}\" was undone; redoing now would lose that work.",
                short(&c.name),
                entry.label
            ));
        }
        if let Some(branch) = c.name.strip_prefix("refs/heads/")
            && let Some(w) = crate::services::worktrees::checked_out_elsewhere(ctx, branch)
        {
            return Some(format!("{branch} is checked out in the worktree {}; redo it there.", w.path));
        }
        if c.after.is_none() && entry.how.restored.is_none() && head.as_deref() == Some(c.name.as_str()) {
            return Some(format!(
                "Redo would delete {}, which is checked out. Switch to another branch first.",
                short(&c.name)
            ));
        }
    }
    None
}

/// Label of the operation Redo would apply again, while it can.
pub fn redo_label(ctx: &RepoCtx) -> Option<String> {
    let list = redo_list(ctx);
    let entry = list.last()?;
    redo_blocker(ctx, entry).is_none().then(|| entry.label.clone())
}

/// Apply the newest undone operation again. Its entry goes back to the undo log first, so it
/// can be undone again.
pub fn redo_last(ctx: &RepoCtx) -> Result<String, String> {
    let _lane = ctx.write_lane();
    ensure_idle(ctx)?;
    let mut list = redo_list(ctx);
    let entry = list.last().cloned().ok_or("Nothing to redo.")?;
    if let Some(why) = redo_blocker(ctx, &entry) {
        return Err(why);
    }
    timeline::before(ctx);
    let running = Running::of(ctx);
    let id = running.new_id();
    if let Some(r) = &entry.how.restored {
        travel(ctx, &entry.label, &entry.refs, &r.from, &r.to)?;
        write_entry(ctx, &id, &entry.label, entry.refs.clone(), entry.how.clone(), false, false)?;
        timeline::after(ctx, &format!("Redo {}", entry.label), Some(&id));
        list.pop();
        drop_backups(ctx, &entry);
        save_redo(ctx, &list)?;
        return Ok(format!("Redid \"{}\"", entry.label));
    }
    running.ids().push(id.clone());
    let intent = Intent { ctx: ctx.clone(), id: id.clone(), again: true };
    write_entry(ctx, &id, &entry.label, entry.refs.clone(), entry.how.clone(), true, false)?;
    let head = current_branch(ctx).ok().map(|b| format!("refs/heads/{b}"));
    // The checked-out branch first, as Undo does: `reset --keep` refuses rather than overwrite.
    if let Some(c) = entry.refs.iter().find(|c| head.as_deref() == Some(c.name.as_str()))
        && let Some(after) = &c.after
        && let Err(e) = ctx.run(&["reset", entry.how.reset(), "-q", after])
    {
        let _ = intent.done();
        return Err(e);
    }
    let again: Vec<RefChange> =
        entry.refs.iter().filter(|c| head.as_deref() != Some(c.name.as_str())).cloned().collect();
    let applied = apply(ctx, &format!("redo {}", entry.label), &again);
    intent.done()?;
    applied?;
    if let Some(r) = entry.rewrite.clone() {
        note_rewrite(ctx, r)?;
    }
    list.pop();
    drop_backups(ctx, &entry);
    save_redo(ctx, &list)?;
    Ok(format!("Redid \"{}\"", entry.label))
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::checks::test_git::sh;
    use std::path::PathBuf;

    /// A repository with `main` at a second commit and `side` and `other` at the first.
    fn repo(name: &str) -> (PathBuf, String, String) {
        let dir = std::env::temp_dir().join(format!("git-manager-undo-{}-{name}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).unwrap();
        sh(&dir, &["init", "-q", "-b", "main"]);
        sh(&dir, &["commit", "-q", "--allow-empty", "-m", "first"]);
        let first = sh(&dir, &["rev-parse", "HEAD"]);
        sh(&dir, &["commit", "-q", "--allow-empty", "-m", "second"]);
        let second = sh(&dir, &["rev-parse", "HEAD"]);
        sh(&dir, &["branch", "side", &first]);
        sh(&dir, &["branch", "other", &first]);
        (dir, first, second)
    }

    // An action has the write lane when it uses these.

    fn intend(ctx: &RepoCtx, label: &str, changes: &[RefChange]) -> Result<Intent, String> {
        let _lane = ctx.write_lane();
        super::intend(ctx, label, changes)
    }

    fn apply(ctx: &RepoCtx, label: &str, changes: &[RefChange]) -> Result<(), String> {
        let _lane = ctx.write_lane();
        super::apply(ctx, label, changes)
    }

    fn move_refs(ctx: &RepoCtx, label: &str, changes: Vec<RefChange>) -> Result<(), String> {
        let _lane = ctx.write_lane();
        super::move_refs(ctx, label, changes)
    }

    fn side(first: &str, second: &str) -> RefChange {
        RefChange::branch("side", Some(first.into()), Some(second.into()))
    }

    #[test]
    fn an_entry_written_ahead_is_kept_when_the_app_stops_after_the_refs_moved() {
        let (dir, first, second) = repo("after");
        let ctx = RepoCtx::open(&dir);
        let intent = intend(&ctx, "Move side", &[side(&first, &second)]).unwrap();
        apply(&ctx, "Move side", &[side(&first, &second)]).unwrap();
        drop(intent); // the app stops before done()
        assert_eq!(last_label(&ctx).as_deref(), Some("Move side"));
        assert!(!read_log(&ctx)[0].pending, "settled on the first read");
        undo_last(&ctx).unwrap();
        assert_eq!(ctx.rev("refs/heads/side"), Some(first));
    }

    #[test]
    fn an_entry_written_ahead_goes_when_nothing_moved() {
        let (dir, first, second) = repo("before");
        let ctx = RepoCtx::open(&dir);
        let intent = intend(&ctx, "Move side", &[side(&first, &second)]).unwrap();
        assert!(!sh(&dir, &["for-each-ref", "refs/git-manager/undo"]).is_empty(), "the backup ref comes first");
        drop(intent); // the app stops before moving anything
        assert_eq!(last_label(&ctx), None);
        assert!(read_log(&ctx).is_empty());
        assert!(sh(&dir, &["for-each-ref", "refs/git-manager/undo"]).is_empty(), "its backup ref goes too");
    }

    #[test]
    fn a_half_done_operation_keeps_only_what_moved() {
        let (dir, first, second) = repo("half");
        let ctx = RepoCtx::open(&dir);
        let other = RefChange::branch("other", Some(first.clone()), Some(second.clone()));
        let intent = intend(&ctx, "Move both", &[side(&first, &second), other]).unwrap();
        apply(&ctx, "Move side", &[side(&first, &second)]).unwrap();
        intent.done().unwrap();
        let log = read_log(&ctx);
        assert_eq!(log[0].refs, vec![side(&first, &second)]);
        undo_last(&ctx).unwrap();
        assert_eq!(ctx.rev("refs/heads/side"), Some(first));
    }

    #[test]
    fn a_running_operation_is_left_alone_and_cannot_be_undone_yet() {
        let (dir, first, second) = repo("running");
        let ctx = RepoCtx::open(&dir);
        let intent = intend(&ctx, "Move side", &[side(&first, &second)]).unwrap();
        assert_eq!(last_label(&ctx), None, "a read meanwhile does not settle it");
        assert!(read_log(&ctx)[0].pending);
        assert!(undo_last(&ctx).unwrap_err().contains("still running"));
        apply(&ctx, "Move side", &[side(&first, &second)]).unwrap();
        intent.done().unwrap();
        assert_eq!(last_label(&ctx).as_deref(), Some("Move side"));
    }

    #[test]
    fn redo_applies_an_undone_operation_again_until_something_new_happens() {
        let (dir, first, second) = repo("redo");
        let ctx = RepoCtx::open(&dir);
        move_refs(&ctx, "Move side", vec![side(&first, &second)]).unwrap();
        undo_last(&ctx).unwrap();
        assert_eq!(redo_label(&ctx).as_deref(), Some("Move side"));
        redo_last(&ctx).unwrap();
        assert_eq!(ctx.rev("refs/heads/side"), Some(second.clone()));
        assert_eq!(redo_label(&ctx), None);
        assert_eq!(last_label(&ctx).as_deref(), Some("Move side"), "a redo can be undone again");
        undo_last(&ctx).unwrap();
        let other = RefChange::branch("other", Some(first.clone()), Some(second.clone()));
        move_refs(&ctx, "Move other", vec![other]).unwrap();
        assert_eq!(redo_label(&ctx), None, "something new clears redo");
    }

    #[test]
    fn redo_forgets_everything_once_a_branch_moved_elsewhere() {
        let (dir, first, second) = repo("redo-moved");
        let ctx = RepoCtx::open(&dir);
        move_refs(&ctx, "Move side", vec![side(&first, &second)]).unwrap();
        undo_last(&ctx).unwrap();
        sh(&dir, &["switch", "-q", "side"]);
        sh(&dir, &["commit", "-q", "--allow-empty", "-m", "from the terminal"]);
        assert_eq!(redo_label(&ctx), None);
        assert_eq!(redo_last(&ctx).unwrap_err(), "Nothing to redo.");
        assert!(load_redo(&ctx).is_empty());
        assert_eq!(sh(&dir, &["for-each-ref", "refs/git-manager/redo/"]), "", "its commits are let go");
    }

    #[test]
    fn redo_drops_what_came_back_some_other_way_and_keeps_the_rest() {
        // Undo two operations, then bring the older one back by hand (a pull, say).
        let (dir, first, second) = repo("redo-back");
        let ctx = RepoCtx::open(&dir);
        move_refs(&ctx, "Move side", vec![side(&first, &second)]).unwrap();
        let other = RefChange::branch("other", Some(first.clone()), Some(second.clone()));
        move_refs(&ctx, "Move other", vec![other]).unwrap();
        undo_last(&ctx).unwrap();
        undo_last(&ctx).unwrap();
        assert_eq!(redo_label(&ctx).as_deref(), Some("Move side"));
        sh(&dir, &["branch", "-f", "side", "main"]);
        assert_eq!(redo_label(&ctx).as_deref(), Some("Move other"), "Move side is back already");
        redo_last(&ctx).unwrap();
        assert_eq!(ctx.rev("refs/heads/other"), Some(second));
        assert_eq!(sh(&dir, &["for-each-ref", "refs/git-manager/redo/"]), "");
    }

    #[test]
    fn redo_keeps_the_undone_commits_alive() {
        let (dir, first, _) = repo("redo-alive");
        let ctx = RepoCtx::open(&dir);
        // A commit on no branch: once Undo moves side off it, only the redo list holds it.
        let made = sh(&dir, &["commit-tree", "-p", &first, "-m", "made", &format!("{first}^{{tree}}")]);
        move_refs(&ctx, "Move side", vec![side(&first, &made)]).unwrap();
        undo_last(&ctx).unwrap();
        sh(&dir, &["reflog", "expire", "--expire=now", "--all"]);
        sh(&dir, &["gc", "-q", "--prune=now"]);
        assert_eq!(sh(&dir, &["cat-file", "-t", &made]), "commit");
        redo_last(&ctx).unwrap();
        assert_eq!(ctx.rev("refs/heads/side"), Some(made));
        assert!(sh(&dir, &["for-each-ref", "refs/git-manager/redo"]).is_empty(), "its redo ref goes once redone");
    }

    #[test]
    fn actions_at_the_same_time_all_get_their_undo_entry() {
        let (dir, _, _) = repo("at-once");
        let ctx = RepoCtx::open(&dir);
        std::thread::scope(|s| {
            for i in 0..6 {
                let ctx = &ctx;
                s.spawn(move || {
                    let name = format!("new-{i}");
                    crate::services::rewrite::commits::create_branch(ctx, &name, "HEAD", false).unwrap();
                    last_label(ctx);
                });
            }
        });
        assert_eq!(read_log(&ctx).len(), 6);
        for _ in 0..6 {
            undo_last(&ctx).unwrap();
        }
        assert_eq!(sh(&dir, &["branch", "--list", "new-*"]), "");
    }

    #[test]
    fn a_look_during_another_action_changes_nothing() {
        let (dir, first, second) = repo("meanwhile");
        let ctx = RepoCtx::open(&dir);
        move_refs(&ctx, "Move side", vec![side(&first, &second)]).unwrap();
        undo_last(&ctx).unwrap();
        let _lane = ctx.write_lane();
        // Another action has moved side and not finished yet.
        sh(&dir, &["branch", "-f", "side", &sh(&dir, &["commit-tree", "-m", "x", "HEAD^{tree}"])]);
        let look = || std::thread::scope(|s| s.spawn(|| redo_label(&ctx)).join().unwrap());
        assert_eq!(look(), None);
        assert_eq!(load_redo(&ctx).len(), 1);
        sh(&dir, &["branch", "-f", "side", &first]);
        assert_eq!(look().as_deref(), Some("Move side"));
    }

    #[test]
    fn a_deleted_branch_comes_back() {
        let (dir, first, _) = repo("delete");
        let ctx = RepoCtx::open(&dir);
        crate::services::rewrite::commits::delete_branch(&ctx, "side").unwrap();
        assert_eq!(ctx.rev("refs/heads/side"), None);
        undo_last(&ctx).unwrap();
        assert_eq!(ctx.rev("refs/heads/side"), Some(first));
    }
}
