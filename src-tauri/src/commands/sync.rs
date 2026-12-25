//! Commands of the sync group (`src/gateway/sync.ts`): fetching, pulling, updating from a base, stashes and the file watcher.

use tauri::{AppHandle, Runtime, State};

use crate::core::saved::Answer;
use crate::services::AppServices;
use crate::blocking;
use super::waited_for;
use crate::services::rewrite::precheck::StepConflict;
use crate::services::rewrite::receipt::Receipt;
use crate::services::sync;
use crate::services::sync::autosync;
use crate::services::sync::look::{self, Looked};
use crate::services::sync::story::Story;
use crate::services::sync::watch::Watched;

/// `git fetch --all --prune` for the repository.
#[tauri::command]
pub async fn fetch_all<R: Runtime>(
    app: AppHandle<R>,
    services: State<'_, AppServices>,
    repo: String,
) -> Result<String, String> {
    let ctx = waited_for(app, &services.repo(repo));
    blocking(move || autosync::fetch_all(&ctx)).await
}

/// Fetches without being asked (focus, timer); true when a remote-tracking branch moved.
#[tauri::command]
pub async fn background_fetch(
    services: State<'_, AppServices>,
    repo: String,
    full: bool,
) -> Result<bool, String> {
    let ctx = services.repo(repo);
    blocking(move || autosync::check(&ctx, full)).await
}

/// The window shows this repository: from here on it is looked at again when the app or something
/// else changes it, and `state-changed` events follow. Replaces the previous one. Says how much
/// of it is watched; without the files, the window looks at them when it gets the focus.
#[tauri::command]
pub async fn watch_repo(
    services: State<'_, AppServices>,
    repo: String,
) -> Result<Watched, String> {
    let (watcher, ctx) = (services.watcher(), services.repo(repo));
    blocking(move || look::follow(&watcher, &ctx)).await
}

/// The window shows no repository.
#[tauri::command]
pub fn unwatch_repo(services: State<'_, AppServices>) {
    look::follow_none(&services.watcher(), &services.anywhere());
}

/// Look at the repository again now (it opened, the window got the focus, Sync): the version of
/// every part's true answer.
#[tauri::command]
pub async fn look_again(services: State<'_, AppServices>, repo: String) -> Result<Looked, String> {
    let ctx = services.repo(repo);
    blocking(move || Ok(look::now(&ctx))).await
}

/// The same once everything the app did has been looked at, without another look.
#[tauri::command]
pub async fn settled(services: State<'_, AppServices>, repo: String) -> Result<Looked, String> {
    let ctx = services.repo(repo);
    blocking(move || Ok(look::settled(&ctx))).await
}

/// Fetch the branch's remote and compare the branch with its upstream.
#[tauri::command]
pub async fn pull_check<R: Runtime>(
    app: AppHandle<R>,
    services: State<'_, AppServices>,
    repo: String,
) -> Result<sync::Divergence, String> {
    let ctx = waited_for(app, &services.repo(repo));
    blocking(move || autosync::exclusive(&ctx, || sync::pull_check(&ctx))).await
}

/// Pull the checked-out branch; `mode` is `ff` (only fast-forward), `merge` or `rebase`.
#[tauri::command]
pub async fn pull<R: Runtime>(
    app: AppHandle<R>,
    services: State<'_, AppServices>,
    repo: String,
    mode: String,
) -> Result<String, String> {
    let ctx = waited_for(app, &services.repo(repo));
    blocking(move || sync::pull(&ctx, &mode)).await
}

/// Fast-forward a branch that is not checked out to its upstream, without switching to it.
#[tauri::command]
pub async fn pull_branch<R: Runtime>(
    app: AppHandle<R>,
    services: State<'_, AppServices>,
    repo: String,
    branch: String,
) -> Result<String, String> {
    let ctx = waited_for(app, &services.repo(repo));
    blocking(move || autosync::exclusive(&ctx, || sync::pull_branch(&ctx, &branch))).await
}

/// Compare the checked-out branch with `base` (Update from), after fetching it.
#[tauri::command]
pub async fn update_check(
    services: State<'_, AppServices>,
    repo: String,
    base: String,
) -> Result<sync::Divergence, String> {
    let ctx = services.repo(repo);
    blocking(move || sync::update_check(&ctx, &base)).await
}

