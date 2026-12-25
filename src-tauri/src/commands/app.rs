//! Commands of the app group (`src/gateway/app.ts`): settings, IDEs, updates, logs and feedback.

use tauri::{AppHandle, Runtime, State};
use tauri_plugin_opener::OpenerExt;

use crate::services::AppServices;
use crate::services::app::{AboutInfo, feedback, ide, open, settings, system, titlebar, updates};
use crate::blocking;
use crate::core::{git, logging, redact};

/// The settings, also installing the branching rules they hold.
#[tauri::command]
pub fn get_settings(services: State<'_, AppServices>) -> Result<settings::Settings, String> {
    services.settings()
}

/// Validate and save the settings, then apply the branching rules and log level.
#[tauri::command]
pub fn save_settings(
    services: State<'_, AppServices>,
    settings: settings::Settings,
) -> Result<settings::Settings, String> {
    services.save_settings(&settings)
}

/// Installed IDEs, cached for the session; `rescan` looks again.
#[tauri::command]
pub async fn detect_ides(
    services: State<'_, AppServices>,
    rescan: bool,
) -> Result<Vec<ide::Ide>, String> {
    let ctx = services.anywhere();
    blocking(move || Ok(ide::detect(&ctx, rescan))).await
}

/// The IDE that "Open in" uses for the repository, and where that choice comes from.
#[tauri::command]
pub async fn resolve_ide(
    services: State<'_, AppServices>,
    repo: String,
) -> Result<settings::ResolvedIde, String> {
    let app = services.app()?;
    blocking(move || Ok(app.ide_of(&repo))).await
}

/// Open a repository's folder, or a file in one at `line`, in the IDE resolved for it.
#[tauri::command]
pub async fn open_in_ide(
    services: State<'_, AppServices>,
    path: String,
    line: Option<u32>,
) -> Result<(), String> {
    let app = services.app()?;
    blocking(move || app.open_in_ide(&path, line)).await
}

/// Open a terminal in a folder, or in the folder a file is in.
#[tauri::command]
pub async fn open_in_terminal(path: String) -> Result<(), String> {
    blocking(move || open::terminal(&path)).await
}

/// Show a folder in the file manager, or a file selected in its folder.
#[tauri::command]
pub async fn open_folder(path: String) -> Result<(), String> {
    blocking(move || open::folder(&path)).await
}

