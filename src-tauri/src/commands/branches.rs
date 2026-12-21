//! Commands of the branches group (`src/gateway/branches.ts`): the branch list, creating, renaming, deleting and nesting branches, and Clean up.

use std::time::{SystemTime, UNIX_EPOCH};

use tauri::State;

use crate::services::AppServices;
use crate::{
    blocking, branches, branching, cleanup, commit_plan, commits, merge, nesting, resplit,
};

/// Local and remote branches, the default branch and the checked-out branch, for the sidebar.
#[tauri::command]
pub async fn list_branches(
    services: State<'_, AppServices>,
    repo: String,
) -> Result<branches::BranchInfo, String> {
    let ctx = services.repo(repo);
    blocking(move || branches::list(&ctx)).await
}

/// Branches that Clean up proposes to delete: merged, gone upstream, or stale for
/// `stale_days`.
#[tauri::command]
pub async fn cleanup_candidates(
    services: State<'_, AppServices>,
    repo: String,
    stale_days: Option<i64>,
) -> Result<cleanup::Candidates, String> {
    let now = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|d| d.as_secs() as i64)
        .unwrap_or(0);
    let ctx = services.repo(repo);
    blocking(move || cleanup::candidates(&ctx, stale_days.unwrap_or(90), now)).await
}

/// Delete the chosen branches (local and remote), one outcome per branch.
#[tauri::command]
pub async fn delete_branches(
    services: State<'_, AppServices>,
    repo: String,
    targets: Vec<cleanup::Target>,
) -> Result<Vec<cleanup::Outcome>, String> {
    let ctx = services.repo(repo);
    blocking(move || Ok(cleanup::delete(&ctx, &targets))).await
}

/// Put a branch deleted in Clean up back where it was.
#[tauri::command]
pub async fn restore_branch(
    services: State<'_, AppServices>,
    repo: String,
    target: cleanup::Target,
) -> Result<String, String> {
    let ctx = services.repo(repo);
    blocking(move || cleanup::restore(&ctx, &target)).await
}

/// The name a new branch for this commit subject gets, made unique among the local branches.
#[tauri::command]
pub async fn branch_name_for(
    services: State<'_, AppServices>,
    repo: String,
    subject: String,
) -> Result<String, String> {
    let ctx = services.repo(repo);
    blocking(move || {
        Ok(branching::unique(
            &ctx,
            &branching::name_for(&ctx, &subject),
        ))
    })
    .await
}

/// Names for example subjects by a pattern being edited in Settings.
#[tauri::command]
pub fn branch_name_preview(pattern: String, words: u32, subjects: Vec<String>) -> Vec<String> {
    subjects
        .iter()
        .map(|s| branching::apply(&pattern, words, s))
        .collect()
}

/// Branches whose commits since the default branch fall into several independent groups, with
/// the number of groups. Branches with errors or a single group are left out.
#[tauri::command]
pub async fn branch_groups(
    services: State<'_, AppServices>,
    repo: String,
    branches: Vec<String>,
) -> Result<Vec<(String, usize)>, String> {
    let ctx = services.repo(repo);
    blocking(move || {
        let mut out = Vec::new();
        for b in branches.iter().take(12) {
            let Ok(source) = resplit::load(&ctx, b, None) else {
                continue;
            };
            if source.commits.len() < 2 || source.commits.len() > 40 {
                continue;
            }
            let hashes: Vec<String> = source.commits.iter().map(|c| c.hash.clone()).collect();
            if let Ok(groups) = commit_plan::suggest_branches(&ctx, &hashes)
                && groups.len() > 1
            {
                out.push((b.clone(), groups.len()));
            }
        }
        Ok(out)
    })
    .await
}

/// Why `name` cannot be used for a new branch, if it cannot; `except` is the branch being
/// renamed, which may keep its name. Never fails: a check that cannot run reports no problem.
#[tauri::command]
pub async fn branch_name_problem(
    services: State<'_, AppServices>,
    repo: String,
    name: String,
    except: Option<String>,
) -> Result<Option<String>, String> {
    let ctx = services.repo(repo);
    blocking(move || Ok(commits::branch_name_problem(&ctx, &name, except.as_deref())))
        .await
        .or(Ok(None))
}

/// Create a branch at `start`, switching to it when asked, and put it under `parent` in the
/// sidebar when given.
#[tauri::command]
pub async fn create_branch(
    services: State<'_, AppServices>,
    repo: String,
    name: String,
    start: String,
    switch: bool,
    parent: Option<String>,
) -> Result<String, String> {
    let ctx = services.repo(repo);
    blocking(move || {
        let msg = commits::create_branch(&ctx, &name, &start, switch)?;
        match parent.filter(|p| !p.is_empty()) {
            Some(p) => nesting::set_parent(&ctx, &name, Some(&p))
                .map(|_| msg.clone())
                .or_else(|e| Ok(format!("{msg} It could not be put under {p}: {e}"))),
            None => Ok(msg),
        }
    })
    .await
}

/// Put `branch` under `parent` in the sidebar, or back at the top with None.
#[tauri::command]
pub async fn set_branch_parent(
    services: State<'_, AppServices>,
    repo: String,
    branch: String,
    parent: Option<String>,
) -> Result<(), String> {
    let ctx = services.repo(repo);
    blocking(move || nesting::set_parent(&ctx, &branch, parent.as_deref())).await
}

/// Choose whether commits on `branch` start child branches; None goes back to the default.
#[tauri::command]
pub async fn set_branch_off(
    services: State<'_, AppServices>,
    repo: String,
    branch: String,
    on: Option<bool>,
) -> Result<(), String> {
    let ctx = services.repo(repo);
    blocking(move || nesting::set_branch_off(&ctx, &branch, on)).await
}

/// Rename a local branch, recorded in the undo log.
#[tauri::command]
pub async fn rename_branch(
    services: State<'_, AppServices>,
    repo: String,
    old: String,
    new: String,
) -> Result<String, String> {
    let ctx = services.repo(repo);
    blocking(move || commits::rename_branch(&ctx, &old, &new)).await
}

/// Delete a local branch, merged or not; the undo log keeps its commits reachable.
#[tauri::command]
pub async fn delete_branch(
    services: State<'_, AppServices>,
    repo: String,
    name: String,
) -> Result<String, String> {
    let ctx = services.repo(repo);
    blocking(move || commits::delete_branch(&ctx, &name)).await
}

/// Check out a local branch, or create one tracking `origin/<name>` when only the remote one
/// exists.
#[tauri::command]
pub async fn switch_branch(
    services: State<'_, AppServices>,
    repo: String,
    branch: String,
) -> Result<(), String> {
    let ctx = services.repo(repo);
    blocking(move || merge::switch(&ctx, &branch)).await
}
