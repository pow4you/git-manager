//! Hearing that this app changed a repository (backend rework, step 7), so that what the window
//! shows is looked at again without any action asking for it. [`RepoCtx`] tells: when the turn
//! that [`RepoCtx::write_lane`] gave ends, and after every fetch and push. Not when a turn from
//! [`RepoCtx::try_write_lane`] ends: reads take it to clean up, and would set off the next look.

use std::sync::{Arc, Mutex, PoisonError};

use crate::core::repo_ctx::RepoCtx;

/// What the app did to a repository.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Touched {
    /// An action ended: anything may be different.
    Changed,
    /// A fetch or a push ended: refs may have moved, the work tree is as it was.
    Synced,
}

type Hear = Arc<dyn Fn(&RepoCtx, Touched) + Send + Sync>;

#[derive(Default)]
struct Listener(Mutex<Option<Hear>>);

/// Call `hear` with everything the app does from here on, on the thread that did it: it must be
/// quick.
pub fn listen(ctx: &RepoCtx, hear: impl Fn(&RepoCtx, Touched) + Send + Sync + 'static) {
    *lock(&ctx.shared::<Listener>().0) = Some(Arc::new(hear));
}

/// Tell the listener, if there is one.
pub(super) fn tell(ctx: &RepoCtx, what: Touched) {
    let hear = lock(&ctx.shared::<Listener>().0).clone();
    if let Some(hear) = hear {
        hear(ctx, what);
    }
}

fn lock<T>(m: &Mutex<T>) -> std::sync::MutexGuard<'_, T> {
    m.lock().unwrap_or_else(PoisonError::into_inner)
}
