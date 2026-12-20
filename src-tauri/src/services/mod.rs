//! The services (backend rework, step 3): one per group of backend functions, the same groups
//! as `src/gateway/` and `src/viewmodels/` in the frontend. A service owns its group's work and
//! state, and gets what it needs passed in: the repository as a [`RepoCtx`], and later the
//! store. It keeps no process-wide statics.
//!
//! A group with no state of its own is a module of functions that take a `&RepoCtx` (`tags`,
//! `worktrees`). A group with state gets a struct here (`queue`: its config dir).
//! A group with state gets a struct here, in [`AppServices`], which the app keeps as Tauri managed
//! state and the commands reach with `State<'_, AppServices>`.
//!
//! Every group has its folder here (see `README.md`). A group not converted yet is still functions
//! on paths, which the rest of the crate reaches by their old names (`crate::graph`, see `lib.rs`).

pub mod accounts;
pub mod app;
pub mod branches;
pub mod changes;
pub mod forge;
pub mod history;
pub mod queue;
pub mod repositories;
pub mod rewrite;
pub mod sync;
pub mod tags;
pub mod undo;
pub mod worktrees;

use std::collections::HashMap;
use std::path::{Path, PathBuf};
use std::sync::Mutex;

use crate::repo_ctx::RepoCtx;
use queue::Queue;

/// Everything the commands reach: the open repositories' contexts and the services with state.
pub struct AppServices {
    repos: Mutex<HashMap<PathBuf, RepoCtx>>,
    /// The queue in the app's config dir; none when that dir cannot be found.
    queue: Option<Queue>,
}

impl AppServices {
    /// The services of the app, with the queue in its config dir (the one the headless
    /// `--run-queue` mode uses too).
    pub fn new() -> Self {
        Self {
            repos: Mutex::default(),
            queue: queue::config_dir_without_app().map(Queue::new),
        }
    }

    /// For tests: the queue in `config_dir`, without a Windows scheduled task.
    #[cfg(test)]
    pub fn with_config_dir(config_dir: impl Into<PathBuf>) -> Self {
        Self {
            repos: Mutex::default(),
            queue: Some(Queue::new(config_dir).without_scheduler()),
        }
    }

    /// The queue of timed pushes and commits.
    pub fn queue(&self) -> Result<Queue, String> {
        self.queue
            .clone()
            .ok_or_else(|| "The app's config folder could not be found.".into())
    }

    /// The context of the repository at `path`: made the first time, then shared, so what it
    /// looked up (its git dir, its state folder) is looked up once per session.
    pub fn repo(&self, path: impl AsRef<Path>) -> RepoCtx {
        let path = path.as_ref();
        let mut repos = self.repos.lock().unwrap_or_else(|e| e.into_inner());
        repos
            .entry(path.to_path_buf())
            .or_insert_with(|| RepoCtx::open(path))
            .clone()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_repository_gets_one_context() {
        let services = AppServices::new();
        let a = services.repo("/work/a");
        let again = services.repo("/work/a");
        let b = services.repo("/work/b");
        assert_eq!(a.path(), again.path());
        assert!(a.shares_lookups_with(&again));
        assert!(!a.shares_lookups_with(&b));
    }
}
