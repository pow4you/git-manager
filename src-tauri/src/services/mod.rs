//! The services (backend rework, step 3): one per group of backend functions, the same groups
//! as `src/gateway/` and `src/viewmodels/` in the frontend. A service owns its group's work and
//! state, and gets what it needs passed in: the repository as a [`RepoCtx`], and later the
//! store. It keeps no process-wide statics.
//!
//! Most groups are functions that take a `&RepoCtx` (`tags`, `worktrees`). What a group remembers
//! while the app runs is a struct of its own that it reaches through the context (`undo`,
//! `history`; see [`crate::core::shared`]). A group whose state is not about repositories gets a
//! struct here, in [`AppServices`] (`app`, `accounts`, `repositories`, `queue`: their files in
//! the config dir; `sync`: the watcher), which the app keeps as Tauri managed state and the
//! commands reach with `State<'_, AppServices>`.
//!
//! Every group has its folder here (see `README.md`).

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

use std::path::{Path, PathBuf};

use crate::core::repo_ctx::{Contexts, RepoCtx};
use accounts::Accounts;
use app::{Application, settings::Settings};
use queue::Queue;
use repositories::Repositories;
use sync::watch::RepoWatcher;

/// Everything the commands reach: the open repositories' contexts and the services with state.
pub struct AppServices {
    contexts: Contexts,
    /// Watches the open repository's files.
    watcher: RepoWatcher,
    /// Where copies of what the forges answered are kept; none when it cannot be found.
    cache_dir: Option<PathBuf>,
    /// The services with files in the app's config dir; none when that dir cannot be found.
    in_config: Option<InConfig>,
}

/// The services that keep their state in the app's config dir.
struct InConfig {
    app: Application,
    accounts: Accounts,
    repositories: Repositories,
    queue: Queue,
}

impl InConfig {
    fn new(dir: PathBuf, contexts: &Contexts) -> Self {
        let accounts = Accounts::new(&dir, contexts.clone());
        Self {
            app: Application::new(&dir, contexts.clone()),
            repositories: Repositories::new(&dir, contexts.clone(), accounts.clone()),
            accounts,
            queue: Queue::new(dir, contexts.clone()),
        }
    }
}

impl AppServices {
    /// The services of the app, in its config dir (the one the headless `--run-queue` mode
    /// uses too).
    pub fn new() -> Self {
        if cfg!(test) {
            panic!("tests use with_config_dir: this is the config dir of the app installed here");
        }
        let contexts = Contexts::default();
        Self {
            in_config: queue::config_dir_without_app().map(|dir| InConfig::new(dir, &contexts)),
            cache_dir: queue::cache_dir_without_app(),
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
            cache_dir: Some(dir.join("cache")),
            in_config: Some(InConfig {
                queue: Queue::new(&dir, contexts.clone()).without_scheduler(),
                ..InConfig::new(dir, &contexts)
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

    /// The app's own files: settings, logs and crash files.
    pub fn app(&self) -> Result<Application, String> {
        Ok(self.in_config()?.app.clone())
    }

    /// The saved profiles.
    pub fn accounts(&self) -> Result<Accounts, String> {
        Ok(self.in_config()?.accounts.clone())
    }

    /// The repository list.
    pub fn repositories(&self) -> Result<Repositories, String> {
        Ok(self.in_config()?.repositories.clone())
    }

    /// The queue of timed pushes and commits.
    pub fn queue(&self) -> Result<Queue, String> {
        Ok(self.in_config()?.queue.clone())
    }

    /// The folder for copies that can be loaded again.
    pub fn cache_dir(&self) -> Option<PathBuf> {
        self.cache_dir.clone()
    }

    /// The watcher of the open repository.
    pub fn watcher(&self) -> RepoWatcher {
        self.watcher.clone()
    }

    /// The context of the repository at `path`, the same one every time (see [`Contexts`]).
    pub fn repo(&self, path: impl AsRef<Path>) -> RepoCtx {
        self.contexts.get(path)
    }

    /// The saved settings, which the services follow from here on.
    pub fn settings(&self) -> Result<Settings, String> {
        let settings = self.app()?.settings();
        self.use_settings(&settings);
        Ok(settings)
    }

    /// Validate and save the settings, which the services follow from here on.
    pub fn save_settings(&self, new: &Settings) -> Result<Settings, String> {
        let saved = self.app()?.save_settings(new)?;
        self.use_settings(&saved);
        Ok(saved)
    }

    /// Use the parts of the settings the services follow: each repository's branching rules and
    /// the kinds of self-hosted forges.
    fn use_settings(&self, settings: &Settings) {
        branches::branching::install(&self.anywhere(), &settings.repo_branching);
        forge::install_rules(&self.anywhere(), &settings.forge_hosts);
    }

    /// A context for git calls that need no repository.
    pub fn anywhere(&self) -> RepoCtx {
        self.contexts.anywhere()
    }
}
