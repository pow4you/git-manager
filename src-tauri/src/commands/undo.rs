//! Commands of the undo group (`src/gateway/undo.ts`): undo, redo and the archive.

use tauri::State;

use crate::services::AppServices;
use crate::blocking;
use crate::services::undo;
use crate::services::undo::{archive, lost, timeline};

/// Put every ref of the newest operation back where it was.
#[tauri::command]
pub async fn undo_last(services: State<'_, AppServices>, repo: String) -> Result<String, String> {
    let ctx = services.repo(repo);
    blocking(move || undo::undo_last(&ctx)).await
}

/// Apply the newest undone operation again.
#[tauri::command]
pub async fn redo_last(services: State<'_, AppServices>, repo: String) -> Result<String, String> {
    let ctx = services.repo(repo);
    blocking(move || undo::redo_last(&ctx)).await
}

/// Archived branches, stashes and detached work, newest first; prunes entries older than
/// `keep_days` (0 keeps them all).
#[tauri::command]
pub async fn archive_list(
    services: State<'_, AppServices>,
    repo: String,
    keep_days: u32,
) -> Result<Vec<archive::Archived>, String> {
    let ctx = services.repo(repo);
    blocking(move || Ok(archive::list(&ctx, keep_days))).await
}

/// Bring an archived branch or stash back.
#[tauri::command]
pub async fn archive_restore(
    services: State<'_, AppServices>,
    repo: String,
    ref_name: String,
) -> Result<String, String> {
    let ctx = services.repo(repo);
    blocking(move || archive::restore(&ctx, &ref_name)).await
}

/// Remove an archive entry for good.
#[tauri::command]
pub async fn archive_forget(
    services: State<'_, AppServices>,
    repo: String,
    ref_name: String,
) -> Result<String, String> {
    let ctx = services.repo(repo);
    blocking(move || archive::forget(&ctx, &ref_name)).await
}

/// What the repository was like after every operation, newest first.
#[tauri::command]
pub async fn timeline_list(services: State<'_, AppServices>, repo: String) -> Result<timeline::Timeline, String> {
    let ctx = services.repo(repo);
    blocking(move || Ok(timeline::list(&ctx))).await
}

/// The graph, the branches and the uncommitted files as they were at a point of the timeline.
#[tauri::command]
pub async fn timeline_at(
    services: State<'_, AppServices>,
    repo: String,
    id: String,
) -> Result<timeline::restore::Then, String> {
    let ctx = services.repo(repo);
    blocking(move || timeline::restore::at(&ctx, &id)).await
}

/// Go back to everything as it was at a point.
#[tauri::command]
pub async fn timeline_restore(services: State<'_, AppServices>, repo: String, id: String) -> Result<String, String> {
    let ctx = services.repo(repo);
    blocking(move || timeline::restore::everything(&ctx, &id)).await
}

/// Put one local branch back where it was at a point.
#[tauri::command]
pub async fn timeline_restore_branch(
    services: State<'_, AppServices>,
    repo: String,
    id: String,
    name: String,
) -> Result<String, String> {
    let ctx = services.repo(repo);
    blocking(move || timeline::restore::branch(&ctx, &id, &name)).await
}

/// Bring the uncommitted changes of a point back.
#[tauri::command]
pub async fn timeline_restore_work(
    services: State<'_, AppServices>,
    repo: String,
    id: String,
) -> Result<String, String> {
    let ctx = services.repo(repo);
    blocking(move || timeline::restore::work(&ctx, &id)).await
}

/// Whether this repository's snapshots have the untracked files too.
#[tauri::command]
pub async fn timeline_untracked(services: State<'_, AppServices>, repo: String, on: bool) -> Result<(), String> {
    let ctx = services.repo(repo);
    blocking(move || timeline::set_untracked(&ctx, on)).await
}

/// Lost commits and stashes, newest first; `deep` also finds what nothing points to at all.
#[tauri::command]
pub async fn lost_list(services: State<'_, AppServices>, repo: String, deep: bool) -> Result<Vec<lost::Lost>, String> {
    let ctx = services.repo(repo);
    blocking(move || lost::list(&ctx, deep)).await
}

