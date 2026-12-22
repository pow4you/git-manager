//! Remotes: listing them, choosing the main one and removing one. See [`crate::services::remotes`].

use tauri::State;

use crate::blocking;
use crate::services::AppServices;
use crate::services::remotes::{self, Remote};

/// Every remote, with its address, whether it is the main one, and what follows it.
#[tauri::command]
pub async fn list_remotes(
    services: State<'_, AppServices>,
    repo: String,
) -> Result<Vec<Remote>, String> {
    let ctx = services.repo(repo);
    blocking(move || remotes::list(&ctx)).await
}

/// Make a remote the main one (`git config checkout.defaultRemote`).
#[tauri::command]
pub async fn set_main_remote(
    services: State<'_, AppServices>,
    repo: String,
    name: String,
) -> Result<String, String> {
    let ctx = services.repo(repo);
    blocking(move || remotes::set_main(&ctx, &name)).await
}

/// `git remote remove`, and the request heads fetched from it.
#[tauri::command]
pub async fn remove_remote(
    services: State<'_, AppServices>,
    repo: String,
    name: String,
) -> Result<String, String> {
    let ctx = services.repo(repo);
    blocking(move || remotes::remove(&ctx, &name)).await
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::commands::testing::{App, TestRepo, invoke};
    use crate::core::repo_ctx::RepoCtx;
    use crate::services::branches;
    use serde_json::json;

    #[test]
    fn the_frontend_reaches_the_remotes_service() {
        let r = TestRepo::new("remotes").with_origin();
        let origin = r.root.join("origin.git").to_string_lossy().into_owned();
        r.git(&["remote", "add", "backup", &origin]);
        r.git(&["push", "-q", "backup", "main", "main:refs/heads/trunk"]);
        r.git(&["fetch", "-q", "backup"]);
        r.git(&["branch", "-q", "--track", "trunk", "backup/trunk"]);
        r.git(&["update-ref", "refs/pull/backup/7", "HEAD"]);
        r.git(&["update-ref", "refs/pull/origin/7", "HEAD"]);
        r.git(&["symbolic-ref", "refs/remotes/backup/HEAD", "refs/remotes/backup/trunk"]);
        let app = App::new(tauri::generate_handler![
            list_remotes,
            set_main_remote,
            remove_remote
        ]);
        let repo = json!({ "repo": r.path() });
        let named = |name: &str| json!({ "repo": r.path(), "name": name });
        let default = || branches::list(&RepoCtx::open(&r.dir)).unwrap().default_branch;

        let list = invoke(&app, "list_remotes", repo.clone()).unwrap();
        assert_eq!(
            list,
            json!([
                { "name": "backup", "url": origin, "main": false, "branches": 2, "trackedBy": ["trunk"] },
                { "name": "origin", "url": origin, "main": true, "branches": 1, "trackedBy": ["main"] },
            ])
        );
        assert_eq!(default().as_deref(), Some("main"));

        assert_eq!(
            invoke(&app, "set_main_remote", named("backup")),
            Ok(json!("backup is the main remote now."))
        );
        let list = invoke(&app, "list_remotes", repo.clone()).unwrap();
        assert_eq!(list[0]["main"], json!(true), "{list}");
        // The main remote's HEAD names the default branch.
        assert_eq!(default().as_deref(), Some("trunk"));

        assert_eq!(
            invoke(&app, "remove_remote", named("backup")),
            Ok(json!("Removed the remote backup."))
        );
        let list = invoke(&app, "list_remotes", repo).unwrap();
        assert_eq!(list.as_array().unwrap().len(), 1, "{list}");
        assert_eq!(list[0]["main"], json!(true), "{list}");
        assert_eq!(default().as_deref(), Some("main"));
        // The branch stays, and so do the other remote's request heads.
        r.git(&["rev-parse", "refs/heads/trunk"]);
        assert_eq!(
            r.git(&["for-each-ref", "--format=%(refname)", "refs/pull"]),
            "refs/pull/origin/7"
        );
        assert_eq!(
            invoke(&app, "remove_remote", named("backup")),
            Err(json!("There is no remote named backup."))
        );
    }
}
