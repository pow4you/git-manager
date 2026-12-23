//! Looking at a repository again (backend rework, step 7): what the window shows of it is asked
//! of git whenever it may have changed, and the window is told which version of each part is the
//! true one. It loads only the parts it has another version of, from `cache.db`.
//!
//! Three things set off a look at the open repository:
//! - the app changed something, or fetched or pushed ([`touched`]);
//! - something changed outside the app ([`outside`], from the watcher);
//! - the window asks ([`now`]): a repository opens, or the window gets the focus.
//!
//! There is one look at a time for each repository. What happens during one is covered by the
//! next, and only then the window is told, so it never shows half of an action. When an action
//! has more to do once its result is on screen, the window waits with [`settled`].

use std::collections::{BTreeMap, HashMap};
use std::panic::{AssertUnwindSafe, catch_unwind};
use std::path::PathBuf;
use std::sync::{Arc, Condvar, Mutex, MutexGuard, PoisonError};

use serde::Serialize;

use super::STASHES;
use super::watch::{Change, RepoWatcher, Watched};
use crate::core::redact;
use crate::core::refs::fingerprint;
use crate::core::repo_ctx::RepoCtx;
use crate::core::touched::{self as app, Touched};
use crate::services::branches::BRANCHES;
use crate::services::changes::STATUS;
use crate::services::history::graph::GRAPH;
use crate::services::rewrite::reshape::OPERATION;
use crate::services::undo::timeline::recorder as timeline;

/// The version of the true answer, by domain (see [`crate::core::saved`]). 0 when git could not
/// say or the answer was not saved: asking for it tells.
pub type Versions = BTreeMap<&'static str, u64>;

/// What came of the looks so far.
#[derive(Serialize, Clone, Debug, PartialEq)]
pub struct Looked {
    /// Counts the looks at this repository: the window may hear of the same one twice, as the
    /// event and as the answer it waited for.
    pub look: u64,
    /// The parts git was asked about, also those that are as before.
    pub versions: Versions,
}

/// Git was asked again. The app sends it as the `state-changed` event.
#[derive(Serialize, Clone, Debug, PartialEq)]
pub struct StateChanged {
    /// The open repository, as the window named it.
    pub repo: String,
    #[serde(flatten)]
    pub looked: Looked,
}

type Tell = Arc<dyn Fn(StateChanged) + Send + Sync>;

/// What is looked at while the app runs.
#[derive(Default)]
struct Looks {
    /// The repository the window shows; only its changes are followed.
    open: Mutex<Option<RepoCtx>>,
    /// By path.
    repos: Mutex<HashMap<PathBuf, Arc<Look>>>,
    /// Tells the window.
    tell: Mutex<Option<Tell>>,
}

/// The looks at one repository.
#[derive(Default)]
struct Look {
    state: Mutex<State>,
    looked: Condvar,
}

#[derive(Default)]
struct State {
    /// How often a look was asked for, and how many of those are done.
    asked: u64,
    done: u64,
    /// What the next look is for.
    due: Due,
    /// A thread is looking.
    running: bool,
    /// The refs when the last look at everything began.
    refs: Option<u64>,
    /// What the looks found.
    versions: Versions,
}

/// What may have changed.
#[derive(Default, Clone, Copy)]
struct Due {
    everything: bool,
    /// Perhaps the refs: then everything, else not.
    refs: bool,
    /// Files, the index or an operation in progress.
    files: bool,
    /// Because of something the app did.
    app: bool,
}

/// Follow what the app does to the open repository, and call `tell` after every look.
pub fn start(ctx: &RepoCtx, tell: impl Fn(StateChanged) + Send + Sync + 'static) {
    *lock(&ctx.shared::<Looks>().tell) = Some(Arc::new(tell));
    app::listen(ctx, touched);
}

/// The window shows this repository: follow what the app does to it, and what `watcher` sees; it
/// says how much that is. An error leaves the watcher out.
pub fn follow(watcher: &RepoWatcher, ctx: &RepoCtx) -> Result<Watched, String> {
    *lock(&ctx.shared::<Looks>().open) = Some(ctx.clone());
    let shown = ctx.clone();
    watcher.start(ctx, move |change| outside(&shown, &change))
}

/// The window shows no repository.
pub fn follow_none(watcher: &RepoWatcher, anywhere: &RepoCtx) {
    *lock(&anywhere.shared::<Looks>().open) = None;
    watcher.stop();
}

/// The app did something in `ctx`, which may be another worktree of the open repository.
fn touched(ctx: &RepoCtx, what: Touched) {
    let open = lock(&ctx.shared::<Looks>().open).clone();
    let Some(open) = open.filter(|o| o.same_repository(ctx)) else {
        return;
    };
    ask(
        &open,
        Due {
            everything: what == Touched::Changed,
            refs: what == Touched::Synced,
            files: false,
            app: true,
        },
    );
}

/// Something changed outside the app, or it is the watcher's echo of what the app did: then the
/// refs are the ones of the last look, and only the files are looked at.
fn outside(ctx: &RepoCtx, change: &Change) {
    ask(
        ctx,
        Due {
            everything: false,
            refs: change.refs,
            files: change.refs || change.worktree,
            app: false,
        },
    );
}

