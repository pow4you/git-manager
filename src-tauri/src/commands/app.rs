//! Commands of the app group (`src/gateway/app.ts`): settings, IDEs, updates, logs and feedback.

use tauri::{AppHandle, State};

use crate::repo_ctx::RepoCtx;
use crate::services::AppServices;
use crate::{
    blocking, config_dir, feedback, git, ide, logging, redact, settings, titlebar, updates,
};

/// The facts shown in Settings › About.
#[derive(serde::Serialize)]
#[serde(rename_all = "camelCase")]
pub struct AboutInfo {
    /// The app version.
    version: String,
    /// `git --version`, or why git could not run.
    git_version: String,
    /// The app config dir.
    config_dir: String,
    /// Where the log files are (`<config dir>/logs`).
    log_dir: String,
}

/// The settings, also installing the branching rules they hold.
#[tauri::command]
pub fn get_settings(
    app: AppHandle,
    services: State<'_, AppServices>,
) -> Result<settings::Settings, String> {
    let s = settings::load(&config_dir(&app)?);
    services.use_settings(&s);
    Ok(s)
}

/// Validate and save the settings, then apply the branching rules and log level.
#[tauri::command]
pub fn save_settings(
    app: AppHandle,
    services: State<'_, AppServices>,
    settings: settings::Settings,
) -> Result<settings::Settings, String> {
    let saved = settings::save(&config_dir(&app)?, &settings)?;
    services.use_settings(&saved);
    logging::set_level(Some(&saved.log_level));
    log::info!("settings saved");
    Ok(saved)
}

/// Installed IDEs, cached for the session; `rescan` looks again.
#[tauri::command]
pub async fn detect_ides(rescan: bool) -> Result<Vec<ide::Ide>, String> {
    blocking(move || Ok(ide::detect(rescan))).await
}

/// The IDE that "Open in" uses for the repository, and where that choice comes from.
#[tauri::command]
pub async fn resolve_ide(app: AppHandle, repo: String) -> Result<settings::ResolvedIde, String> {
    let s = settings::load(&config_dir(&app)?);
    blocking(move || Ok(settings::resolve(&s, &repo, &ide::detect(false)))).await
}

/// Open the repository, or a file in it at `line`, in the IDE resolved for it.
#[tauri::command]
pub async fn open_in_ide(
    app: AppHandle,
    repo: String,
    file: Option<String>,
    line: Option<u32>,
) -> Result<(), String> {
    let s = settings::load(&config_dir(&app)?);
    blocking(move || {
        let resolved = settings::resolve(&s, &repo, &ide::detect(false));
        let choice = resolved
            .choice
            .ok_or("No IDE found. Choose one in Settings, or set a custom command.")?;
        ide::open(&choice, &repo, file.as_deref(), line)
    })
    .await
}

/// Open the repo with a choice that is not saved yet (the Test button in Settings).
#[tauri::command]
pub async fn test_ide(repo: String, choice: ide::IdeChoice) -> Result<(), String> {
    blocking(move || ide::open(&choice, &repo, None, None)).await
}

/// Colors the native title bar like the toolbar (Windows 11).
#[tauri::command]
pub fn set_title_bar_color(
    window: tauri::WebviewWindow,
    background: String,
    text: String,
) -> Result<(), String> {
    titlebar::apply(&window, &background, &text)
}

/// Version, git version and folders for Settings › About.
#[tauri::command]
pub async fn about_info(app: AppHandle) -> Result<AboutInfo, String> {
    let version = app.package_info().version.to_string();
    let dir = config_dir(&app)?;
    let log_dir = logging::log_dir(&dir).to_string_lossy().into_owned();
    let config_dir = dir.to_string_lossy().into_owned();
    blocking(move || {
        let git_version = RepoCtx::open(&std::env::temp_dir())
            .run(&["--version"])
            .map(|v| v.trim().trim_start_matches("git version ").to_string())
            .unwrap_or_else(|e| e);
        Ok(AboutInfo {
            version,
            git_version,
            config_dir,
            log_dir,
        })
    })
    .await
}

/// The tools Git Manager needs and newer versions of them and of the app (Settings › Updates,
/// the startup check). `force` asks GitHub again instead of using its answer from the last hours;
/// without `online` only the installed tools are looked at.
#[tauri::command]
pub async fn update_status(
    app: AppHandle,
    online: bool,
    force: bool,
) -> Result<updates::Status, String> {
    let version = app.package_info().version.to_string();
    let channel = settings::load(&config_dir(&app)?).release_channel;
    let pre = updates::wants_prereleases(&channel);
    blocking(move || Ok(updates::status(&version, online, pre, force))).await
}

/// Install or update a tool (`git` or `gcm`); returns what happened.
#[tauri::command]
pub async fn install_tool(id: String) -> Result<String, String> {
    blocking(move || updates::install(&id)).await
}

/// The git commands the app ran this session (the last [`git::HISTORY_LEN`]), oldest first,
/// masked, for the Git log panel.
#[tauri::command]
pub fn git_log() -> Vec<git::GitCall> {
    git::history()
}

/// The last git invocations of this session (newest last), with masked arguments and output.
/// For the planned "Git log" panel (PLAN.md M23).
#[tauri::command]
pub fn git_call_history() -> Vec<git::GitCall> {
    git::history()
}

/// Open the folder with the log files in the file manager.
#[tauri::command]
pub fn open_log_folder(app: AppHandle) -> Result<(), String> {
    use tauri_plugin_opener::OpenerExt;
    let dir = logging::log_dir(&config_dir(&app)?);
    std::fs::create_dir_all(&dir).map_err(|e| e.to_string())?;
    app.opener()
        .open_path(dir.to_string_lossy(), None::<&str>)
        .map_err(|e| e.to_string())
}

/// Write a record from the frontend to the log: errors shown in the error bar and uncaught
/// exceptions. `level` is a log level name; unknown names log at `info`.
#[tauri::command]
pub fn log_frontend(level: String, message: String) {
    let level = logging::parse_level(&level)
        .and_then(|l| l.to_level())
        .unwrap_or(log::Level::Info);
    log::log!(target: "git_manager_lib::frontend", level, "{}", redact::secrets(&message));
}

/// The crashes recorded since the last start, oldest first; each is returned once.
#[tauri::command]
pub fn take_crash_reports(app: AppHandle) -> Result<Vec<feedback::Crash>, String> {
    Ok(feedback::take_crashes(&config_dir(&app)?))
}

/// Versions and, when `log_lines` > 0, the end of the log, masked, for a report.
#[tauri::command]
pub async fn report_context(
    app: AppHandle,
    log_lines: usize,
) -> Result<feedback::ReportContext, String> {
    let version = app.package_info().version.to_string();
    let dir = config_dir(&app)?;
    blocking(move || {
        let git_version = RepoCtx::open(&std::env::temp_dir())
            .run(&["--version"])
            .map(|v| v.trim().trim_start_matches("git version ").to_string())
            .unwrap_or_else(|e| e);
        Ok(feedback::ReportContext {
            version,
            os: feedback::os_label(),
            git_version,
            log: feedback::log_tail(&dir, log_lines),
        })
    })
    .await
}

/// File a report as an issue on the app's GitHub repository, as `login`.
#[tauri::command]
pub async fn send_feedback(
    services: State<'_, AppServices>,
    login: String,
    title: String,
    body: String,
) -> Result<feedback::Sent, String> {
    let ctx = services.anywhere().interactive();
    blocking(move || feedback::send(&ctx, &login, &title, &body)).await
}
