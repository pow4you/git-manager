//! Whose turn it is in a repository (backend rework, step 5). Every repository has one
//! [`Lanes`], shared by its linked worktrees, which share its refs and objects:
//!
//! - `writes`: one change at a time, in the order they came. An action that changes the
//!   repository takes a [`Turn`] for all of it, from its checks to its undo entry, so nothing
//!   moves between looking and changing.
//! - `fetches`: one fetch at a time. Fetches and pushes take long and only touch
//!   remote-tracking refs, so they do not hold up changes.
//! - `reads`: how many git processes read it at the same time.
//!
//! [`RepoCtx`](crate::core::repo_ctx::RepoCtx) has the methods (`write_lane`, `fetch_lane`) and
//! counts its own reads. A thread that needs both lanes takes the fetch lane first.

use std::collections::HashMap;
use std::marker::PhantomData;
use std::path::{Path, PathBuf};
use std::sync::{Arc, Condvar, Mutex, MutexGuard, PoisonError};
use std::thread::ThreadId;

/// A lock that is given out in the order it was asked for. The thread that has it may take it
/// again, so one action can be made of others.
#[derive(Default)]
pub struct Lane {
    state: Mutex<LaneState>,
    moved: Condvar,
}

#[derive(Default)]
struct LaneState {
    /// The ticket the next one to ask gets.
    next: u64,
    /// The ticket whose turn it is.
    serving: u64,
    /// The thread whose turn it is, and how often it took the lane.
    holder: Option<(ThreadId, usize)>,
}

impl Lane {
    fn state(&self) -> MutexGuard<'_, LaneState> {
        self.state.lock().unwrap_or_else(PoisonError::into_inner)
    }

    /// Wait for the turn; it lasts until the result is dropped.
    pub fn enter(self: &Arc<Self>) -> Turn {
        let me = std::thread::current().id();
        let mut state = self.state();
        match &mut state.holder {
            Some((thread, times)) if *thread == me => *times += 1,
            _ => {
                let ticket = state.next;
                state.next += 1;
                while state.serving != ticket {
                    state = self
                        .moved
                        .wait(state)
                        .unwrap_or_else(PoisonError::into_inner);
                }
                state.holder = Some((me, 1));
            }
        }
        self.turn()
    }

    /// The turn if the lane is free now (or already this thread's).
    pub fn try_enter(self: &Arc<Self>) -> Option<Turn> {
        let me = std::thread::current().id();
        let mut state = self.state();
        let free = state.next == state.serving;
        match &mut state.holder {
            Some((thread, times)) if *thread == me => *times += 1,
            None if free => {
                state.next += 1;
                state.holder = Some((me, 1));
            }
            _ => return None,
        }
        Some(self.turn())
    }

    /// Whether it is this thread's turn.
    pub fn is_mine(&self) -> bool {
        let me = std::thread::current().id();
        self.state().holder.is_some_and(|(thread, _)| thread == me)
    }

    fn turn(self: &Arc<Self>) -> Turn {
        Turn {
            lane: self.clone(),
            after: None,
            _this_thread: PhantomData,
        }
    }
}

/// A turn in a [`Lane`]; dropping it lets the next one in, also when the work panicked. It stays
/// on the thread that took it.
#[must_use = "the turn ends when this is dropped"]
pub struct Turn {
    lane: Arc<Lane>,
    /// See [`Turn::then`].
    after: Option<Box<dyn FnOnce()>>,
    _this_thread: PhantomData<*const ()>,
}

impl Turn {
    /// Run `after` once the next one is let in. Not when the thread had the lane before this
    /// turn: then the action is not over yet, and the turn it began with counts.
    pub fn then(mut self, after: impl FnOnce() + 'static) -> Self {
        self.after = Some(Box::new(after));
        self
    }
}

impl Drop for Turn {
    fn drop(&mut self) {
        let mut state = self.lane.state();
        if let Some((_, times)) = &mut state.holder {
            *times -= 1;
            if *times == 0 {
                state.holder = None;
                state.serving += 1;
                self.lane.moved.notify_all();
                drop(state);
                if let Some(after) = self.after.take() {
                    after();
                }
            }
        }
    }
}