/// Put a lost stash back on the stash list.
#[tauri::command]
pub async fn lost_restore(services: State<'_, AppServices>, repo: String, hash: String) -> Result<String, String> {
    let ctx = services.repo(repo);
    blocking(move || lost::restore_stash(&ctx, &hash)).await
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::commands::testing::{App, TestRepo, invoke};
    use serde_json::json;

    #[test]
    fn the_frontend_reaches_the_undo_service() {
        let r = TestRepo::new("undo");
        r.git(&["switch", "-q", "-c", "side"]);
        let tip = r.commit("b.txt", "two\n", "second");
        r.git(&["switch", "-q", "main"]);
        let repo = r.path();
        let app = App::new(tauri::generate_handler![
            crate::commands::branches::delete_branch,
            undo_last,
            redo_last,
            archive_list,
            archive_restore,
            archive_forget,
        ]);
        let branches = || r.git(&["branch", "--format=%(refname:short)"]);

        invoke(
            &app,
            "delete_branch",
            json!({ "repo": repo, "name": "side" }),
        )
        .unwrap();
        assert_eq!(branches(), "main");
        // `keepDays`, as the frontend spells it.
        let list = invoke(
            &app,
            "archive_list",
            json!({ "repo": repo, "keepDays": 30 }),
        )
        .unwrap();
        assert_eq!(list[0]["name"], json!("side"), "{list}");
        assert_eq!(list[0]["hash"], json!(tip));

        assert_eq!(
            invoke(&app, "undo_last", json!({ "repo": repo })),
            Ok(json!("Undid \"Delete branch side\""))
        );
        assert_eq!(branches(), "main\nside");
        invoke(&app, "redo_last", json!({ "repo": repo })).unwrap();
        assert_eq!(branches(), "main");
        assert_eq!(
            invoke(&app, "redo_last", json!({ "repo": repo })),
            Err(json!("Nothing to redo."))
        );

        let ref_name = list[0]["refName"].as_str().unwrap();
        invoke(
            &app,
            "archive_restore",
            json!({ "repo": repo, "refName": ref_name }),
        )
        .unwrap();
        assert_eq!(r.git(&["rev-parse", "side"]), tip);
        invoke(
            &app,
            "delete_branch",
            json!({ "repo": repo, "name": "side" }),
        )
        .unwrap();
        let list = invoke(
            &app,
            "archive_list",
            json!({ "repo": repo, "keepDays": 30 }),
        )
        .unwrap();
        for item in list.as_array().unwrap() {
            let args = json!({ "repo": repo, "refName": item["refName"] });
            invoke(&app, "archive_forget", args).unwrap();
        }
        assert_eq!(
            invoke(
                &app,
                "archive_list",
                json!({ "repo": repo, "keepDays": 30 })
            ),
            Ok(json!([]))
        );
    }

    #[test]
    fn the_frontend_reaches_the_timeline() {
        let r = TestRepo::new("timeline");
        r.git(&["switch", "-q", "-c", "side"]);
        let tip = r.commit("b.txt", "two\n", "second");
        r.git(&["switch", "-q", "main"]);
        let repo = r.path();
        let app = App::new(tauri::generate_handler![
            crate::commands::branches::delete_branch,
            timeline_list,
            timeline_at,
            timeline_restore,
            timeline_restore_branch,
            timeline_restore_work,
            timeline_untracked,
            lost_list,
            lost_restore,
        ]);
        let list = || invoke(&app, "timeline_list", json!({ "repo": repo })).unwrap();
        let id = list()["points"][0]["id"].clone();
        invoke(&app, "delete_branch", json!({ "repo": repo, "name": "side" })).unwrap();
        let now = list();
        assert_eq!(now["points"][0]["label"], json!("Delete branch side"), "{now}");
        assert_eq!(now["points"][0]["next"], json!(true));

        let then = invoke(&app, "timeline_at", json!({ "repo": repo, "id": id })).unwrap();
        assert_eq!(then["branches"][0], json!({ "name": "side", "then": tip, "now": null, "elsewhere": null }));
        assert_eq!(then["graph"]["rows"][0]["hash"], json!(tip));
        invoke(&app, "timeline_restore_branch", json!({ "repo": repo, "id": id, "name": "side" })).unwrap();
        assert_eq!(r.git(&["rev-parse", "side"]), tip);
        invoke(&app, "timeline_restore", json!({ "repo": repo, "id": id })).unwrap();

        std::fs::write(std::path::Path::new(&repo).join("new.txt"), "new").unwrap();
        invoke(&app, "timeline_untracked", json!({ "repo": repo, "on": true })).unwrap();
        let now = list();
        assert_eq!((&now["untracked"], &now["points"][0]["files"]), (&json!(true), &json!(1)), "{now}");
        let id = now["points"][0]["id"].clone();
        invoke(&app, "timeline_restore_work", json!({ "repo": repo, "id": id })).unwrap();

        assert_eq!(invoke(&app, "lost_list", json!({ "repo": repo, "deep": true })), Ok(json!([])));
        assert!(invoke(&app, "lost_restore", json!({ "repo": repo, "hash": "0123" })).is_err());
    }
}
