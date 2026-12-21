//! Commands of the rewrite group (`src/gateway/rewrite.ts`): operations that rewrite or move commits, and the one in progress.

use tauri::State;

use crate::services::AppServices;
use crate::{blocking, commits, merge, precheck, redate, reshape, resplit};

/// The commits of the checked-out branch since `base`, for the Reshape (interactive rebase)
/// board.
#[tauri::command]
pub async fn reshape_load(
    services: State<'_, AppServices>,
    repo: String,
    base: Option<String>,
) -> Result<reshape::Plan, String> {
    let ctx = services.repo(repo);
    blocking(move || reshape::load_plan(&ctx, base.as_deref())).await
}

/// Rewrite the branch as the Reshape board says: reorder, squash, reword or drop commits.
#[tauri::command]
pub async fn reshape_apply(
    services: State<'_, AppServices>,
    repo: String,
    branch: String,
    base: String,
    steps: Vec<reshape::Step>,
    label: String,
) -> Result<reshape::OperationState, String> {
    let ctx = services.repo(repo);
    blocking(move || reshape::apply(&ctx, &branch, &base, &steps, &label)).await
}

/// Conflict check for the Reshape board: the first step that would stop on a conflict, if any.
/// Nothing is changed.
#[tauri::command]
pub async fn check_reshape(
    services: State<'_, AppServices>,
    repo: String,
    base: String,
    steps: Vec<reshape::Step>,
) -> Result<Option<precheck::StepConflict>, String> {
    let ctx = services.repo(repo);
    blocking(move || precheck::reshape(&ctx, &base, &steps)).await
}

/// The rebase, merge, cherry-pick or revert in progress, if any, for the operation bar.
#[tauri::command]
pub async fn operation_state(
    services: State<'_, AppServices>,
    repo: String,
) -> Result<reshape::OperationState, String> {
    let ctx = services.repo(repo);
    blocking(move || reshape::state(&ctx)).await
}

/// Continue the operation in progress after conflicts were resolved.
#[tauri::command]
pub async fn operation_continue(
    services: State<'_, AppServices>,
    repo: String,
) -> Result<reshape::OperationState, String> {
    let ctx = services.repo(repo);
    blocking(move || reshape::continue_op(&ctx)).await
}

/// Abort the operation in progress.
#[tauri::command]
pub async fn operation_abort(
    services: State<'_, AppServices>,
    repo: String,
) -> Result<reshape::OperationState, String> {
    let ctx = services.repo(repo);
    blocking(move || reshape::abort_op(&ctx)).await
}

/// What the commit menu needs to know about a commit: whether it is on the checked-out or the
/// default branch, and whether it is a merge or a root commit.
#[tauri::command]
pub async fn commit_context(
    services: State<'_, AppServices>,
    repo: String,
    hash: String,
) -> Result<commits::CommitContext, String> {
    let ctx = services.repo(repo);
    blocking(move || commits::commit_context(&ctx, &hash)).await
}

/// Move a commit onto `target`, dropping it from the checked-out branch, as one undoable
/// operation.
#[tauri::command]
pub async fn move_commit(
    services: State<'_, AppServices>,
    repo: String,
    hash: String,
    target: String,
) -> Result<String, String> {
    let ctx = services.repo(repo);
    blocking(move || commits::move_commit(&ctx, &hash, &target)).await
}

/// Copy a commit onto `target`; may stop for conflicts when `target` is checked out.
#[tauri::command]
pub async fn copy_commit(
    services: State<'_, AppServices>,
    repo: String,
    hash: String,
    target: String,
) -> Result<reshape::OperationState, String> {
    let ctx = services.repo(repo);
    blocking(move || commits::copy_commit(&ctx, &hash, &target)).await
}

/// Conflict check before moving or copying a commit: the files that would conflict on each of
/// `targets`, and with `moving`, a later commit of the checked-out branch that would no longer
/// apply. Nothing is changed.
#[tauri::command]
pub async fn check_commit_targets(
    services: State<'_, AppServices>,
    repo: String,
    hash: String,
    targets: Vec<String>,
    moving: bool,
) -> Result<precheck::CommitTargetCheck, String> {
    let ctx = services.repo(repo);
    blocking(move || precheck::commit_targets(&ctx, &hash, &targets, moving)).await
}

/// A new commit on the checked-out branch that undoes `hash`; conflicts go to the operation
/// bar.
#[tauri::command]
pub async fn revert_commit(
    services: State<'_, AppServices>,
    repo: String,
    hash: String,
) -> Result<reshape::OperationState, String> {
    let ctx = services.repo(repo);
    blocking(move || commits::revert_commit(&ctx, &hash)).await
}