/// How many may do something at the same time. Held only while one git process runs, never while
/// waiting for something else, so it cannot lock up.
pub struct Limit {
    free: Mutex<usize>,
    freed: Condvar,
}

impl Limit {
    /// At most `most` at the same time.
    pub fn new(most: usize) -> Self {
        Self {
            free: Mutex::new(most.max(1)),
            freed: Condvar::new(),
        }
    }

    /// Wait for a place; it is kept until the result is dropped.
    pub fn enter(&self) -> Place<'_> {
        let mut free = self.free.lock().unwrap_or_else(PoisonError::into_inner);
        while *free == 0 {
            free = self
                .freed
                .wait(free)
                .unwrap_or_else(PoisonError::into_inner);
        }
        *free -= 1;
        Place(self)
    }
}

/// A place in a [`Limit`].
#[must_use = "the place is given back when this is dropped"]
pub struct Place<'a>(&'a Limit);

impl Drop for Place<'_> {
    fn drop(&mut self) {
        *self.0.free.lock().unwrap_or_else(PoisonError::into_inner) += 1;
        self.0.freed.notify_one();
    }
}

/// How many git processes read one repository at the same time: as many as the computer has
/// cores, but no more than it helps with (measured with `--bench`, see PLAN.md).
fn reads_at_once() -> usize {
    std::thread::available_parallelism()
        .map_or(4, usize::from)
        .clamp(4, 8)
}

/// The lanes of one repository.
pub struct Lanes {
    /// Changes: one at a time, in order.
    pub writes: Arc<Lane>,
    /// Fetches: one at a time.
    pub fetches: Arc<Lane>,
    /// Git processes that read.
    pub reads: Limit,
}

impl Default for Lanes {
    fn default() -> Self {
        Self {
            writes: Arc::default(),
            fetches: Arc::default(),
            reads: Limit::new(reads_at_once()),
        }
    }
}

/// The lanes of every repository, by the git dir its worktrees share (in
/// [`Shared`](crate::core::shared::Shared)).
#[derive(Default)]
pub struct AllLanes(Mutex<HashMap<PathBuf, Arc<Lanes>>>);

impl AllLanes {
    /// The lanes of the repository whose shared git dir is `dir`.
    pub fn of(&self, dir: PathBuf) -> Arc<Lanes> {
        let mut all = self.0.lock().unwrap_or_else(PoisonError::into_inner);
        all.entry(dir).or_default().clone()
    }
}

/// The git dir that `folder`'s repository shares with its linked worktrees, found by looking at
/// the files: this runs before every git call, so it must not need one. `None` when `folder` is
/// in no repository.
pub fn shared_git_dir(folder: &Path) -> Option<PathBuf> {
    std::fs::canonicalize(git_dirs(folder)?.1).ok()
}

