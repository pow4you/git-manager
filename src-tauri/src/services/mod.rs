//! The services (backend rework, step 3): one per group of backend functions, the same groups
//! as `src/gateway/` and `src/viewmodels/` in the frontend. A service owns its group's work and
//! state, and gets what it needs passed in: the repository as a [`RepoCtx`], and later the
//! store. It keeps no process-wide statics.
//!
//! A group with no state of its own is a module of functions that take a `&RepoCtx` (`tags`,
//! `worktrees`).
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

/// Everything the commands reach: the open repositories' contexts and the services with state.
#[derive(Default)]
pub struct AppServices {
    repos: Mutex<HashMap<PathBuf, RepoCtx>>,
}

impl AppServices {
    pub fn new() -> Self {
        Self::default()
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