/// The commits only the checked-out branch has and only `base` has (the divergence story).
#[tauri::command]
pub async fn divergence_story(
    services: State<'_, AppServices>,
    repo: String,
    base: String,
) -> Result<Story, String> {
    let ctx = services.repo(repo);
    blocking(move || sync::story(&ctx, &base)).await
}

/// What a rebase of the checked-out branch onto `base` would rewrite, and what keeps the old
/// commits. Nothing is changed.
#[tauri::command]
pub async fn rebase_receipt(
    services: State<'_, AppServices>,
    repo: String,
    base: String,
) -> Result<Receipt, String> {
    let ctx = services.repo(repo);
    blocking(move || sync::rebase_receipt(&ctx, &base)).await
}

/// Conflict check for that rebase: the first commit it would stop on, if any. Nothing is changed.
#[tauri::command]
pub async fn check_rebase(
    services: State<'_, AppServices>,
    repo: String,
    base: String,
) -> Result<Option<StepConflict>, String> {
    let ctx = services.repo(repo);
    blocking(move || sync::check_rebase(&ctx, &base)).await
}

/// Bring `base` into the checked-out branch: a merge commit, or a rebase onto it (`mode`).
#[tauri::command]
pub async fn update_from<R: Runtime>(
    app: AppHandle<R>,
    services: State<'_, AppServices>,
    repo: String,
    base: String,
    mode: String,
) -> Result<String, String> {
    let ctx = waited_for(app, &services.repo(repo));
    blocking(move || sync::update_from(&ctx, &base, &mode)).await
}

/// The stash list, newest first. `since`
/// says which saved answer will do (see [`crate::core::saved`]).
#[tauri::command]
pub async fn stash_list(
    services: State<'_, AppServices>,
    repo: String,
    since: Option<u64>,
) -> Result<Answer<Vec<sync::Stash>>, String> {
    let ctx = services.repo(repo);
    blocking(move || sync::STASHES.answer(&ctx, since)).await
}

/// Stash the uncommitted changes (and untracked files if asked); returns the new stash.
#[tauri::command]
pub async fn stash_save(
    services: State<'_, AppServices>,
    repo: String,
    message: String,
    untracked: bool,
) -> Result<sync::Stash, String> {
    let ctx = services.repo(repo);
    blocking(move || sync::stash_save(&ctx, &message, untracked)).await
}

/// Apply a stash; `pop` also drops it when it applied cleanly.
#[tauri::command]
pub async fn stash_apply(
    services: State<'_, AppServices>,
    repo: String,
    hash: String,
    pop: bool,
) -> Result<String, String> {
    let ctx = services.repo(repo);
    blocking(move || sync::stash_apply(&ctx, &hash, pop)).await
}

/// Drop a stash; returns it so that it can be restored.
#[tauri::command]
pub async fn stash_drop(
    services: State<'_, AppServices>,
    repo: String,
    hash: String,
) -> Result<sync::Stash, String> {
    let ctx = services.repo(repo);
    blocking(move || sync::stash_drop(&ctx, &hash)).await
}

