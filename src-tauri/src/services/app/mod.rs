//! App: the app itself, not a repository. [`Application`] has its settings, and its logs and
//! crash files in the config dir; with it come IDEs, updates of the tools the app runs, reports, and the
//! title bar's colors. See `README.md`.

pub mod feedback;
pub mod ide;
pub mod open;
pub mod settings;
pub mod system;
pub mod titlebar;
pub mod updates;

use std::path::{Path, PathBuf};

use serde::Serialize;

use crate::core::logging;
use crate::core::repo_ctx::{Contexts, RepoCtx};
use crate::core::store::Db;
use settings::{ResolvedIde, Settings};

/// The facts shown in Settings › About.
#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct AboutInfo {
    /// The app version.
    pub version: String,
    /// `git --version`, or why git could not run.
    pub git_version: String,
    /// The app config dir.
    pub config_dir: String,
    /// Where the log files are (`<config dir>/logs`).
    pub log_dir: String,
}

/// The app's own files in its config dir, and what it says about itself.
#[derive(Clone)]
pub struct Application {
    dir: PathBuf,
    db: Db,
    contexts: Contexts,
}

impl Application {
    /// The app with its files in `dir`, the config dir, and its settings in `db`.
    pub fn new(dir: impl Into<PathBuf>, db: Db, contexts: Contexts) -> Self {
        Self {
            dir: dir.into(),
            db,
            contexts,
        }
    }

    /// The config dir (`app.db`, logs and crash files).
    pub fn config_dir(&self) -> &Path {
        &self.dir
    }

    /// A context for the git calls that need no repository.
    fn anywhere(&self) -> RepoCtx {
        self.contexts.anywhere()
    }

    /// The saved settings.
    pub fn settings(&self) -> Settings {
        settings::load(&self.db)
    }

    /// Validate and save the settings, then log at the level they name.
    pub fn save_settings(&self, new: &Settings) -> Result<Settings, String> {
        let saved = settings::save(&self.db, new)?;
        logging::set_level(Some(&saved.log_level));
        log::info!("settings saved");
        Ok(saved)
    }

    /// The IDE for a repository, and where that choice comes from.
    pub fn ide_of(&self, repo: &str) -> ResolvedIde {
        settings::resolve(
            &self.settings(),
            repo,
            &ide::detect(&self.anywhere(), false),
        )
    }

    /// Open a repository's folder, or a file in one at `line`, in the IDE resolved for that
    /// repository.
    pub fn open_in_ide(&self, path: &str, line: Option<u32>) -> Result<(), String> {
        let project = ide::project_of(Path::new(path)).to_string_lossy();
        let file = (Path::new(path) != Path::new(&*project)).then_some(path);
        let choice = self
            .ide_of(&project)
            .choice
            .ok_or("No IDE found. Choose one in Settings, or set a custom command.")?;
        ide::open(&choice, &project, file, line)
    }

    /// What Settings › About shows, for this version of the app.
    pub fn about(&self, version: String) -> AboutInfo {
        AboutInfo {
            version,
            git_version: self.git_version(),
            config_dir: self.dir.to_string_lossy().into_owned(),
            log_dir: logging::log_dir(&self.dir).to_string_lossy().into_owned(),
        }
    }

    /// The version of git, or why it could not run.
    fn git_version(&self) -> String {
        updates::git_version(&self.anywhere()).unwrap_or_else(|e| e)
    }

    /// The tools the app needs and newer versions of them and of the app (see
    /// [`updates::status`]), counting pre-releases when the settings say so.
    pub fn updates(&self, version: &str, online: bool, force: bool) -> updates::Status {
        let pre = updates::wants_prereleases(&self.settings().release_channel);
        updates::status(&self.anywhere(), version, online, pre, force)
    }

    /// The folder with the log files, made if needed.
    pub fn log_dir(&self) -> Result<PathBuf, String> {
        let dir = logging::log_dir(&self.dir);
        std::fs::create_dir_all(&dir).map_err(|e| e.to_string())?;
        Ok(dir)
    }

    /// The crashes recorded since the last call, oldest first.
    pub fn take_crashes(&self) -> Vec<feedback::Crash> {
        feedback::take_crashes(&self.dir)
    }

    /// Versions and, when `log_lines` > 0, the end of the log, masked, for a report.
    pub fn report_context(&self, version: String, log_lines: usize) -> feedback::ReportContext {
        feedback::ReportContext {
            version,
            os: feedback::os_label(),
            git_version: self.git_version(),
            log: feedback::log_tail(&self.dir, log_lines),
        }
    }
}
