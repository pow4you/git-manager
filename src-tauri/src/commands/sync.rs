//! Commands of the sync group (`src/gateway/sync.ts`): fetching, pulling, updating from a base, stashes and the file watcher.

use tauri::{AppHandle, Emitter, State};

use crate::services::AppServices;
use crate::{autosync, blocking, cleanup, sync, tags, watch};

/// `git fetch --all --prune` for the repository.
#[tauri::command]
pub async fn fetch_all(services: State<'_, AppServices>, repo: String) -> Result<String, String> {
    let ctx = services.repo(&repo);
    blocking(move || {
        let out = autosync::exclusive(|| cleanup::fetch(&ctx))?;
        tags::refresh(&ctx);
        Ok(out)
    })
    .await
}

/// Fetches without being asked (focus, timer); true when a remote-tracking branch moved.
#[tauri::command]
pub async fn background_fetch(
    services: State<'_, AppServices>,
    repo: String,
    full: bool,
) -> Result<bool, String> {
    let ctx = services.repo(&repo);
    blocking(move || {
        let changed = autosync::background_fetch(&ctx, full)?;
        if full {
            tags::refresh(&ctx);
        }
        Ok(changed)
    })
    .await
}

/// Watches the open repository and sends `repo-changed` events; replaces the previous watcher.
#[tauri::command]
pub async fn watch_repo(app: AppHandle, repo: String) -> Result<(), String> {
    blocking(move || {
        watch::start(&repo, move |change| {
            let _ = app.emit("repo-changed", change);
        })
    })
    .await
}

#[tauri::command]
pub fn unwatch_repo() {
    watch::stop();
}

/// Fetch the branch's remote and compare the branch with its upstream.
#[tauri::command]
pub async fn pull_check(
    services: State<'_, AppServices>,
    repo: String,
) -> Result<sync::Divergence, String> {
    let ctx = services.repo(repo);
    blocking(move || autosync::exclusive(|| sync::pull_check(&ctx))).await
}

/// Pull the checked-out branch; `mode` is `ff` (only fast-forward), `merge` or `rebase`.
#[tauri::command]
pub async fn pull(
    services: State<'_, AppServices>,
    repo: String,
    mode: String,
) -> Result<String, String> {
    let ctx = services.repo(repo);
    blocking(move || sync::pull(&ctx, &mode)).await
}

/// Fast-forward a branch that is not checked out to its upstream, without switching to it.
#[tauri::command]
pub async fn pull_branch(
    services: State<'_, AppServices>,
    repo: String,
    branch: String,
) -> Result<String, String> {
    let ctx = services.repo(repo);
    blocking(move || autosync::exclusive(|| sync::pull_branch(&ctx, &branch))).await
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

/// Bring `base` into the checked-out branch: a merge commit, or a rebase onto it (`mode`).
#[tauri::command]
pub async fn update_from(
    services: State<'_, AppServices>,
    repo: String,
    base: String,
    mode: String,
) -> Result<String, String> {
    let ctx = services.repo(repo);
    blocking(move || sync::update_from(&ctx, &base, &mode)).await
}

/// The stash list, newest first.
#[tauri::command]
pub async fn stash_list(
    services: State<'_, AppServices>,
    repo: String,
) -> Result<Vec<sync::Stash>, String> {
    let ctx = services.repo(repo);
    blocking(move || sync::stash_list(&ctx)).await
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
