//! Noticing what happens to the open repository between the app's own operations. Every look at
//! it ([`crate::services::sync::look`]) ends here: refs that moved become a point at once, and
//! uncommitted work once it has been left alone for a while.

use std::collections::HashMap;
use std::path::PathBuf;
use std::sync::{Mutex, MutexGuard, PoisonError};
use std::time::{Duration, Instant};

use super::{Why, record, report};
use crate::core::refs::fingerprint;
use crate::core::repo_ctx::RepoCtx;

/// How long the files must have been left alone before their snapshot is made.
const QUIET: Duration = Duration::from_secs(if cfg!(test) { 1 } else { 10 });
/// The least time between two of those snapshots.
const GAP: Duration = Duration::from_secs(if cfg!(test) { 2 } else { 60 });
/// How long to wait when an operation is running.
const BUSY: Duration = Duration::from_millis(500);

/// What is remembered of each repository while the app runs, by path.
#[derive(Default)]
struct Recorder(Mutex<HashMap<PathBuf, Seen>>);

#[derive(Default)]
struct Seen {
    /// The refs at the last point.
    refs: Option<u64>,
    /// The files changed at this time and have no snapshot yet; a thread waits for them.
    changed: Option<Instant>,
    /// When the last snapshot was made.
    made: Option<Instant>,
    /// The window hears next of something the app did.
    app: bool,
}

impl Recorder {
    fn all(&self) -> MutexGuard<'_, HashMap<PathBuf, Seen>> {
        self.0.lock().unwrap_or_else(PoisonError::into_inner)
    }
}

/// The window is about to hear of a look, and [`looked`] follows: it may ask about what moved before
/// that is noted.
pub fn looking(ctx: &RepoCtx, app: bool) {
    ctx.shared::<Recorder>().all().entry(ctx.path().to_path_buf()).or_default().app = app;
}

/// Note the refs that moved since the last point now, for an answer that depends on it. Nothing
/// happens while an operation runs.
pub fn catch_up(ctx: &RepoCtx) {
    let refs = fingerprint(ctx);
    let (known, app) = {
        let recorder = ctx.shared::<Recorder>();
        let mut all = recorder.all();
        let seen = all.entry(ctx.path().to_path_buf()).or_default();
        (seen.refs, seen.app)
    };
    if refs.is_none() || refs == known {
        return;
    }
    if let Some(_lane) = ctx.try_write_lane() {
        report(record(ctx, Why::Seen { app }));
        ctx.shared::<Recorder>().all().entry(ctx.path().to_path_buf()).or_default().refs = refs;
    }
}

/// The repository was looked at. `app`: because of something the app did.
pub fn looked(ctx: &RepoCtx, app: bool) {
    let refs = fingerprint(ctx);
    let known = ctx.shared::<Recorder>().all().entry(ctx.path().to_path_buf()).or_default().refs;
    if refs.is_some() && refs != known {
        // While an operation runs it makes the points itself, and another look follows it.
        if let Some(_lane) = ctx.try_write_lane() {
            report(record(ctx, Why::Seen { app }));
            ctx.shared::<Recorder>().all().entry(ctx.path().to_path_buf()).or_default().refs = refs;
        }
        return;
    }
    let recorder = ctx.shared::<Recorder>();
    let waiting = recorder
        .all()
        .entry(ctx.path().to_path_buf())
        .or_default()
        .changed
        .replace(Instant::now())
        .is_some();
    if !waiting {
        let ctx = ctx.clone();
        std::thread::spawn(move || wait(&ctx));
    }
}

/// Make the snapshot once the files are left alone.
fn wait(ctx: &RepoCtx) {
    let recorder = ctx.shared::<Recorder>();
    loop {
        let left = {
            let mut all = recorder.all();
            let Some(seen) = all.get_mut(ctx.path()) else { return };
            let Some(changed) = seen.changed else { return };
            let due = (changed + QUIET).max(seen.made.map_or(changed, |m| m + GAP));
            due.saturating_duration_since(Instant::now())
        };
        if !left.is_zero() {
            std::thread::sleep(left);
            continue;
        }
        let Some(_lane) = ctx.try_write_lane() else {
            std::thread::sleep(BUSY);
            continue;
        };
        // Taken before the files are read: what changes meanwhile gets the next snapshot.
        if let Some(seen) = recorder.all().get_mut(ctx.path()) {
            seen.changed = None;
            seen.made = Some(Instant::now());
        }
        if ctx.path().exists() {
            report(record(ctx, Why::Seen { app: false }));
        }
        return;
    }
}
