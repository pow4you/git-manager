//! Tags: the remotes' tags, naming, creating, deleting and pushing. See [`crate::services::tags`].

use tauri::State;

use crate::blocking;
use crate::services::AppServices;
use crate::services::tags::{self, RemoteTags};

/// The tags each remote had when last asked, and the local ones; no network.
#[tauri::command]
pub async fn remote_tags(
    services: State<'_, AppServices>,
    repo: String,
) -> Result<RemoteTags, String> {
    let ctx = services.repo(repo);
    blocking(move || Ok(tags::remote_tags(&ctx))).await
}

/// Ask every remote for its tags (`git ls-remote --tags`) and keep the answer.
#[tauri::command]
pub async fn refresh_remote_tags(
    services: State<'_, AppServices>,
    repo: String,
) -> Result<RemoteTags, String> {
    let ctx = services.repo(repo);
    blocking(move || Ok(tags::refresh(&ctx))).await
}

/// Why this cannot be a new tag's name, if it cannot.
#[tauri::command]
pub async fn tag_name_problem(
    services: State<'_, AppServices>,
    repo: String,
    name: String,
) -> Result<Option<String>, String> {
    let ctx = services.repo(repo);
    blocking(move || Ok(tags::name_problem(&ctx, &name))).await
}

/// Tag a commit; annotated when there is a message. Undoable.
#[tauri::command]
pub async fn create_tag(
    services: State<'_, AppServices>,
    repo: String,
    name: String,
    target: String,
    message: String,
) -> Result<String, String> {
    let ctx = services.repo(repo);
    blocking(move || tags::create(&ctx, &name, &target, &message)).await
}

/// Delete a local tag. Undoable.
#[tauri::command]
pub async fn delete_tag(
    services: State<'_, AppServices>,
    repo: String,
    name: String,
) -> Result<String, String> {
    let ctx = services.repo(repo);
    blocking(move || tags::delete(&ctx, &name)).await
}

/// Push one tag to a remote, never forced.
#[tauri::command]
pub async fn push_tag(
    services: State<'_, AppServices>,
    repo: String,
    remote: String,
    name: String,
) -> Result<String, String> {
    let ctx = services.repo(repo);
    blocking(move || tags::push(&ctx, &remote, &name)).await
}

/// Push every tag to a remote, never forced.
#[tauri::command]
pub async fn push_all_tags(
    services: State<'_, AppServices>,
    repo: String,
    remote: String,
) -> Result<String, String> {
    let ctx = services.repo(repo);
    blocking(move || tags::push_all(&ctx, &remote)).await
}

/// Delete a tag on a remote; the local tag stays.
#[tauri::command]
pub async fn delete_remote_tag(
    services: State<'_, AppServices>,
    repo: String,
    remote: String,
    name: String,
) -> Result<String, String> {
    let ctx = services.repo(repo);
    blocking(move || tags::delete_remote(&ctx, &remote, &name)).await
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::commands::testing::{App, invoke};
    use crate::checks::test_git::sh;
    use serde_json::json;

    fn app() -> App {
        App::new(tauri::generate_handler![
            remote_tags,
            refresh_remote_tags,
            tag_name_problem,
            create_tag,
            delete_tag,
            push_tag,
            push_all_tags,
            delete_remote_tag,
        ])
    }

    #[test]
    fn the_frontend_reaches_the_tags_service() {
        let dir = std::env::temp_dir().join(format!("git-manager-cmd-tags-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).unwrap();
        sh(&dir, &["init", "-q", "-b", "main"]);
        sh(&dir, &["commit", "-q", "--allow-empty", "-m", "first"]);
        let repo = dir.to_string_lossy().to_string();
        let app = app();

        assert_eq!(
            invoke(
                &app,
                "tag_name_problem",
                json!({ "repo": repo, "name": "" })
            ),
            Ok(json!("Give the tag a name."))
        );
        let made = invoke(
            &app,
            "create_tag",
            json!({ "repo": repo, "name": "v1", "target": "HEAD", "message": "" }),
        );
        assert!(
            made.as_ref()
                .is_ok_and(|m| m.as_str().unwrap().ends_with("as v1.")),
            "{made:?}"
        );
        let tags = invoke(&app, "remote_tags", json!({ "repo": repo })).unwrap();
        assert!(tags["local"].get("v1").is_some(), "{tags}");
        assert_eq!(
            invoke(&app, "delete_tag", json!({ "repo": repo, "name": "v1" })),
            Ok(json!("Deleted the tag v1."))
        );
        assert_eq!(
            invoke(&app, "delete_tag", json!({ "repo": repo, "name": "v1" })),
            Err(json!("There is no tag named v1."))
        );
        let _ = std::fs::remove_dir_all(&dir);
    }
}
