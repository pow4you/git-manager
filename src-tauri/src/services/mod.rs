//! The services (backend rework, step 3): one per group of backend functions, the same groups
//! as `src/gateway/` and `src/viewmodels/` in the frontend. A service owns its group's work and
//! state, and gets what it needs passed in: the repository as a [`RepoCtx`], and later the
//! store. It keeps no process-wide statics.
//!
//! Most groups are functions that take a `&RepoCtx` (`tags`, `worktrees`). What a group remembers
//! while the app runs is a struct of its own that it reaches through the context (`undo`,
//! `history`; see [`crate::core::shared`]). A group whose state is not about repositories gets a
//! struct here, in [`AppServices`] (`queue`, `accounts`: their config dir), which the app keeps as
//! Tauri managed state and the commands reach with `State<'_, AppServices>`.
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

use std::path::Path;
#[cfg(test)]
use std::path::PathBuf;

use crate::repo_ctx::{Contexts, RepoCtx};
use accounts::Accounts;
use app::settings::Settings;
use queue::Queue;
use sync::watch::RepoWatcher;

/// Everything the commands reach: the open repositories' contexts and the services with state.
pub struct AppServices {
    contexts: Contexts,
    /// Watches the open repository's files.
    watcher: RepoWatcher,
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
        let contexts = Contexts::default();
        Self {
            in_config: queue::config_dir_without_app().map(|dir| InConfig {
                accounts: Accounts::new(&dir),
                queue: Queue::new(dir, contexts.clone()),
            }),
            contexts,
            watcher: RepoWatcher::default(),
        }
    }

    /// For tests: the services in `config_dir`, without a Windows scheduled task.
    #[cfg(test)]
    pub fn with_config_dir(config_dir: impl Into<PathBuf>) -> Self {
        let dir = config_dir.into();
        let contexts = Contexts::default();
        Self {
            in_config: Some(InConfig {
                accounts: Accounts::new(&dir),
                queue: Queue::new(dir, contexts.clone()).without_scheduler(),
            }),
            contexts,
            watcher: RepoWatcher::default(),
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

    /// The watcher of the open repository.
    pub fn watcher(&self) -> RepoWatcher {
        self.watcher.clone()
    }

    /// The context of the repository at `path`, the same one every time (see [`Contexts`]).
    pub fn repo(&self, path: impl AsRef<Path>) -> RepoCtx {
        self.contexts.get(path)
    }

    /// Use the parts of the settings the services follow: each repository's branching rules and
    /// the kinds of self-hosted forges. On start and after every load or save.
    pub fn use_settings(&self, settings: &Settings) {
        branches::branching::install(&self.anywhere(), &settings.repo_branching);
        forge::install_rules(&settings.forge_hosts);
    }

    /// A context for git calls that need no repository.
    pub fn anywhere(&self) -> RepoCtx {
        self.contexts.anywhere()
    }
}
