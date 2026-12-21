//! Commands of the undo group (`src/gateway/undo.ts`): undo, redo and the archive.

use tauri::State;

use crate::services::AppServices;
use crate::blocking;
use crate::services::undo;
use crate::services::undo::archive;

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
}