/// Conflict check before reverting a commit on the checked-out branch: the files that would
/// conflict. Nothing is changed.
#[tauri::command]
pub async fn check_revert(
    services: State<'_, AppServices>,
    repo: String,
    hash: String,
) -> Result<Vec<String>, String> {
    let ctx = services.repo(repo);
    blocking(move || precheck::revert(&ctx, &hash)).await
}

/// Reset the checked-out branch to one of its commits; `mode` is `soft`, `mixed` (the
/// default) or `hard`.
#[tauri::command]
pub async fn reset_to(
    services: State<'_, AppServices>,
    repo: String,
    hash: String,
    mode: Option<String>,
) -> Result<String, String> {
    let mode = mode.unwrap_or_else(|| "mixed".into());
    let ctx = services.repo(repo);
    blocking(move || commits::reset_to(&ctx, &hash, &mode)).await
}

/// Check out a commit with a detached HEAD.
#[tauri::command]
pub async fn checkout_commit(
    services: State<'_, AppServices>,
    repo: String,
    hash: String,
) -> Result<String, String> {
    let ctx = services.repo(repo);
    blocking(move || commits::checkout_commit(&ctx, &hash)).await
}

/// The commits of `branch` with their dates, for the Redate dialog.
#[tauri::command]
pub async fn redate_load(
    services: State<'_, AppServices>,
    repo: String,
    branch: String,
) -> Result<redate::RedateSource, String> {
    let ctx = services.repo(repo);
    blocking(move || redate::load(&ctx, &branch)).await
}

/// Rewrite the commits from `dates[0].hash` to the branch tip with the new dates.
#[tauri::command]
pub async fn redate_apply(
    services: State<'_, AppServices>,
    repo: String,
    branch: String,
    dates: Vec<redate::NewDate>,
) -> Result<String, String> {
    let ctx = services.repo(repo);
    blocking(move || redate::apply(&ctx, &branch, &dates)).await
}

/// A branch's commits since its base, for the Resplit board.
#[tauri::command]
pub async fn resplit_load(
    services: State<'_, AppServices>,
    repo: String,
    branch: String,
    base: Option<String>,
) -> Result<resplit::Source, String> {
    let ctx = services.repo(repo);
    blocking(move || resplit::load(&ctx, &branch, base.as_deref())).await
}

/// Check every proposed branch of a resplit: name problems and the first commit that does
/// not apply. Writes commit objects but no refs.
#[tauri::command]
pub async fn resplit_preview(
    services: State<'_, AppServices>,
    repo: String,
    branch: String,
    base_ref: String,
    groups: Vec<resplit::Group>,
) -> Result<Vec<resplit::GroupPreview>, String> {
    let ctx = services.repo(repo);
    blocking(move || resplit::preview(&ctx, &branch, &base_ref, &groups)).await
}

/// Create the branches of a resplit, then delete, merge or move the source branch as
/// asked.
#[tauri::command]
#[allow(clippy::too_many_arguments)]
pub async fn resplit_create(
    services: State<'_, AppServices>,
    repo: String,
    branch: String,
    base_ref: String,
    base: String,
    groups: Vec<resplit::Group>,
    delete_source: bool,
    merge_into: Option<String>,
    move_off: Option<bool>,
    into_children: Option<bool>,
) -> Result<String, String> {
    let ctx = services.repo(repo);
    blocking(move || {
        resplit::create(
            &ctx,
            &branch,
            &base_ref,
            &base,
            &groups,
            &resplit::Finish {
                delete_source,
                merge_into: merge_into.as_deref(),
                move_off: move_off.unwrap_or(false),
                into_children: into_children.unwrap_or(false),
            },
        )
    })
    .await
}

/// What merging `source` into `target` would do: commits, conflicts and whether it can
/// fast-forward.
#[tauri::command]
pub async fn merge_preview(
    services: State<'_, AppServices>,
    repo: String,
    source: String,
    target: String,
) -> Result<merge::MergePreview, String> {
    let ctx = services.repo(repo);
    blocking(move || merge::preview(&ctx, &source, &target)).await
}

/// Merge `source` into `target`; conflicts go to the operation bar.
#[tauri::command]
pub async fn merge_branch(
    services: State<'_, AppServices>,
    repo: String,
    source: String,
    target: String,
    message: String,
) -> Result<reshape::OperationState, String> {
    let ctx = services.repo(repo);
    blocking(move || merge::merge(&ctx, &source, &target, &message)).await
}
