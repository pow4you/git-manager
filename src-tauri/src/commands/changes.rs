//! Commands of the changes group (`src/gateway/changes.ts`): the working tree, staging, commits and Suggest split.

use std::path::PathBuf;

use tauri::State;

use crate::services::AppServices;
use crate::{blocking, changes, commit_plan, repo_state, suggest};

/// The working tree's changed files, staged and unstaged.
#[tauri::command]
pub async fn working_status(
    services: State<'_, AppServices>,
    repo: String,
) -> Result<Vec<changes::FileStatus>, String> {
    let ctx = services.repo(repo);
    blocking(move || changes::status(&ctx)).await
}

/// The diff of one changed file in the working tree or the index, as hunks with line ids.
#[tauri::command]
pub async fn file_diff(
    services: State<'_, AppServices>,
    repo: String,
    path: String,
    untracked: bool,
) -> Result<changes::FileDiff, String> {
    let ctx = services.repo(repo);
    blocking(move || changes::file_diff(&ctx, &path, untracked)).await
}

/// Stage (`section == "unstaged"`) or unstage (`section == "staged"`) the selected lines.
#[tauri::command]
pub async fn apply_lines(
    services: State<'_, AppServices>,
    repo: String,
    path: String,
    untracked: bool,
    section: String,
    selections: Vec<changes::Selection>,
) -> Result<(), String> {
    let ctx = services.repo(repo);
    blocking(move || changes::apply_lines(&ctx, &path, untracked, &section, &selections)).await
}

/// Stage whole files.
#[tauri::command]
pub async fn stage_files(
    services: State<'_, AppServices>,
    repo: String,
    paths: Vec<String>,
) -> Result<(), String> {
    let ctx = services.repo(repo);
    blocking(move || changes::stage_files(&ctx, &paths)).await
}

/// Unstage whole files.
#[tauri::command]
pub async fn unstage_files(
    services: State<'_, AppServices>,
    repo: String,
    paths: Vec<String>,
) -> Result<(), String> {
    let ctx = services.repo(repo);
    blocking(move || changes::unstage_files(&ctx, &paths)).await
}

/// Commit the index with `message`; returns the new commit's hash.
#[tauri::command]
pub async fn commit(
    services: State<'_, AppServices>,
    repo: String,
    message: String,
) -> Result<String, String> {
    let ctx = services.repo(repo);
    blocking(move || changes::commit(&ctx, &message)).await
}

/// A commit message suggested for what is staged.
#[tauri::command]
pub async fn suggest_message(
    services: State<'_, AppServices>,
    repo: String,
) -> Result<suggest::Suggestion, String> {
    let ctx = services.repo(repo);
    blocking(move || suggest::suggest_staged(&ctx)).await
}

/// What clicking Commit would do with the changes: commits, branches and messages.
#[tauri::command]
pub async fn commit_plan(
    services: State<'_, AppServices>,
    repo: String,
    options: commit_plan::Options,
) -> Result<commit_plan::Plan, String> {
    let ctx = services.repo(repo);
    blocking(move || commit_plan::propose(&ctx, &options)).await
}

/// Stage the first suggested commit from every change; returns its message.
#[tauri::command]
pub async fn commit_plan_stage(
    services: State<'_, AppServices>,
    repo: String,
) -> Result<suggest::Suggestion, String> {
    let ctx = services.repo(repo);
    blocking(move || commit_plan::suggest_stage(&ctx)).await
}

/// The message suggested for some blocks and lines, for a commit edited by hand.
#[tauri::command]
pub async fn commit_plan_message(
    services: State<'_, AppServices>,
    repo: String,
    units: Vec<String>,
) -> Result<suggest::Suggestion, String> {
    let ctx = services.repo(repo);
    blocking(move || commit_plan::message_for(&ctx, &units)).await
}

/// Commit the reviewed plan as one undoable step.
#[tauri::command]
pub async fn commit_plan_apply(
    services: State<'_, AppServices>,
    repo: String,
    commits: Vec<commit_plan::PlannedCommit>,
    lanes: Vec<commit_plan::LaneChoice>,
    merge_back: Option<bool>,
) -> Result<String, String> {
    let ctx = services.repo(repo);
    blocking(move || commit_plan::apply(&ctx, &commits, &lanes, merge_back.unwrap_or(false))).await
}

/// Branches for existing commits (oldest first), by evidence: for the resplit board and the
/// sidebar hint.
#[tauri::command]
pub async fn suggest_branches(
    services: State<'_, AppServices>,
    repo: String,
    commits: Vec<String>,
) -> Result<Vec<commit_plan::BranchSuggestion>, String> {
    let ctx = services.repo(repo);
    blocking(move || commit_plan::suggest_branches(&ctx, &commits)).await
}

/// Remove a lock file a git program that stopped left behind (Remove lock file on an error
/// with `git::LOCKED`).
#[tauri::command]
pub async fn remove_lock(
    services: State<'_, AppServices>,
    repo: String,
    lock: String,
) -> Result<(), String> {
    let ctx = services.repo(repo);
    blocking(move || repo_state::remove_lock(&ctx, &PathBuf::from(lock))).await
}
