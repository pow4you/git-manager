//! Running a command on a commit. See [`crate::services::runs`].

use tauri::{AppHandle, Emitter, Runtime, State};

use crate::blocking;
use crate::services::AppServices;
use crate::services::runs::{self, Outcome};

/// Run a command on a commit in the managed folder. What it prints comes as `run-progress` events.
#[tauri::command]
pub async fn run_on_commit<R: Runtime>(
    app: AppHandle<R>,
    services: State<'_, AppServices>,
    repo: String,
    commit: String,
    command: String,
) -> Result<Outcome, String> {
    let ctx = services.repo(repo);
    blocking(move || runs::run(&ctx, &commit, &command, &mut |p| drop(app.emit("run-progress", p)))).await
}

/// Stop the command that runs on a commit of this repository.
#[tauri::command]
pub async fn stop_run(services: State<'_, AppServices>, repo: String) -> Result<(), String> {
    let ctx = services.repo(repo);
    blocking(move || runs::stop(&ctx)).await
}

/// Delete the managed folder with what was installed and built in it.
#[tauri::command]
pub async fn delete_run_folder(services: State<'_, AppServices>, repo: String) -> Result<String, String> {
    let ctx = services.repo(repo);
    blocking(move || runs::delete_folder(&ctx)).await
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::commands::testing::{App, TestRepo, invoke};
    use serde_json::json;

    #[test]
    fn the_frontend_runs_a_command_on_a_commit() {
        let app = App::new(tauri::generate_handler![run_on_commit, stop_run, delete_run_folder]);
        let repo = TestRepo::new("runs");
        let path = repo.dir.to_string_lossy().to_string();
        let run = |command: &str| {
            invoke(&app, "run_on_commit", json!({ "repo": path, "commit": "HEAD", "command": command }))
        };
        let out = run("git log -1 --format=%s").unwrap();
        assert_eq!((&out["passed"], &out["code"], &out["covered"]), (&json!(true), &json!(0), &json!(0)));
        assert!(!out["output"].as_str().unwrap().trim().is_empty(), "{out}");
        assert_eq!(run(" "), Err(json!("Type the command to run.")));
        assert_eq!(invoke(&app, "stop_run", json!({ "repo": path })), Ok(json!(null)));
        assert_eq!(
            invoke(&app, "delete_run_folder", json!({ "repo": path })),
            Ok(json!("Deleted the folder commands run in."))
        );
    }
}