/// Put a dropped stash back on the list (its commit is still in the object store).
#[tauri::command]
pub async fn stash_restore(
    services: State<'_, AppServices>,
    repo: String,
    hash: String,
    message: String,
    branch: Option<String>,
) -> Result<String, String> {
    let ctx = services.repo(repo);
    blocking(move || sync::stash_restore(&ctx, &hash, &message, branch.as_deref())).await
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::commands::testing::{App, TestRepo, invoke};
    use crate::checks::test_git::sh;
    use serde_json::json;
    use std::time::Duration;

    fn app() -> App {
        App::new(tauri::generate_handler![
            fetch_all,
            background_fetch,
            watch_repo,
            unwatch_repo,
            pull_check,
            pull,
            pull_branch,
            update_check,
            divergence_story,
            rebase_receipt,
            check_rebase,
            update_from,
            stash_list,
            stash_save,
            stash_apply,
            stash_drop,
            stash_restore,
        ])
    }

    #[test]
    fn the_frontend_fetches_and_pulls() {
        let r = TestRepo::new("sync-pull").with_origin();
        let (repo, app) = (r.path(), app());
        let at = json!({ "repo": repo });
        // Someone else pushes to main and to a new branch.
        sh(&r.root, &["clone", "-q", "origin.git", "other"]);
        let other = r.root.join("other");
        let push = |branch: &str, message: &str| {
            sh(&other, &["commit", "-q", "--allow-empty", "-m", message]);
            sh(&other, &["push", "-q", "origin", &format!("HEAD:{branch}")]);
        };
        push("main", "theirs");
        let check = json!({ "repo": repo, "full": false });
        assert_eq!(
            invoke(&app, "background_fetch", check.clone()),
            Ok(json!(true))
        );
        assert_eq!(invoke(&app, "background_fetch", check), Ok(json!(false)));
        let state = invoke(&app, "pull_check", at.clone()).unwrap();
        assert_eq!(
            (&state["ahead"], &state["behind"]),
            (&json!(0), &json!(1)),
            "{state}"
        );
        invoke(&app, "pull", json!({ "repo": repo, "mode": "ff" })).unwrap();
        assert_eq!(r.git(&["log", "-1", "--format=%s"]), "theirs");

        push("feat", "feature");
        invoke(&app, "fetch_all", at).unwrap();
        r.git(&["branch", "-q", "feat", "origin/feat"]);
        push("feat", "more");
        invoke(
            &app,
            "pull_branch",
            json!({ "repo": repo, "branch": "feat" }),
        )
        .unwrap();
        assert_eq!(r.git(&["log", "-1", "--format=%s", "feat"]), "more");
        let state = invoke(
            &app,
            "update_check",
            json!({ "repo": repo, "base": "feat" }),
        )
        .unwrap();
        assert_eq!(state["behind"], json!(2), "{state}");
        let args = json!({ "repo": repo, "base": "feat" });
        let story = invoke(&app, "divergence_story", args.clone()).unwrap();
        assert_eq!(story["theirs"].as_array().unwrap().len(), 2, "{story}");
        let receipt = invoke(&app, "rebase_receipt", args.clone()).unwrap();
        assert_eq!(receipt["branch"], json!("main"), "{receipt}");
        assert_eq!(invoke(&app, "check_rebase", args), Ok(json!(null)));
        let args = json!({ "repo": repo, "base": "feat", "mode": "merge" });
        invoke(&app, "update_from", args).unwrap();
        assert!(r.git(&["log", "--format=%s"]).contains("more"));
    }

    #[test]
    fn the_frontend_stashes() {
        let r = TestRepo::new("sync-stash");
        let (repo, app) = (r.path(), app());
        let list = || invoke(&app, "stash_list", json!({ "repo": repo })).unwrap()["value"].take();
        r.write("a.txt", "changed\n");

        let args = json!({ "repo": repo, "message": "half done", "untracked": true });
        let stash = invoke(&app, "stash_save", args).unwrap();
        let hash = stash["hash"].clone();
        assert_eq!(list().as_array().unwrap().len(), 1);
        invoke(
            &app,
            "stash_apply",
            json!({ "repo": repo, "hash": hash, "pop": false }),
        )
        .unwrap();
        assert_eq!(r.git(&["diff", "--name-only"]), "a.txt");
        invoke(&app, "stash_drop", json!({ "repo": repo, "hash": hash })).unwrap();
        assert_eq!(list(), json!([]));
        let args = json!({ "repo": repo, "hash": hash, "message": "half done", "branch": "main" });
        invoke(&app, "stash_restore", args).unwrap();
        assert_eq!(list()[0]["hash"], hash);
    }

    #[test]
    fn a_change_outside_the_app_reaches_the_window() {
        let r = TestRepo::new("sync-watch");
        let (repo, app) = (r.path(), app());
        let changes = app.listen("state-changed");
        invoke(&app, "watch_repo", json!({ "repo": repo })).unwrap();
        r.write("a.txt", "changed\n");
        let change = changes
            .recv_timeout(Duration::from_secs(10))
            .expect("an event");
        // The path as the frontend sent it, which it compares with the open repository's.
        assert_eq!(change["repo"], json!(repo));
        let looked: Vec<_> = change["versions"].as_object().unwrap().keys().collect();
        assert_eq!(looked, ["operation", "status"]);
        invoke(&app, "unwatch_repo", json!({})).unwrap();
    }
}
