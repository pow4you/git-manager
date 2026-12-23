//! Queue: pushes and commits queued for a set time, and drip-feed pushes. See
//! [`crate::services::queue`]. Every change answers with the whole queue, as the frontend shows it.

use tauri::{AppHandle, Emitter, Runtime, State};

use crate::blocking;
use crate::services::AppServices;
use crate::services::changes::engine::{LaneChoice, PlannedCommit};
use crate::services::queue::{self, DripSource, Outcome, QueueState};

/// The queue and the state of its scheduled task.
#[tauri::command]
pub async fn queue_list(services: State<'_, AppServices>) -> Result<QueueState, String> {
    let queue = services.queue()?;
    blocking(move || queue.state()).await
}

/// Queue a push of a whole branch at `due` (Unix seconds).
#[tauri::command]
pub async fn queue_push(
    services: State<'_, AppServices>,
    repo: String,
    branch: String,
    due: i64,
) -> Result<QueueState, String> {
    let (queue, ctx) = (services.queue()?, services.repo(repo));
    blocking(move || {
        queue
            .add_push(&ctx, &branch, due)
            .and_then(|_| queue.state())
    })
    .await
}

/// The commits a drip-feed would push one by one.
#[tauri::command]
pub async fn drip_source(
    services: State<'_, AppServices>,
    repo: String,
    branch: String,
) -> Result<DripSource, String> {
    let ctx = services.repo(repo);
    blocking(move || queue::drip_source(&ctx, &branch)).await
}

/// Queue one push per unpushed commit of `branch`, at the given times (one per commit, in
/// order). Without `allow_failing` it refuses past a commit that failed its check.
#[tauri::command]
pub async fn queue_drip(
    services: State<'_, AppServices>,
    repo: String,
    branch: String,
    dues: Vec<i64>,
    allow_failing: Option<bool>,
) -> Result<QueueState, String> {
    let (queue, ctx) = (services.queue()?, services.repo(repo));
    blocking(move || {
        queue
            .add_drip(&ctx, &branch, &dues, allow_failing.unwrap_or(false))
            .and_then(|_| queue.state())
    })
    .await
}

/// Queue a reviewed plan, whose commits go on their branches at `due`.
#[tauri::command]
pub async fn queue_commit(
    services: State<'_, AppServices>,
    repo: String,
    commits: Vec<PlannedCommit>,
    lanes: Vec<LaneChoice>,
    merge_back: bool,
    due: i64,
) -> Result<QueueState, String> {
    let (queue, ctx) = (services.queue()?, services.repo(repo));
    blocking(move || {
        queue
            .add_plan(&ctx, &commits, &lanes, merge_back, due)
            .and_then(|_| queue.state())
    })
    .await
}

/// Remove a queued item; with `rest`, also the later steps of its drip-feed.
#[tauri::command]
pub async fn queue_cancel(
    services: State<'_, AppServices>,
    id: String,
    rest: bool,
) -> Result<QueueState, String> {
    let queue = services.queue()?;
    blocking(move || queue.cancel(&id, rest).and_then(|_| queue.state())).await
}

/// Make an item due now and run what is due right away; the window hears `queue-ran`.
#[tauri::command]
pub async fn queue_run_now<R: Runtime>(
    app: AppHandle<R>,
    services: State<'_, AppServices>,
    id: String,
) -> Result<Vec<Outcome>, String> {
    let queue = services.queue()?;
    let outcomes = blocking(move || queue.run_now(&id)).await?;
    Ok(tell_ran(&app, outcomes))
}

/// Remove the finished items from the queue.
#[tauri::command]
pub async fn queue_clear_finished(services: State<'_, AppServices>) -> Result<QueueState, String> {
    let queue = services.queue()?;
    blocking(move || queue.clear_finished().and_then(|_| queue.state())).await
}

/// Tell the window what ran (`queue-ran`), as the background runner does.
fn tell_ran<R: Runtime>(app: &AppHandle<R>, outcomes: Vec<Outcome>) -> Vec<Outcome> {
    let _ = app.emit("queue-ran", &outcomes);
    outcomes
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::commands::testing::{App, invoke};
    use crate::checks::test_git::sh;
    use serde_json::json;

    #[test]
    fn the_frontend_reaches_the_queue_service() {
        let root =
            std::env::temp_dir().join(format!("git-manager-cmd-queue-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&root);
        let (origin, dir) = (root.join("origin.git"), root.join("repo"));
        std::fs::create_dir_all(&dir).unwrap();
        sh(&root, &["init", "-q", "--bare", "origin.git"]);
        sh(&dir, &["init", "-q", "-b", "main"]);
        sh(&dir, &["remote", "add", "origin", origin.to_str().unwrap()]);
        sh(&dir, &["commit", "-q", "--allow-empty", "-m", "first"]);
        let repo = dir.to_string_lossy().to_string();
        let app = App::with(
            AppServices::with_config_dir(root.join("config")),
            tauri::generate_handler![
                queue_list,
                queue_push,
                drip_source,
                queue_drip,
                queue_commit,
                queue_cancel,
                queue_run_now,
                queue_clear_finished,
            ],
        );

        let state = invoke(&app, "queue_list", json!({})).unwrap();
        assert_eq!(state["items"], json!([]));
        assert_eq!(state["scheduler"]["supported"], json!(false));

        let src = invoke(
            &app,
            "drip_source",
            json!({ "repo": repo, "branch": "main" }),
        )
        .unwrap();
        assert_eq!(src["remote"], json!("origin"));
        assert_eq!(src["commits"].as_array().unwrap().len(), 1);

        // Far in the future, so only "run now" sends it.
        let state = invoke(
            &app,
            "queue_push",
            json!({ "repo": repo, "branch": "main", "due": 4_000_000_000i64 }),
        )
        .unwrap();
        assert_eq!(state["items"][0]["label"], json!("Push main to origin"));
        let id = state["items"][0]["id"].as_str().unwrap().to_string();

        let ran = invoke(&app, "queue_run_now", json!({ "id": id })).unwrap();
        assert_eq!(ran[0]["ok"], json!(true), "{ran}");
        assert_eq!(
            sh(&origin, &["rev-parse", "main"]),
            sh(&dir, &["rev-parse", "main"])
        );

        let state = invoke(&app, "queue_clear_finished", json!({})).unwrap();
        assert_eq!(state["items"], json!([]));
        assert_eq!(
            invoke(&app, "queue_cancel", json!({ "id": id, "rest": false })),
            Err(json!("That item is no longer queued."))
        );
        assert_eq!(
            invoke(
                &app,
                "queue_commit",
                json!({ "repo": repo, "commits": [], "lanes": [], "mergeBack": false, "due": 0 })
            ),
            Err(json!("Put some changes into a commit first."))
        );
        drop(app);
        let _ = std::fs::remove_dir_all(&root);
    }
}