/// Open a file in the application the system has for it. False when it is not known to be
/// harmless: that is shown in its folder instead.
#[tauri::command]
pub async fn open_file(path: String) -> Result<bool, String> {
    blocking(move || open::file(&path)).await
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
pub async fn about_info<R: Runtime>(
    app: AppHandle<R>,
    services: State<'_, AppServices>,
) -> Result<AboutInfo, String> {
    let (this, version) = (services.app()?, app.package_info().version.to_string());
    blocking(move || Ok(this.about(version))).await
}

/// The tools Git Manager needs and newer versions of them and of the app (Settings › Updates,
/// the startup check). `force` asks GitHub again instead of using its answer from the last hours;
/// without `online` only the installed tools are looked at.
#[tauri::command]
pub async fn update_status<R: Runtime>(
    app: AppHandle<R>,
    services: State<'_, AppServices>,
    online: bool,
    force: bool,
) -> Result<updates::Status, String> {
    let (this, version) = (services.app()?, app.package_info().version.to_string());
    blocking(move || Ok(this.updates(&version, online, force))).await
}

/// Install or update a tool (`git` or `gcm`); returns what happened.
#[tauri::command]
pub async fn install_tool(services: State<'_, AppServices>, id: String) -> Result<String, String> {
    let ctx = services.anywhere();
    blocking(move || updates::install(&ctx, &id)).await
}

/// The git commands the app ran this session (the last [`git::HISTORY_LEN`]), oldest first,
/// masked, for the Git log panel.
#[tauri::command]
pub fn git_log(services: State<'_, AppServices>) -> Vec<git::GitCall> {
    services.anywhere().git().history()
}

/// The last git invocations of this session (newest last), with masked arguments and output.
/// For the planned "Git log" panel (PLAN.md M23).
#[tauri::command]
pub fn git_call_history(services: State<'_, AppServices>) -> Vec<git::GitCall> {
    services.anywhere().git().history()
}

/// The system's accessibility settings that the web view does not tell.
#[tauri::command]
pub async fn system_display() -> Result<system::SystemDisplay, String> {
    blocking(|| Ok(system::display())).await
}

/// Open the folder with the log files in the file manager.
#[tauri::command]
pub fn open_log_folder(app: AppHandle, services: State<'_, AppServices>) -> Result<(), String> {
    let dir = services.app()?.log_dir()?;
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
pub fn take_crash_reports(
    services: State<'_, AppServices>,
) -> Result<Vec<feedback::Crash>, String> {
    Ok(services.app()?.take_crashes())
}

/// Versions and, when `log_lines` > 0, the end of the log, masked, for a report.
#[tauri::command]
pub async fn report_context<R: Runtime>(
    app: AppHandle<R>,
    services: State<'_, AppServices>,
    log_lines: usize,
) -> Result<feedback::ReportContext, String> {
    let (this, version) = (services.app()?, app.package_info().version.to_string());
    blocking(move || Ok(this.report_context(version, log_lines))).await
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

#[cfg(test)]
mod tests {
    use super::*;
    use crate::commands::testing::{App, TestRepo, invoke};
    use serde_json::json;

    /// Not here: `set_title_bar_color` needs a real window, and `open_log_folder` opens one of
    /// the file manager.
    fn app() -> App {
        App::new(tauri::generate_handler![
            get_settings,
            save_settings,
            detect_ides,
            resolve_ide,
            open_in_ide,
            open_in_terminal,
            open_folder,
            open_file,
            test_ide,
            about_info,
            update_status,
            install_tool,
            git_log,
            git_call_history,
            log_frontend,
            take_crash_reports,
            report_context,
            send_feedback,
            crate::commands::accounts::save_profile,
        ])
    }

    #[test]
    fn the_frontend_saves_settings_and_the_services_follow() {
        let app = app();
        let mut settings = invoke(&app, "get_settings", json!({})).unwrap();
        let profile = json!({
            "id": "", "label": "Work", "name": "Lea", "email": "lea@example.org",
            "login": "lea", "host": "code.example.org",
        });
        let profile = json!({ "profile": profile });
        let refused = invoke(&app, "save_profile", profile.clone()).unwrap_err();
        assert!(
            refused.to_string().contains("not a known host"),
            "{refused}"
        );

        settings["staleDays"] = json!(30);
        settings["forgeHosts"] = json!({ "code.example.org": "gitlab" });
        let saved = invoke(&app, "save_settings", json!({ "settings": settings })).unwrap();
        assert_eq!(saved["staleDays"], json!(30));
        assert_eq!(invoke(&app, "get_settings", json!({})), Ok(saved.clone()));
        invoke(&app, "save_profile", profile).unwrap();

        settings["theme"] = json!("pink");
        let refused = invoke(&app, "save_settings", json!({ "settings": settings })).unwrap_err();
        assert!(refused.to_string().contains("Unknown theme"), "{refused}");
        assert_eq!(invoke(&app, "get_settings", json!({})), Ok(saved));
    }

    #[test]
    fn the_frontend_uses_the_ide_chosen_for_a_repository() {
        let r = TestRepo::new("app-ide");
        let (repo, app) = (r.path(), app());
        invoke(&app, "detect_ides", json!({ "rescan": false })).unwrap();
        let missing = r.root.join("no-such-ide.exe");
        let choice = json!({
            "id": "webstorm", "name": "Gone", "path": missing.to_string_lossy(), "command": null,
        });
        let mut settings = invoke(&app, "get_settings", json!({})).unwrap();
        settings["repoIde"] = json!({ repo.clone(): choice });
        invoke(&app, "save_settings", json!({ "settings": settings })).unwrap();
        let resolved = invoke(&app, "resolve_ide", json!({ "repo": repo })).unwrap();
        assert_eq!(
            (&resolved["source"], &resolved["choice"]),
            (&json!("repo"), &choice)
        );
        invoke(&app, "test_ide", json!({ "repo": repo, "choice": choice })).unwrap_err();
        // The path alone is enough to find the repository and its IDE.
        let file = format!("{repo}/a.txt");
        let refused = invoke(&app, "open_in_ide", json!({ "path": file, "line": 1 })).unwrap_err();
        assert!(refused.to_string().contains("no-such-ide"), "{refused}");
    }

    #[test]
    fn nothing_opens_for_a_path_that_is_gone() {
        let r = TestRepo::new("app-open");
        let app = app();
        let args = json!({ "path": format!("{}/no-such-file.txt", r.path()) });
        for command in ["open_in_terminal", "open_folder", "open_file"] {
            let refused = invoke(&app, command, args.clone()).unwrap_err();
            assert!(refused.to_string().contains("does not exist"), "{refused}");
        }
    }

    #[test]
    fn the_frontend_reads_about_updates_and_reports() {
        let app = app();
        let about = invoke(&app, "about_info", json!({})).unwrap();
        assert!(
            about["logDir"]
                .as_str()
                .unwrap()
                .starts_with(about["configDir"].as_str().unwrap())
        );
        // Offline: only the installed tools are looked at.
        let args = json!({ "online": false, "force": false });
        let status = invoke(&app, "update_status", args).unwrap();
        assert_eq!(
            status["tools"][0]["version"], about["gitVersion"],
            "{status}"
        );
        assert_eq!(status["app"]["latest"], json!(null));
        let refused = invoke(&app, "install_tool", json!({ "id": "vim" })).unwrap_err();
        assert!(refused.to_string().contains("is not a tool"), "{refused}");

        let report = invoke(&app, "report_context", json!({ "logLines": 5 })).unwrap();
        assert_eq!(report["gitVersion"], about["gitVersion"]);
        assert_eq!(invoke(&app, "take_crash_reports", json!({})), Ok(json!([])));
        let unnamed = json!({ "login": "", "title": "T", "body": "B" });
        let refused = invoke(&app, "send_feedback", unnamed).unwrap_err();
        assert!(
            refused.to_string().contains("is not a GitHub login"),
            "{refused}"
        );
        invoke(
            &app,
            "log_frontend",
            json!({ "level": "info", "message": "hello" }),
        )
        .unwrap();
        for command in ["git_log", "git_call_history"] {
            assert!(
                !invoke(&app, command, json!({}))
                    .unwrap()
                    .as_array()
                    .unwrap()
                    .is_empty()
            );
        }
    }
}
