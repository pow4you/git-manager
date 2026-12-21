//! Commands of the undo group (`src/gateway/undo.ts`): undo, redo and the archive.

use tauri::State;

use crate::services::AppServices;
use crate::{archive, blocking, undo};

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
