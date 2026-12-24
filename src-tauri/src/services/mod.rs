//! The services (backend rework, step 3): one per group of backend functions, the same groups
//! as `src/gateway/` and `src/viewmodels/` in the frontend. A service owns its group's work and
//! state, and gets what it needs passed in: the repository as a [`RepoCtx`], which also has the
//! caches, and the app's database as a [`Db`]. It keeps no process-wide statics.
//!
//! Most groups are functions that take a `&RepoCtx` (`tags`, `worktrees`). What a group remembers
//! while the app runs is a struct of its own that it reaches through the context (`undo`,
//! `history`; see [`crate::core::shared`]). A group whose state is not about repositories gets a
//! struct here, in [`AppServices`] (`app`, `accounts`, `repositories`, `queue`: their tables
//! in `app.db`; `sync`: the watcher), which the app keeps as Tauri managed state and the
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
pub mod remotes;
pub mod repositories;
pub mod rewrite;
pub mod runs;
pub mod stacks;
pub mod sync;
pub mod tags;
pub mod undo;
pub mod worktrees;

use std::path::{Path, PathBuf};

use crate::core::repo_ctx::{Contexts, RepoCtx};
use crate::core::store::Db;
use accounts::Accounts;
use app::{Application, settings::Settings};
use queue::Queue;
use repositories::Repositories;
use sync::look::{self, StateChanged};
use sync::watch::RepoWatcher;

/// Everything the commands reach: the open repositories' contexts and the services with state.
pub struct AppServices {
    contexts: Contexts,
    /// Watches the open repository's files.
    watcher: RepoWatcher,
    /// The services with data in the app's config dir; none when that dir cannot be found.
    in_config: Option<InConfig>,
}

/// The services that keep their data in the app's config dir.
struct InConfig {
    /// What they all keep it in.
    #[cfg(test)]
    db: Db,
    app: Application,
    accounts: Accounts,
    repositories: Repositories,
    queue: Queue,
}

