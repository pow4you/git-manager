//! Running a command on a commit. See [`crate::services::runs`].

use tauri::{AppHandle, Emitter, Runtime, State};

use crate::blocking;
use crate::services::AppServices;
use crate::services::runs::{self, Outcome, bisect, checks, guard};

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

/// Whether a command is refused, asks first or only reads.
#[tauri::command]
pub async fn judge_command(command: String) -> Result<guard::Judgement, String> {
    Ok(guard::judge(&command))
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

/// Run a command on several commits, `at_once` at a time; ones that were checked before are not
/// run, unless `again`. What happens comes as `commit-check` events.
#[tauri::command]
pub async fn check_commits<R: Runtime>(
    app: AppHandle<R>,
    services: State<'_, AppServices>,
    repo: String,
    commits: Vec<String>,
    command: String,
    again: bool,
    at_once: usize,
) -> Result<Vec<checks::CommitCheck>, String> {
    let ctx = services.repo(repo);
    let tell = move |t: checks::Told| drop(app.emit("commit-check", t));
    blocking(move || checks::check(&ctx, &commits, &command, again, at_once, &tell)).await
}

/// The commit to try next between good and bad ones, or the first bad one.
#[tauri::command]
pub async fn bisect_step(
    services: State<'_, AppServices>,
    repo: String,
    marks: bisect::Marks,
) -> Result<bisect::Step, String> {
    let ctx = services.repo(repo);
    blocking(move || bisect::step(&ctx, &marks)).await
}

/// Let a command find the first bad commit; what happens comes as `commit-check` events.
#[tauri::command]
pub async fn bisect_run<R: Runtime>(
    app: AppHandle<R>,
    services: State<'_, AppServices>,
    repo: String,
    marks: bisect::Marks,
    command: String,
) -> Result<bisect::Step, String> {
    let ctx = services.repo(repo);
    let tell = move |t: checks::Told| drop(app.emit("commit-check", t));
    blocking(move || bisect::run(&ctx, &marks, &command, &tell)).await
}

/// Check a commit out in the managed folder; gives the folder.
#[tauri::command]
pub async fn bisect_files(services: State<'_, AppServices>, repo: String, commit: String) -> Result<String, String> {
    let ctx = services.repo(repo);
    blocking(move || bisect::files(&ctx, &commit)).await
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
        assert!(run("true && rm -rf x").unwrap_err().as_str().unwrap().contains("does not run rm"));
        assert_eq!(invoke(&app, "stop_run", json!({ "repo": path })), Ok(json!(null)));
        assert_eq!(
            invoke(&app, "delete_run_folder", json!({ "repo": path })),
            Ok(json!("Deleted the folder commands run in."))
        );
    }

    #[test]
    fn the_frontend_checks_commits_and_bisects() {
        use crate::checks::test_git::sh;
        let app = App::new(tauri::generate_handler![check_commits, bisect_step, bisect_run, bisect_files, delete_run_folder]);
        let repo = TestRepo::new("checks");
        for n in 1..=2 {
            sh(&repo.dir, &["commit", "-q", "--allow-empty", "-m", &format!("C{n}")]);
        }
        let path = repo.dir.to_string_lossy().to_string();
        let tip = sh(&repo.dir, &["rev-parse", "HEAD"]).trim().to_string();
        let checked = invoke(
            &app,
            "check_commits",
            json!({ "repo": path, "commits": [tip], "command": "exit 1", "again": false, "atOnce": 2 }),
        )
        .unwrap();
        assert_eq!((&checked[0]["state"], &checked[0]["cached"]), (&json!("failed"), &json!(false)));
        let marks = json!({ "good": ["HEAD~2"], "bad": "HEAD", "skipped": [] });
        let step = invoke(&app, "bisect_step", json!({ "repo": path, "marks": marks })).unwrap();
        assert_eq!((&step["next"]["subject"], &step["left"]), (&json!("C1"), &json!(2)));
        // Passes up to C1.
        let command = format!("git merge-base --is-ancestor HEAD {}", step["next"]["hash"].as_str().unwrap());
        let found = invoke(&app, "bisect_run", json!({ "repo": path, "marks": marks, "command": command })).unwrap();
        assert_eq!(found["found"]["subject"], "C2");
        let folder = invoke(&app, "bisect_files", json!({ "repo": path, "commit": tip })).unwrap();
        assert!(std::path::Path::new(folder.as_str().unwrap()).is_dir());
        invoke(&app, "delete_run_folder", json!({ "repo": path })).unwrap();
        assert!(!std::path::Path::new(folder.as_str().unwrap()).exists());
    }
}