/// `folder`'s own git dir and the one it shares with its linked worktrees, the same one unless
/// `folder` is in a linked worktree. Found by looking at the files, without git.
pub fn git_dirs(folder: &Path) -> Option<(PathBuf, PathBuf)> {
    let git_dir = folder.ancestors().find_map(|dir| {
        let dot_git = dir.join(".git");
        if dot_git.is_dir() {
            return Some(dot_git);
        }
        // A linked worktree or a submodule: a file that says where its git dir is.
        if let Ok(text) = std::fs::read_to_string(&dot_git) {
            return Some(dir.join(text.strip_prefix("gitdir:")?.trim()));
        }
        // A bare repository.
        (dir.join("HEAD").is_file() && dir.join("objects").is_dir()).then(|| dir.to_path_buf())
    })?;
    let shared = match std::fs::read_to_string(git_dir.join("commondir")) {
        Ok(up) => git_dir.join(up.trim()),
        Err(_) => git_dir.clone(),
    };
    Some((git_dir, shared))
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::checks::test_git::sh;
    use std::sync::atomic::{AtomicUsize, Ordering};
    use std::time::Duration;

    /// Wait until `n` have asked for a turn (the one whose turn it is counts).
    fn until_asked(lane: &Lane, n: u64) {
        while lane.state().next < n {
            std::thread::sleep(Duration::from_millis(1));
        }
    }

    #[test]
    fn turns_come_in_the_order_they_were_asked_for() {
        let (lane, order) = (Arc::<Lane>::default(), Mutex::new(Vec::new()));
        std::thread::scope(|s| {
            let first = lane.enter();
            for i in 0..8 {
                let (lane, order) = (&lane, &order);
                s.spawn(move || {
                    let _turn = lane.enter();
                    order.lock().unwrap().push(i);
                });
                until_asked(lane, i + 2);
            }
            assert!(order.lock().unwrap().is_empty());
            drop(first);
        });
        assert_eq!(*order.lock().unwrap(), (0..8).collect::<Vec<_>>());
    }

    #[test]
    fn the_holder_may_take_it_again_and_others_wait_for_all_of_it() {
        let lane = Arc::<Lane>::default();
        let outer = lane.enter();
        let inner = lane.enter();
        let again = lane.try_enter().unwrap();
        assert!(lane.is_mine());
        let taken =
            || std::thread::scope(|s| s.spawn(|| lane.try_enter().is_none()).join().unwrap());
        drop((inner, again));
        assert!(taken());
        drop(outer);
        assert!(!taken());
        assert!(!lane.is_mine());
        assert!(lane.try_enter().is_some());
    }

    #[test]
    fn work_that_panics_gives_its_turn_and_place_back() {
        let (lane, limit) = (Arc::<Lane>::default(), Limit::new(1));
        let panicked = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| {
            let (_turn, _place) = (lane.enter(), limit.enter());
            panic!("on purpose");
        }));
        assert!(panicked.is_err());
        assert!(lane.try_enter().is_some());
        drop(limit.enter());
    }

    #[test]
    fn a_limit_lets_only_so_many_in() {
        let (limit, now, most) = (Limit::new(3), AtomicUsize::new(0), AtomicUsize::new(0));
        std::thread::scope(|s| {
            for _ in 0..12 {
                s.spawn(|| {
                    let _place = limit.enter();
                    most.fetch_max(now.fetch_add(1, Ordering::SeqCst) + 1, Ordering::SeqCst);
                    std::thread::sleep(Duration::from_millis(5));
                    now.fetch_sub(1, Ordering::SeqCst);
                });
            }
        });
        assert!(most.load(Ordering::SeqCst) <= 3);
        assert_eq!(*limit.free.lock().unwrap(), 3);
    }

    #[test]
    fn worktrees_share_their_repositorys_git_dir() {
        let root = std::env::temp_dir().join(format!("git-manager-lanes-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&root);
        let (repo, linked, bare) = (root.join("repo"), root.join("linked"), root.join("bare"));
        std::fs::create_dir_all(repo.join("deep/er")).unwrap();
        sh(&repo, &["init", "-q", "-b", "main"]);
        let commit = [
            "-c",
            "user.name=T",
            "-c",
            "user.email=t@example.invalid",
            "commit",
            "-q",
            "--allow-empty",
            "-m",
            "first",
        ];
        sh(&repo, &commit);
        sh(
            &repo,
            &[
                "worktree",
                "add",
                "-q",
                linked.to_str().unwrap(),
                "-b",
                "other",
            ],
        );
        sh(&root, &["init", "-q", "--bare", bare.to_str().unwrap()]);
        let real = |p: PathBuf| Some(std::fs::canonicalize(p).unwrap());
        assert_eq!(shared_git_dir(&repo), real(repo.join(".git")));
        assert_eq!(
            shared_git_dir(&repo.join("deep/er")),
            real(repo.join(".git"))
        );
        assert_eq!(shared_git_dir(&linked), real(repo.join(".git")));
        assert_eq!(shared_git_dir(&bare), real(bare.clone()));
        assert_eq!(shared_git_dir(&root.join("nothing")), None);
        let _ = std::fs::remove_dir_all(&root);
    }
}
