//! Stacks of branches (M51). See [`crate::services::stacks`]. `keep` names the protected branches:
//! stacks start from them.

use tauri::{AppHandle, Runtime, State};

use crate::blocking;
use super::waited_for;
use crate::services::AppServices;
use crate::services::stacks::{self, requests, sync, trial};

/// How every branch would come out of a rebase onto the branch its stack starts from.
#[tauri::command]
pub async fn stack_fits(
    services: State<'_, AppServices>,
    repo: String,
    keep: Vec<String>,
) -> Result<Vec<trial::Fit>, String> {
    let ctx = services.repo(repo);
    blocking(move || trial::all(&ctx, &keep)).await
}

/// The commits of the stack a branch is in, lowest branch first.
#[tauri::command]
pub async fn stack_commits(
    services: State<'_, AppServices>,
    repo: String,
    branch: String,
    keep: Vec<String>,
) -> Result<Vec<stacks::StackCommit>, String> {
    let ctx = services.repo(repo);
    blocking(move || stacks::commits(&ctx, &branch, &keep)).await
}

/// How the checked commits went, and which commits of the same stacks were not checked.
#[tauri::command]
pub async fn stack_checks(
    services: State<'_, AppServices>,
    repo: String,
    keep: Vec<String>,
) -> Result<stacks::Checked, String> {
    let ctx = services.repo(repo);
    blocking(move || stacks::checked(&ctx, &keep)).await
}

/// What syncing the stack a branch is in would do. Fetches first; no local branch moves.
#[tauri::command]
pub async fn sync_stack_preview<R: Runtime>(
    app: AppHandle<R>,
    services: State<'_, AppServices>,
    repo: String,
    branch: String,
    keep: Vec<String>,
) -> Result<sync::Preview, String> {
    let ctx = waited_for(app, &services.repo(repo));
    blocking(move || sync::preview(&ctx, &branch, &keep)).await
}

/// Sync a stack as it was previewed (`basis`), archiving the branches in `archived`.
#[tauri::command]
pub async fn sync_stack<R: Runtime>(
    app: AppHandle<R>,
    services: State<'_, AppServices>,
    repo: String,
    branch: String,
    keep: Vec<String>,
    basis: String,
    archived: Vec<String>,
    push: bool,
) -> Result<sync::Synced, String> {
    let ctx = waited_for(app, &services.repo(repo));
    blocking(move || sync::run(&ctx, &branch, &keep, &basis, &archived, push)).await
}

/// The requests of a branch and those below it, and what is missing.
#[tauri::command]
pub async fn stack_requests(
    services: State<'_, AppServices>,
    repo: String,
    branch: String,
    keep: Vec<String>,
) -> Result<requests::StackRequests, String> {
    let ctx = services.repo(repo);
    blocking(move || requests::look(&ctx, &branch, &keep)).await
}

/// Push the branches and open or change their requests, each merging into the branch below.
#[tauri::command]
#[allow(clippy::too_many_arguments)]
pub async fn open_stack_requests(
    services: State<'_, AppServices>,
    repo: String,
    branch: String,
    keep: Vec<String>,
    texts: Vec<requests::NewText>,
    draft: bool,
    link: bool,
) -> Result<requests::Opened, String> {
    let ctx = services.repo(repo);
    blocking(move || requests::open(&ctx, &branch, &keep, &texts, draft, link)).await
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::checks::test_git::sh;
    use crate::commands::testing::{App, TestRepo, invoke};
    use serde_json::json;

    #[test]
    fn the_frontend_reaches_the_stacks_service() {
        let app = App::new(tauri::generate_handler![
            stack_fits,
            stack_commits,
            stack_checks,
            sync_stack_preview,
            sync_stack,
            stack_requests,
            open_stack_requests,
        ]);
        let repo = TestRepo::new("stacks");
        let main = sh(&repo.dir, &["branch", "--show-current"]).trim().to_string();
        sh(&repo.dir, &["checkout", "-q", "-b", "feat"]);
        sh(&repo.dir, &["commit", "-q", "--allow-empty", "-m", "One"]);
        let path = repo.dir.to_string_lossy().to_string();
        let ask = |command: &str, more: serde_json::Value| {
            let mut body = json!({ "repo": path, "branch": "feat", "keep": [main] });
            body.as_object_mut().unwrap().extend(more.as_object().unwrap().clone());
            invoke(&app, command, body)
        };
        assert_eq!(ask("stack_fits", json!({})).unwrap()[0]["state"], "current");
        assert_eq!(ask("stack_commits", json!({})).unwrap()[0]["subject"], "One");
        assert_eq!(ask("stack_checks", json!({})).unwrap(), json!({ "checks": {}, "untested": [] }));
        let seen = ask("sync_stack_preview", json!({})).unwrap();
        assert_eq!(seen["branches"][0]["plan"], "current");
        let synced = ask("sync_stack", json!({ "basis": seen["basis"], "archived": [], "push": false })).unwrap();
        assert_eq!(synced["problems"], json!([]));
        assert!(ask("stack_requests", json!({})).is_err(), "no forge remote");
        assert!(ask("open_stack_requests", json!({ "texts": [], "draft": false, "link": true })).is_err());
    }
}