impl InConfig {
    fn new(dir: PathBuf, contexts: &Contexts) -> Self {
        let db = Db::app(&dir);
        let accounts = Accounts::new(db.clone(), contexts.clone());
        accounts::keep::install(&contexts.anywhere());
        history::versions::install(&contexts.anywhere(), db.clone());
        Self {
            app: Application::new(dir, db.clone(), contexts.clone()),
            repositories: Repositories::new(db.clone(), contexts.clone(), accounts.clone()),
            accounts,
            queue: Queue::new(db.clone(), contexts.clone()),
            #[cfg(test)]
            db,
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
        let contexts = Contexts::new(Db::cache(queue::cache_dir_without_app().as_deref()));
        Self {
            in_config: queue::config_dir_without_app().map(|dir| InConfig::new(dir, &contexts)),
            contexts,
            watcher: RepoWatcher::default(),
        }
    }

    /// For tests: the services in `config_dir`, without a Windows scheduled task.
    #[cfg(test)]
    pub fn with_config_dir(config_dir: impl Into<PathBuf>) -> Self {
        let dir = config_dir.into();
        let contexts = Contexts::new(Db::cache(Some(&dir.join("cache"))));
        let mut in_config = InConfig::new(dir, &contexts);
        in_config.queue = in_config.queue.without_scheduler();
        Self {
            in_config: Some(in_config),
            contexts,
            watcher: RepoWatcher::default(),
        }
    }

    /// Close the databases, so that a test can remove their folder.
    #[cfg(test)]
    pub fn close(&self) {
        self.anywhere().cache().close();
        if let Some(c) = &self.in_config {
            c.db.close();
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

    /// The watcher of the open repository.
    pub fn watcher(&self) -> RepoWatcher {
        self.watcher.clone()
    }

    /// Call `tell` when git was asked again about the open repository, from here on.
    pub fn on_state_changed(&self, tell: impl Fn(StateChanged) + Send + Sync + 'static) {
        look::start(&self.anywhere(), tell);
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

#[cfg(test)]
mod tests {
    use std::fs;

    use super::*;

    /// The files Git Manager 0.0.41 left in its config dir.
    const FILES: [(&str, &str); 4] = [
        (
            "settings.json",
            r#"{ "staleDays": 30, "theme": "dark", "repoIde": {},
                 "forgeHosts": { "git.example.org": "gitlab" }, "someOldOne": true }"#,
        ),
        (
            "repos.json",
            r#"[{ "path": "C:/work/card", "name": "card" },
                { "path": "C:/work/Zebra", "name": "Zebra" }]"#,
        ),
        (
            "profiles.json",
            r#"[{ "id": "p3", "label": "Work", "name": "Demo", "email": "demo@example.invalid" }]"#,
        ),
        (
            "queue.json",
            r#"{ "items": [
                { "id": "a-1", "repo": "C:/work/card", "label": "Push main to origin",
                  "action": { "type": "push", "branch": "main", "remote": "origin",
                              "expect": "abc", "commit": null },
                  "due": 4000000000, "created": 1700000000, "state": "pending", "message": null,
                  "started": null, "finished": null, "group": "g", "step": 1, "steps": 2 },
                { "id": "a-2", "repo": "C:/work/card", "label": "Commit on main: Hi",
                  "action": { "type": "commit", "branch": "main", "message": "Hi", "tree": "def",
                              "parent": null },
                  "due": 1700000100, "created": 1700000000, "state": "failed",
                  "message": "Moved.", "started": 1700000100, "finished": 1700000101,
                  "group": null, "step": null, "steps": null }] }"#,
        ),
    ];

    fn check(services: &AppServices) {
        let settings = services.settings().unwrap();
        assert_eq!((settings.stale_days, settings.theme.as_str()), (30, "dark"));
        assert_eq!(settings.forge_hosts["git.example.org"], "gitlab");
        assert!(
            settings.refresh_on_focus,
            "missing settings keep their defaults"
        );
        let repos = services.repositories().unwrap().list().unwrap();
        let names: Vec<_> = repos.iter().map(|r| r.name.as_str()).collect();
        assert_eq!(names, ["card", "Zebra"]);
        let profiles = services.accounts().unwrap().list().unwrap();
        assert_eq!((profiles[0].id.as_str(), profiles.len()), ("p3", 1));
        assert_eq!(profiles[0].host, "github.com");
        let queue = services.queue().unwrap();
        assert!(queue.has_pending());
        let before: serde_json::Value = serde_json::from_str(FILES[3].1).unwrap();
        assert_eq!(
            serde_json::to_value(queue.list().unwrap()).unwrap(),
            before["items"]
        );
    }

    #[test]
    fn data_from_before_the_store_is_taken_over() {
        let dir = std::env::temp_dir().join(format!("git-manager-services-{}", std::process::id()));
        let _ = fs::remove_dir_all(&dir);
        fs::create_dir_all(&dir).unwrap();
        for (name, text) in FILES {
            fs::write(dir.join(name), text).unwrap();
        }
        let services = AppServices::with_config_dir(&dir);
        check(&services);
        for (name, text) in FILES {
            assert!(!dir.join(name).exists(), "{name}");
            let kept = fs::read_to_string(dir.join(format!("{name}.imported"))).unwrap();
            assert_eq!(kept, text);
        }
        services.close();
        // The next start.
        let services = AppServices::with_config_dir(&dir);
        check(&services);
        services.close();
        fs::remove_dir_all(&dir).unwrap();
    }

    #[test]
    fn a_file_that_is_not_valid_stops_only_its_own_service() {
        let dir = std::env::temp_dir().join(format!("git-manager-invalid-{}", std::process::id()));
        let _ = fs::remove_dir_all(&dir);
        fs::create_dir_all(&dir).unwrap();
        for (name, _) in FILES {
            fs::write(dir.join(name), "{ nonsense").unwrap();
        }
        let services = AppServices::with_config_dir(&dir);
        // As before the store: said for the lists, and the rest starts anew.
        let error = services.repositories().unwrap().list().unwrap_err();
        assert!(error.contains("repos.json is not valid"), "{error}");
        assert!(services.accounts().unwrap().list().is_err());
        assert!(services.queue().unwrap().list().unwrap().is_empty());
        let mut settings = services.settings().unwrap();
        assert_eq!(settings, Settings::default());
        settings.stale_days = 7;
        services.save_settings(&settings).unwrap();
        assert_eq!(services.settings().unwrap().stale_days, 7);
        for (name, _) in FILES {
            assert!(dir.join(name).exists(), "{name} is left for repair");
        }
        services.close();
        fs::remove_dir_all(&dir).unwrap();
    }
}