/// Look at everything now, and give what it found.
pub fn now(ctx: &RepoCtx) -> Looked {
    let due = Due {
        everything: true,
        ..Due::default()
    };
    let number = ask(ctx, due);
    of(ctx).wait(number)
}

/// Wait until everything the app did has been looked at, and give what was found.
pub fn settled(ctx: &RepoCtx) -> Looked {
    let look = of(ctx);
    let asked = lock(&look.state).asked;
    let looked = look.wait(asked);
    // The app tells about all it does; this is for a ref that moved some other way.
    let refs = lock(&look.state).refs;
    if refs.is_some() && refs == fingerprint(ctx) {
        looked
    } else {
        now(ctx)
    }
}

/// The looks at `ctx`.
fn of(ctx: &RepoCtx) -> Arc<Look> {
    let looks = ctx.shared::<Looks>();
    let mut repos = lock(&looks.repos);
    repos.entry(ctx.path().to_path_buf()).or_default().clone()
}

/// Have `due` looked at in the background. Gives the number to wait for.
fn ask(ctx: &RepoCtx, due: Due) -> u64 {
    let look = of(ctx);
    let mut state = lock(&look.state);
    state.due.everything |= due.everything;
    state.due.refs |= due.refs;
    state.due.files |= due.files;
    state.due.app |= due.app;
    state.asked += 1;
    if !state.running {
        state.running = true;
        let (look, ctx) = (look.clone(), ctx.clone());
        std::thread::spawn(move || look.run(&ctx));
    }
    state.asked
}

impl Look {
    /// Wait until the look with this number is done, and give what all of them found.
    fn wait(&self, number: u64) -> Looked {
        let mut state = lock(&self.state);
        while state.done < number {
            state = self
                .looked
                .wait(state)
                .unwrap_or_else(PoisonError::into_inner);
        }
        Looked {
            look: state.done,
            versions: state.versions.clone(),
        }
    }

    /// Look until nothing is asked for any more, then tell the window.
    fn run(&self, ctx: &RepoCtx) {
        let mut news = Versions::new();
        let mut app = false;
        let look = loop {
            let (number, due, last) = {
                let mut state = lock(&self.state);
                (state.asked, std::mem::take(&mut state.due), state.refs)
            };
            // Taken before git is asked: what moves later sets off the next look.
            let refs = fingerprint(ctx);
            let everything = due.everything || (due.refs && (refs.is_none() || refs != last));
            let found = match (everything, due.files) {
                (true, _) => look_at(ctx, &EVERYTHING),
                (false, true) => look_at(ctx, &FILES),
                (false, false) => Versions::new(),
            };
            news.extend(&found);
            app |= due.app;
            let mut state = lock(&self.state);
            if everything {
                state.refs = refs;
            }
            state.versions.extend(&found);
            state.done = number;
            self.looked.notify_all();
            if state.asked == number {
                state.running = false;
                break number;
            }
        };
        if news.is_empty() {
            return;
        }
        timeline::looking(ctx, app);
        let tell = lock(&ctx.shared::<Looks>().tell).clone();
        if let Some(tell) = tell {
            tell(StateChanged {
                repo: ctx.path().to_string_lossy().into_owned(),
                looked: Looked {
                    look,
                    versions: news,
                },
            });
        }
        timeline::looked(ctx, app);
    }
}

/// A part of what the window shows: its domain, and asking git for the version of now.
type Part = (&'static str, fn(&RepoCtx) -> Result<u64, String>);

const STATUS_PART: Part = (STATUS.domain, |ctx| Ok(STATUS.now(ctx)?.version));
const OPERATION_PART: Part = (OPERATION.domain, |ctx| Ok(OPERATION.now(ctx)?.version));

const EVERYTHING: [Part; 5] = [
    (BRANCHES.domain, |ctx| Ok(BRANCHES.now(ctx)?.version)),
    (GRAPH.domain, |ctx| Ok(GRAPH.now(ctx)?.version)),
    STATUS_PART,
    OPERATION_PART,
    (STASHES.domain, |ctx| Ok(STASHES.now(ctx)?.version)),
];

/// The parts that change with the files and the index alone.
const FILES: [Part; 2] = [STATUS_PART, OPERATION_PART];

/// Ask git about these parts at the same time. A part it cannot say gets version 0.
fn look_at(ctx: &RepoCtx, parts: &[Part]) -> Versions {
    let ask = |(domain, now): Part| {
        let version = match catch_unwind(AssertUnwindSafe(|| now(ctx))) {
            Ok(Ok(version)) => version,
            Ok(Err(e)) => {
                let e = redact::secrets(&e);
                log::warn!("could not look at the {domain} again: {e}");
                0
            }
            // The panic hook logged it.
            Err(_) => 0,
        };
        (domain, version)
    };
    std::thread::scope(|s| {
        let all: Vec<_> = parts.iter().map(|p| s.spawn(move || ask(*p))).collect();
        all.into_iter().filter_map(|t| t.join().ok()).collect()
    })
}

fn lock<T>(m: &Mutex<T>) -> MutexGuard<'_, T> {
    m.lock().unwrap_or_else(PoisonError::into_inner)
}
