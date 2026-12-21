//! The services (backend rework, step 3): one per group of backend functions, the same groups
//! as `src/gateway/` and `src/viewmodels/` in the frontend. A service owns its group's work and
//! state, and gets what it needs passed in: the repository as a [`RepoCtx`], and later the
//! store. It keeps no process-wide statics.
//!
//! A group with no state of its own is a module of functions that take a `&RepoCtx` (`tags`,
//! `worktrees`). A group with state gets a struct here (`queue`,
//! `accounts`: their config dir).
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
use accounts::Accounts;
use queue::Queue;

/// Everything the commands reach: the open repositories' contexts and the services with state.
pub struct AppServices {
    repos: Mutex<HashMap<PathBuf, RepoCtx>>,
    /// The services with files in the app's config dir; none when that dir cannot be found.
    in_config: Option<InConfig>,
}

/// The services that keep their state in the app's config dir.
struct InConfig {
    accounts: Accounts,
    queue: Queue,
}

impl AppServices {
    /// The services of the app, in its config dir (the one the headless `--run-queue` mode
    /// uses too).
    pub fn new() -> Self {
        Self {
            repos: Mutex::default(),
            in_config: queue::config_dir_without_app().map(|dir| InConfig {
                accounts: Accounts::new(&dir),
                queue: Queue::new(dir),
            }),
        }
    }

    /// For tests: the services in `config_dir`, without a Windows scheduled task.
    #[cfg(test)]
    pub fn with_config_dir(config_dir: impl Into<PathBuf>) -> Self {
        let dir = config_dir.into();
        Self {
            repos: Mutex::default(),
            in_config: Some(InConfig {
                accounts: Accounts::new(&dir),
                queue: Queue::new(dir).without_scheduler(),
            }),
        }
    }

    fn in_config(&self) -> Result<&InConfig, String> {
        self.in_config
            .as_ref()
            .ok_or_else(|| "The app's config folder could not be found.".into())
    }

    /// The saved profiles.
    pub fn accounts(&self) -> Result<Accounts, String> {
        Ok(self.in_config()?.accounts.clone())
    }

    /// The queue of timed pushes and commits.
    pub fn queue(&self) -> Result<Queue, String> {
        Ok(self.in_config()?.queue.clone())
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
