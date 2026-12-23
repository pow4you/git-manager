//! Worktrees: listing, adding, removing and pruning them. See [`crate::services::worktrees`].

use tauri::State;

use crate::blocking;
use crate::services::AppServices;
use crate::services::worktrees::{self, Worktree};

/// Every worktree of the repository, the main one first, with its uncommitted changes counted.
#[tauri::command]
pub async fn list_worktrees(
    services: State<'_, AppServices>,
    repo: String,
) -> Result<Vec<Worktree>, String> {
    let ctx = services.repo(repo);
    blocking(move || worktrees::list(&ctx)).await
}

/// The uncommitted changes of a worktree (`git status` lines), shown before removing it.
#[tauri::command]
pub async fn worktree_changes(
    services: State<'_, AppServices>,
    path: String,
) -> Result<Vec<String>, String> {
    let worktree = services.repo(path);
    blocking(move || worktrees::changes(&worktree)).await
}

/// Where a new worktree for this branch or name goes by default: `<repo>-<name>` next to it.
#[tauri::command]
pub async fn worktree_default_path(
    services: State<'_, AppServices>,
    repo: String,
    name: String,
) -> Result<String, String> {
    let ctx = services.repo(repo);
    blocking(move || worktrees::default_path(&ctx, &name)).await
}

/// `git worktree add`: a new branch at `start`, the local branch `start`, or `start` detached.
#[tauri::command]
pub async fn add_worktree(
    services: State<'_, AppServices>,
    repo: String,
    path: String,
    start: String,
    new_branch: Option<String>,
) -> Result<String, String> {
    let ctx = services.repo(repo);
    blocking(move || worktrees::add(&ctx, &path, &start, new_branch.as_deref())).await
}

/// `git worktree remove`; `force` after the user saw its changes (`seen`) and agreed.
#[tauri::command]
pub async fn remove_worktree(
    services: State<'_, AppServices>,
    repo: String,
    path: String,
    force: bool,
    seen: Vec<String>,
) -> Result<String, String> {
    let ctx = services.repo(repo);
    blocking(move || worktrees::remove(&ctx, &path, force, &seen)).await
}

/// `git worktree prune`: forget worktrees whose folders are gone.
#[tauri::command]
pub async fn prune_worktrees(
    services: State<'_, AppServices>,
    repo: String,
) -> Result<String, String> {
    let ctx = services.repo(repo);
    blocking(move || worktrees::prune(&ctx)).await
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::commands::testing::{App, invoke};
    use crate::checks::test_git::sh;
    use serde_json::json;

    fn app() -> App {
        App::new(tauri::generate_handler![
            list_worktrees,
            worktree_changes,
            worktree_default_path,
            add_worktree,
            remove_worktree,
            prune_worktrees,
        ])
    }

    #[test]
    fn the_frontend_reaches_the_worktrees_service() {
        let root =
            std::env::temp_dir().join(format!("git-manager-cmd-worktrees-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&root);
        let dir = root.join("repo");
        std::fs::create_dir_all(&dir).unwrap();
        sh(&dir, &["init", "-q", "-b", "main"]);
        sh(&dir, &["commit", "-q", "--allow-empty", "-m", "first"]);
        let repo = dir.to_string_lossy().to_string();
        let app = app();

        let path = invoke(
            &app,
            "worktree_default_path",
            json!({ "repo": repo, "name": "feat/x" }),
        )
        .unwrap();
        let path = path.as_str().unwrap().to_string();
        assert!(path.ends_with("repo-feat-x"), "{path}");
        // `newBranch`, as the frontend spells it.
        assert_eq!(
            invoke(
                &app,
                "add_worktree",
                json!({ "repo": repo, "path": path, "start": "main", "newBranch": "feat/x" })
            ),
            Ok(json!(format!("Made a worktree in {path}.")))
        );
        let list = invoke(&app, "list_worktrees", json!({ "repo": repo })).unwrap();
        assert_eq!(list.as_array().unwrap().len(), 2, "{list}");
        assert_eq!(list[1]["branch"], json!("feat/x"));

        std::fs::write(std::path::Path::new(&path).join("new.txt"), "x").unwrap();
        let seen = invoke(&app, "worktree_changes", json!({ "path": path })).unwrap();
        assert_eq!(seen, json!(["?? new.txt"]));
        assert_eq!(
            invoke(
                &app,
                "remove_worktree",
                json!({ "repo": repo, "path": path, "force": false, "seen": [] })
            ),
            Err(json!("repo-feat-x has uncommitted changes."))
        );
        assert_eq!(
            invoke(
                &app,
                "remove_worktree",
                json!({ "repo": repo, "path": path, "force": true, "seen": seen })
            ),
            Ok(json!("Removed the worktree repo-feat-x. Its uncommitted changes are in the Archive."))
        );
        assert_eq!(
            invoke(&app, "prune_worktrees", json!({ "repo": repo })),
            Ok(json!("Forgot worktrees whose folders were gone."))
        );
        let _ = std::fs::remove_dir_all(&root);
    }
}
