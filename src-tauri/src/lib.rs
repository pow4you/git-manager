//! Git Manager's Rust backend: the Tauri app and the commands the Vue frontend invokes.
//!
//! The frontend calls the `#[tauri::command]` functions in this file over IPC (see
//! `src/api.ts`). Each command is a thin adapter: it turns IPC arguments into paths and
//! options, runs the work in a feature module off the main thread with [`blocking`], and
//! returns a serializable result or an error string that the frontend shows in its error bar.
//!
//! Feature modules shell out to the git CLI through [`git`]; app state lives in JSON files in
//! the app config dir ([`settings`], [`repos`], [`profiles`], [`queue`]). [`logging`] writes
//! leveled, rotating log files to `<config dir>/logs` (see that module for levels and the
//! `GIT_MANAGER_LOG` override), and [`redact`] masks credentials before anything is logged.
//!
//! Started with `--run-queue` (by Windows Task Scheduler), the binary runs due queue items
//! headless and exits without opening a window; see [`queue::headless`].

mod authors;
mod branches;
mod branching;
mod changes;
mod cleanup;
mod commit_plan;
mod commits;
mod find;
mod git;
mod github;
mod graph;
mod hub;
mod ide;
mod logging;
mod merge;
mod nesting;
mod numstat;
mod profiles;
mod queue;
mod redact;
mod redate;
mod repos;
mod reshape;
mod resplit;
mod settings;
mod suggest;
mod symbols;
mod sync;
mod titlebar;
mod undo;

#[cfg(test)]
mod fixture_tests;

use std::path::PathBuf;
use std::time::{SystemTime, UNIX_EPOCH};

use tauri::{AppHandle, Emitter, Manager};

/// Run blocking git work off the main thread.
///
/// Errors are logged at `warn` with the command's source location (the caller of this
/// function), so that every failure the frontend shows also lands in the log file; a panic in
/// the work is logged by the panic hook and reaches the frontend as an error.
#[track_caller]
fn blocking<T: Send + 'static>(
    f: impl FnOnce() -> Result<T, String> + Send + 'static,
) -> impl std::future::Future<Output = Result<T, String>> {
    let caller = std::panic::Location::caller();
    async move {
        let result = tauri::async_runtime::spawn_blocking(f)
            .await
            .map_err(|e| e.to_string())
            .and_then(|r| r);
        if let Err(e) = &result {
            log::warn!(
                "command at {}:{} failed: {}",
                caller.file(),
                caller.line(),
                redact::secrets(e)
            );
        }
        result
    }
}

#[tauri::command]
fn list_repos(app: AppHandle) -> Result<Vec<repos::RepoEntry>, String> {
    repos::load(&app)
}

#[tauri::command]
async fn add_repo(app: AppHandle, path: String) -> Result<Vec<repos::RepoEntry>, String> {
    blocking(move || repos::add(&app, &path)).await
}

#[tauri::command]
fn remove_repo(app: AppHandle, path: String) -> Result<Vec<repos::RepoEntry>, String> {
    repos::remove(&app, &path)
}

#[tauri::command]
async fn list_branches(repo: String) -> Result<branches::BranchInfo, String> {
    blocking(move || branches::list(&PathBuf::from(repo))).await
}

#[tauri::command]
async fn search_commits(
    repo: String,
    query: String,
    limit: Option<usize>,
) -> Result<Vec<find::CommitHit>, String> {
    blocking(move || Ok(find::search_commits(&PathBuf::from(repo), &query, limit.unwrap_or(50)))).await
}

#[tauri::command]
async fn graph_search(
    repo: String,
    query: String,
    diffs: bool,
    limit: Option<usize>,
) -> Result<find::GraphSearch, String> {
    blocking(move || Ok(find::graph_search(&PathBuf::from(repo), &query, diffs, limit.unwrap_or(5000)))).await
}

#[tauri::command]
async fn list_files(repo: String) -> Result<Vec<String>, String> {
    blocking(move || find::list_files(&PathBuf::from(repo))).await
}

#[tauri::command]
async fn load_graph(
    repo: String,
    limit: Option<usize>,
    folded: Option<Vec<String>>,
    stashes: Option<bool>,
) -> Result<graph::Graph, String> {
    let opts = graph::Options {
        folded: folded.unwrap_or_default().into_iter().collect(),
        stashes: stashes.unwrap_or(false),
    };
    blocking(move || graph::load_with(&PathBuf::from(repo), limit.unwrap_or(5000), &opts)).await
}

#[tauri::command]
async fn commit_detail(repo: String, hash: String) -> Result<graph::CommitDetail, String> {
    blocking(move || graph::detail(&PathBuf::from(repo), &hash)).await
}

#[tauri::command]
async fn cleanup_candidates(
    repo: String,
    stale_days: Option<i64>,
) -> Result<cleanup::Candidates, String> {
    let now = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|d| d.as_secs() as i64)
        .unwrap_or(0);
    blocking(move || cleanup::candidates(&PathBuf::from(repo), stale_days.unwrap_or(90), now)).await
}

#[tauri::command]
async fn delete_branches(
    repo: String,
    targets: Vec<cleanup::Target>,
) -> Result<Vec<cleanup::Outcome>, String> {
    blocking(move || Ok(cleanup::delete(&PathBuf::from(repo), &targets))).await
}

#[tauri::command]
async fn restore_branch(repo: String, target: cleanup::Target) -> Result<String, String> {
    blocking(move || cleanup::restore(&PathBuf::from(repo), &target)).await
}

#[tauri::command]
async fn fetch_all(repo: String) -> Result<String, String> {
    blocking(move || cleanup::fetch(&PathBuf::from(repo))).await
}

#[tauri::command]
async fn branch_name_problem(repo: String, name: String, except: Option<String>) -> Option<String> {
    blocking(move || {
        Ok::<_, String>(commits::branch_name_problem(
            &PathBuf::from(repo),
            &name,
            except.as_deref(),
        ))
    })
    .await
    .unwrap_or(None)
}

#[tauri::command]
async fn create_branch(
    repo: String,
    name: String,
    start: String,
    switch: bool,
    parent: Option<String>,
) -> Result<String, String> {
    blocking(move || {
        let repo = PathBuf::from(repo);
        let msg = commits::create_branch(&repo, &name, &start, switch)?;
        match parent.filter(|p| !p.is_empty()) {
            Some(p) => nesting::set_parent(&repo, &name, Some(&p))
                .map(|_| msg.clone())
                .or_else(|e| Ok(format!("{msg} It could not be put under {p}: {e}"))),
            None => Ok(msg),
        }
    })
    .await
}

#[tauri::command]
async fn set_branch_parent(
    repo: String,
    branch: String,
    parent: Option<String>,
) -> Result<(), String> {
    blocking(move || nesting::set_parent(&PathBuf::from(repo), &branch, parent.as_deref())).await
}

#[tauri::command]
async fn set_branch_off(repo: String, branch: String, on: Option<bool>) -> Result<(), String> {
    blocking(move || nesting::set_branch_off(&PathBuf::from(repo), &branch, on)).await
}

#[tauri::command]
async fn rename_branch(repo: String, old: String, new: String) -> Result<String, String> {
    blocking(move || commits::rename_branch(&PathBuf::from(repo), &old, &new)).await
}

#[tauri::command]
async fn delete_branch(repo: String, name: String) -> Result<String, String> {
    blocking(move || commits::delete_branch(&PathBuf::from(repo), &name)).await
}

#[tauri::command]
async fn commit_context(repo: String, hash: String) -> Result<commits::CommitContext, String> {
    blocking(move || commits::commit_context(&PathBuf::from(repo), &hash)).await
}

#[tauri::command]
async fn move_commit(repo: String, hash: String, target: String) -> Result<String, String> {
    blocking(move || commits::move_commit(&PathBuf::from(repo), &hash, &target)).await
}

#[tauri::command]
async fn copy_commit(
    repo: String,
    hash: String,
    target: String,
) -> Result<reshape::OperationState, String> {
    blocking(move || commits::copy_commit(&PathBuf::from(repo), &hash, &target)).await
}

#[tauri::command]
async fn revert_commit(repo: String, hash: String) -> Result<reshape::OperationState, String> {
    blocking(move || commits::revert_commit(&PathBuf::from(repo), &hash)).await
}

#[tauri::command]
async fn reset_to(repo: String, hash: String, mode: Option<String>) -> Result<String, String> {
    let mode = mode.unwrap_or_else(|| "mixed".into());
    blocking(move || commits::reset_to(&PathBuf::from(repo), &hash, &mode)).await
}

#[tauri::command]
async fn checkout_commit(repo: String, hash: String) -> Result<String, String> {
    blocking(move || commits::checkout_commit(&PathBuf::from(repo), &hash)).await
}

/// A repository that was just created or cloned, and the repo list with it.
#[derive(serde::Serialize)]
struct AddedRepo {
    repos: Vec<repos::RepoEntry>,
    entry: repos::RepoEntry,
}

#[tauri::command]
async fn add_github_account(login: String) -> Result<hub::NewAccount, String> {
    blocking(move || hub::add_account(&login)).await
}

#[tauri::command]
async fn author_logins(
    app: AppHandle,
    repo: String,
    rows: Vec<[String; 2]>,
) -> Result<std::collections::BTreeMap<String, String>, String> {
    let dir = app.path().app_cache_dir().map_err(|e| e.to_string())?;
    blocking(move || Ok(authors::logins(&dir, &PathBuf::from(repo), &rows))).await
}

#[tauri::command]
async fn github_avatar(app: AppHandle, login: String) -> Option<String> {
    let dir = app.path().app_cache_dir().ok()?;
    blocking(move || Ok::<_, String>(hub::avatar(&dir, &login)))
        .await
        .ok()
        .flatten()
}

#[tauri::command]
async fn gitignore_templates() -> Result<Vec<String>, String> {
    blocking(hub::gitignore_templates).await
}

#[tauri::command]
async fn create_repo(
    app: AppHandle,
    parent: String,
    name: String,
    gitignore: Option<String>,
    readme: bool,
    profile: Option<String>,
) -> Result<AddedRepo, String> {
    let list = profiles::load(&config_dir(&app)?)?;
    let p = match profile {
        Some(id) => Some(
            list.into_iter()
                .find(|p| p.id == id)
                .ok_or("That profile no longer exists.")?,
        ),
        None => None,
    };
    blocking(move || {
        let text = match gitignore.as_deref().filter(|t| !t.is_empty()) {
            Some(t) => Some(hub::gitignore_template(t)?),
            None => None,
        };
        let path = hub::create_repo(&hub::NewRepo {
            parent: &PathBuf::from(parent),
            name: &name,
            gitignore: text.as_deref(),
            readme,
            identity: p
                .as_ref()
                .map(|p| (p.name.as_str(), p.email.as_str(), p.login.as_str())),
        })?;
        let (repos, entry) = repos::add_entry(&app, &path.to_string_lossy())?;
        Ok(AddedRepo { repos, entry })
    })
    .await
}

#[tauri::command]
async fn remote_repos(app: AppHandle) -> Result<hub::RemoteRepoList, String> {
    let mut logins: Vec<String> = profiles::load(&config_dir(&app)?)?
        .into_iter()
        .map(|p| p.login)
        .filter(|l| !l.is_empty())
        .collect();
    logins.sort_by_key(|l| l.to_lowercase());
    logins.dedup_by_key(|l| l.to_lowercase());
    blocking(move || Ok(hub::remote_repos(&logins))).await
}

#[tauri::command]
async fn clone_repo(
    app: AppHandle,
    url: String,
    parent: String,
    folder: String,
    login: Option<String>,
) -> Result<AddedRepo, String> {
    let list = profiles::load(&config_dir(&app)?)?;
    blocking(move || {
        let emitter = app.clone();
        let path = hub::clone(
            &PathBuf::from(parent),
            &url,
            &folder,
            login.as_deref(),
            &mut |p| {
                let _ = emitter.emit("clone-progress", p);
            },
        )?;
        // The clone uses the profile of the account it was cloned with.
        if let Some(p) = login
            .as_deref()
            .and_then(|l| list.iter().find(|p| p.login.eq_ignore_ascii_case(l)))
        {
            profiles::apply(&path, p)?;
        }
        let (repos, entry) = repos::add_entry(&app, &path.to_string_lossy())?;
        Ok(AddedRepo { repos, entry })
    })
    .await
}

#[tauri::command]
async fn publish_info(repo: String, login: String) -> Result<hub::PublishInfo, String> {
    blocking(move || hub::publish_info(&PathBuf::from(repo), &login)).await
}

#[tauri::command]
async fn publish_repo(
    repo: String,
    login: String,
    owner: String,
    name: String,
    description: String,
    private: bool,
) -> Result<hub::Published, String> {
    blocking(move || {
        hub::publish(
            &PathBuf::from(repo),
            &login,
            &owner,
            &name,
            &description,
            private,
        )
    })
    .await
}

#[tauri::command]
async fn pull_check(repo: String) -> Result<sync::Divergence, String> {
    blocking(move || sync::pull_check(&PathBuf::from(repo))).await
}

#[tauri::command]
async fn pull(repo: String, mode: String) -> Result<String, String> {
    blocking(move || sync::pull(&PathBuf::from(repo), &mode)).await
}

#[tauri::command]
async fn update_check(repo: String, base: String) -> Result<sync::Divergence, String> {
    blocking(move || sync::update_check(&PathBuf::from(repo), &base)).await
}

#[tauri::command]
async fn update_from(repo: String, base: String, mode: String) -> Result<String, String> {
    blocking(move || sync::update_from(&PathBuf::from(repo), &base, &mode)).await
}

#[tauri::command]
async fn stash_list(repo: String) -> Result<Vec<sync::Stash>, String> {
    blocking(move || sync::stash_list(&PathBuf::from(repo))).await
}

#[tauri::command]
async fn stash_save(repo: String, message: String, untracked: bool) -> Result<sync::Stash, String> {
    blocking(move || sync::stash_save(&PathBuf::from(repo), &message, untracked)).await
}

#[tauri::command]
async fn stash_apply(repo: String, hash: String, pop: bool) -> Result<String, String> {
    blocking(move || sync::stash_apply(&PathBuf::from(repo), &hash, pop)).await
}

#[tauri::command]
async fn stash_drop(repo: String, hash: String) -> Result<sync::Stash, String> {
    blocking(move || sync::stash_drop(&PathBuf::from(repo), &hash)).await
}

#[tauri::command]
async fn stash_restore(
    repo: String,
    hash: String,
    message: String,
    branch: Option<String>,
) -> Result<String, String> {
    blocking(move || sync::stash_restore(&PathBuf::from(repo), &hash, &message, branch.as_deref()))
        .await
}

#[tauri::command]
async fn commit_file_diff(
    repo: String,
    hash: String,
    path: String,
    old_path: Option<String>,
) -> Result<changes::CommitFileDiff, String> {
    blocking(move || {
        changes::commit_file_diff(&PathBuf::from(&repo), &hash, &path, old_path.as_deref())
    })
    .await
}

#[tauri::command]
async fn working_status(repo: String) -> Result<Vec<changes::FileStatus>, String> {
    blocking(move || changes::status(&PathBuf::from(repo))).await
}

#[tauri::command]
async fn file_diff(
    repo: String,
    path: String,
    untracked: bool,
) -> Result<changes::FileDiff, String> {
    blocking(move || changes::file_diff(&PathBuf::from(repo), &path, untracked)).await
}

#[tauri::command]
async fn apply_lines(
    repo: String,
    path: String,
    untracked: bool,
    section: String,
    selections: Vec<changes::Selection>,
) -> Result<(), String> {
    blocking(move || {
        changes::apply_lines(
            &PathBuf::from(repo),
            &path,
            untracked,
            &section,
            &selections,
        )
    })
    .await
}

#[tauri::command]
async fn stage_files(repo: String, paths: Vec<String>) -> Result<(), String> {
    blocking(move || changes::stage_files(&PathBuf::from(repo), &paths)).await
}

#[tauri::command]
async fn unstage_files(repo: String, paths: Vec<String>) -> Result<(), String> {
    blocking(move || changes::unstage_files(&PathBuf::from(repo), &paths)).await
}

#[tauri::command]
async fn commit(repo: String, message: String) -> Result<String, String> {
    blocking(move || changes::commit(&PathBuf::from(repo), &message)).await
}

#[tauri::command]
async fn reshape_load(repo: String, base: Option<String>) -> Result<reshape::Plan, String> {
    blocking(move || reshape::load_plan(&PathBuf::from(repo), base.as_deref())).await
}

#[tauri::command]
async fn reshape_apply(
    repo: String,
    branch: String,
    base: String,
    steps: Vec<reshape::Step>,
    label: String,
) -> Result<reshape::OperationState, String> {
    blocking(move || reshape::apply(&PathBuf::from(repo), &branch, &base, &steps, &label)).await
}

#[tauri::command]
async fn operation_state(repo: String) -> Result<reshape::OperationState, String> {
    blocking(move || reshape::state(&PathBuf::from(repo))).await
}

#[tauri::command]
async fn operation_continue(repo: String) -> Result<reshape::OperationState, String> {
    blocking(move || reshape::continue_op(&PathBuf::from(repo))).await
}

#[tauri::command]
async fn operation_abort(repo: String) -> Result<reshape::OperationState, String> {
    blocking(move || reshape::abort_op(&PathBuf::from(repo))).await
}

#[tauri::command]
async fn undo_last(repo: String) -> Result<String, String> {
    blocking(move || undo::undo_last(&PathBuf::from(repo))).await
}

#[derive(serde::Serialize)]
#[serde(rename_all = "camelCase")]
struct QueueState {
    items: Vec<queue::Item>,
    scheduler: queue::Scheduler,
}

/// The queue and the scheduled task, kept in step after every change.
fn queue_state(dir: &std::path::Path) -> Result<QueueState, String> {
    let scheduler = queue::sync_scheduler(dir);
    Ok(QueueState {
        items: queue::list(dir)?,
        scheduler,
    })
}

#[tauri::command]
async fn queue_list(app: AppHandle) -> Result<QueueState, String> {
    let dir = config_dir(&app)?;
    blocking(move || queue_state(&dir)).await
}

#[tauri::command]
async fn queue_push(
    app: AppHandle,
    repo: String,
    branch: String,
    due: i64,
) -> Result<QueueState, String> {
    let dir = config_dir(&app)?;
    blocking(move || {
        queue::add_push(&dir, &PathBuf::from(repo), &branch, due)?;
        queue_state(&dir)
    })
    .await
}

#[tauri::command]
async fn drip_source(repo: String, branch: String) -> Result<queue::DripSource, String> {
    blocking(move || queue::drip_source(&PathBuf::from(repo), &branch)).await
}

#[tauri::command]
async fn queue_drip(
    app: AppHandle,
    repo: String,
    branch: String,
    dues: Vec<i64>,
) -> Result<QueueState, String> {
    let dir = config_dir(&app)?;
    blocking(move || {
        queue::add_drip(&dir, &PathBuf::from(repo), &branch, &dues)?;
        queue_state(&dir)
    })
    .await
}

#[tauri::command]
async fn queue_commit(
    app: AppHandle,
    repo: String,
    message: String,
    due: i64,
) -> Result<QueueState, String> {
    let dir = config_dir(&app)?;
    blocking(move || {
        queue::add_commit(&dir, &PathBuf::from(repo), &message, due)?;
        queue_state(&dir)
    })
    .await
}

#[tauri::command]
async fn queue_cancel(app: AppHandle, id: String, rest: bool) -> Result<QueueState, String> {
    let dir = config_dir(&app)?;
    blocking(move || {
        queue::cancel(&dir, &id, rest)?;
        queue_state(&dir)
    })
    .await
}

/// Make an item due now and run what is due right away.
#[tauri::command]
async fn queue_run_now(app: AppHandle, id: String) -> Result<Vec<queue::Outcome>, String> {
    let dir = config_dir(&app)?;
    let outcomes = blocking(move || {
        queue::run_now(&dir, &id)?;
        let out = queue::run_due(&dir, queue::now_secs());
        queue::sync_scheduler(&dir);
        Ok(out)
    })
    .await?;
    let _ = app.emit("queue-ran", &outcomes);
    Ok(outcomes)
}

#[tauri::command]
async fn queue_clear_finished(app: AppHandle) -> Result<QueueState, String> {
    let dir = config_dir(&app)?;
    blocking(move || {
        queue::clear_finished(&dir)?;
        queue_state(&dir)
    })
    .await
}

#[tauri::command]
async fn redate_load(repo: String, branch: String) -> Result<redate::RedateSource, String> {
    blocking(move || redate::load(&PathBuf::from(repo), &branch)).await
}

#[tauri::command]
async fn redate_apply(
    repo: String,
    branch: String,
    dates: Vec<redate::NewDate>,
) -> Result<String, String> {
    blocking(move || redate::apply(&PathBuf::from(repo), &branch, &dates)).await
}

/// Runs due queue items every 20 seconds while the app is open and tells the window.
fn start_queue_runner(app: AppHandle) {
    std::thread::spawn(move || {
        let Ok(dir) = config_dir(&app) else { return };
        queue::sync_scheduler(&dir);
        loop {
            let outcomes = queue::run_due(&dir, queue::now_secs());
            if !outcomes.is_empty() {
                queue::notify_outcomes(&outcomes, true);
                queue::sync_scheduler(&dir);
                let _ = app.emit("queue-ran", &outcomes);
            }
            std::thread::sleep(std::time::Duration::from_secs(20));
        }
    });
}

#[tauri::command]
async fn suggest_message(repo: String) -> Result<suggest::Suggestion, String> {
    blocking(move || suggest::suggest_staged(&PathBuf::from(repo))).await
}

#[tauri::command]
async fn commit_plan(
    repo: String,
    options: commit_plan::Options,
) -> Result<commit_plan::Plan, String> {
    blocking(move || commit_plan::propose(&PathBuf::from(repo), &options)).await
}

#[tauri::command]
async fn commit_plan_message(repo: String, units: Vec<String>) -> Result<suggest::Suggestion, String> {
    blocking(move || commit_plan::message_for(&PathBuf::from(repo), &units)).await
}

/// Stage the first suggested commit from every change; returns its message.
#[tauri::command]
async fn commit_plan_stage(repo: String) -> Result<suggest::Suggestion, String> {
    blocking(move || commit_plan::suggest_stage(&PathBuf::from(repo))).await
}

#[tauri::command]
async fn commit_plan_apply(
    repo: String,
    commits: Vec<commit_plan::PlannedCommit>,
    lanes: Vec<commit_plan::LaneChoice>,
    merge_back: Option<bool>,
) -> Result<String, String> {
    blocking(move || {
        commit_plan::apply(&PathBuf::from(repo), &commits, &lanes, merge_back.unwrap_or(false))
    })
    .await
}

#[tauri::command]
async fn suggest_branches(
    repo: String,
    commits: Vec<String>,
) -> Result<Vec<commit_plan::BranchSuggestion>, String> {
    blocking(move || commit_plan::suggest_branches(&PathBuf::from(repo), &commits)).await
}

#[tauri::command]
async fn resplit_load(
    repo: String,
    branch: String,
    base: Option<String>,
) -> Result<resplit::Source, String> {
    blocking(move || resplit::load(&PathBuf::from(repo), &branch, base.as_deref())).await
}

#[tauri::command]
async fn resplit_preview(
    repo: String,
    branch: String,
    base_ref: String,
    groups: Vec<resplit::Group>,
) -> Result<Vec<resplit::GroupPreview>, String> {
    blocking(move || resplit::preview(&PathBuf::from(repo), &branch, &base_ref, &groups)).await
}

#[tauri::command]
#[allow(clippy::too_many_arguments)]
async fn resplit_create(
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
    blocking(move || {
        resplit::create(
            &PathBuf::from(repo),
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

#[tauri::command]
async fn merge_preview(
    repo: String,
    source: String,
    target: String,
) -> Result<merge::MergePreview, String> {
    blocking(move || merge::preview(&PathBuf::from(repo), &source, &target)).await
}

#[tauri::command]
async fn merge_branch(
    repo: String,
    source: String,
    target: String,
    message: String,
) -> Result<reshape::OperationState, String> {
    blocking(move || merge::merge(&PathBuf::from(repo), &source, &target, &message)).await
}

#[tauri::command]
async fn switch_branch(repo: String, branch: String) -> Result<(), String> {
    blocking(move || merge::switch(&PathBuf::from(repo), &branch)).await
}

fn config_dir(app: &AppHandle) -> Result<PathBuf, String> {
    app.path().app_config_dir().map_err(|e| e.to_string())
}

#[tauri::command]
fn list_profiles(app: AppHandle) -> Result<Vec<profiles::Profile>, String> {
    profiles::load(&config_dir(&app)?)
}

#[tauri::command]
fn save_profile(
    app: AppHandle,
    profile: profiles::Profile,
) -> Result<Vec<profiles::Profile>, String> {
    profiles::upsert(&config_dir(&app)?, profile)
}

#[tauri::command]
fn delete_profile(app: AppHandle, id: String) -> Result<Vec<profiles::Profile>, String> {
    profiles::delete(&config_dir(&app)?, &id)
}

#[tauri::command]
async fn repo_identity(app: AppHandle, repo: String) -> Result<profiles::Identity, String> {
    let list = profiles::load(&config_dir(&app)?)?;
    blocking(move || Ok(profiles::identity(&PathBuf::from(repo), &list))).await
}

#[tauri::command]
async fn use_profile(
    app: AppHandle,
    repo: String,
    id: String,
) -> Result<profiles::Identity, String> {
    let list = profiles::load(&config_dir(&app)?)?;
    let profile = list
        .iter()
        .find(|p| p.id == id)
        .cloned()
        .ok_or("That profile no longer exists.")?;
    blocking(move || {
        let repo = PathBuf::from(repo);
        profiles::apply(&repo, &profile)?;
        Ok(profiles::identity(&repo, &list))
    })
    .await
}

#[tauri::command]
async fn github_status(repo: String) -> Result<github::GithubStatus, String> {
    blocking(move || Ok(github::status(&PathBuf::from(repo)))).await
}

#[tauri::command]
async fn github_sign_in(repo: String) -> Result<(), String> {
    blocking(move || github::sign_in_again(&PathBuf::from(repo))).await
}

#[tauri::command]
async fn push_branch(repo: String, branch: String) -> Result<String, String> {
    blocking(move || github::push(&PathBuf::from(repo), &branch)).await
}

#[tauri::command]
async fn pr_draft(repo: String, head: String, base: String) -> Result<github::PrDraft, String> {
    blocking(move || github::pr_draft(&PathBuf::from(repo), &head, &base)).await
}

#[tauri::command]
async fn create_pr(
    repo: String,
    head: String,
    base: String,
    title: String,
    body: String,
    draft: bool,
) -> Result<github::PullRequest, String> {
    blocking(move || github::create_pr(&PathBuf::from(repo), &head, &base, &title, &body, draft))
        .await
}

/// Colors the native title bar like the toolbar (Windows 11).
#[tauri::command]
fn set_title_bar_color(
    window: tauri::WebviewWindow,
    background: String,
    text: String,
) -> Result<(), String> {
    titlebar::apply(&window, &background, &text)
}

#[tauri::command]
fn get_settings(app: AppHandle) -> Result<settings::Settings, String> {
    let s = settings::load(&config_dir(&app)?);
    branching::install(&s.repo_branching);
    Ok(s)
}

#[tauri::command]
fn save_settings(
    app: AppHandle,
    settings: settings::Settings,
) -> Result<settings::Settings, String> {
    let saved = settings::save(&config_dir(&app)?, &settings)?;
    branching::install(&saved.repo_branching);
    logging::set_level(Some(&saved.log_level));
    log::info!("settings saved");
    Ok(saved)
}

/// The name a new branch for this commit subject gets, made unique among the local branches.
#[tauri::command]
async fn branch_name_for(repo: String, subject: String) -> Result<String, String> {
    blocking(move || {
        let repo = PathBuf::from(repo);
        Ok(branching::unique(
            &repo,
            &branching::name_for(&repo, &subject),
        ))
    })
    .await
}

/// Names for example subjects by a pattern being edited in Settings.
#[tauri::command]
fn branch_name_preview(pattern: String, words: u32, subjects: Vec<String>) -> Vec<String> {
    subjects
        .iter()
        .map(|s| branching::apply(&pattern, words, s))
        .collect()
}

/// Branches whose commits since the default branch fall into several independent groups, with
/// the number of groups. Branches with errors or a single group are left out.
#[tauri::command]
async fn branch_groups(
    repo: String,
    branches: Vec<String>,
) -> Result<Vec<(String, usize)>, String> {
    blocking(move || {
        let repo = PathBuf::from(repo);
        let mut out = Vec::new();
        for b in branches.iter().take(12) {
            let Ok(source) = resplit::load(&repo, b, None) else {
                continue;
            };
            if source.commits.len() < 2 || source.commits.len() > 40 {
                continue;
            }
            let hashes: Vec<String> = source.commits.iter().map(|c| c.hash.clone()).collect();
            if let Ok(groups) = commit_plan::suggest_branches(&repo, &hashes)
                && groups.len() > 1
            {
                out.push((b.clone(), groups.len()));
            }
        }
        Ok(out)
    })
    .await
}

#[tauri::command]
async fn detect_ides(rescan: bool) -> Result<Vec<ide::Ide>, String> {
    blocking(move || Ok(ide::detect(rescan))).await
}

#[tauri::command]
async fn resolve_ide(app: AppHandle, repo: String) -> Result<settings::ResolvedIde, String> {
    let s = settings::load(&config_dir(&app)?);
    blocking(move || Ok(settings::resolve(&s, &repo, &ide::detect(false)))).await
}

#[tauri::command]
async fn open_in_ide(
    app: AppHandle,
    repo: String,
    file: Option<String>,
    line: Option<u32>,
) -> Result<(), String> {
    let s = settings::load(&config_dir(&app)?);
    blocking(move || {
        let resolved = settings::resolve(&s, &repo, &ide::detect(false));
        let choice = resolved
            .choice
            .ok_or("No IDE found. Choose one in Settings, or set a custom command.")?;
        ide::open(&choice, &repo, file.as_deref(), line)
    })
    .await
}

/// Open the repo with a choice that is not saved yet (the Test button in Settings).
#[tauri::command]
async fn test_ide(repo: String, choice: ide::IdeChoice) -> Result<(), String> {
    blocking(move || ide::open(&choice, &repo, None, None)).await
}

#[derive(serde::Serialize)]
#[serde(rename_all = "camelCase")]
struct AboutInfo {
    version: String,
    git_version: String,
    config_dir: String,
    /// Where the log files are (`<config dir>/logs`).
    log_dir: String,
}

#[tauri::command]
async fn about_info(app: AppHandle) -> Result<AboutInfo, String> {
    let version = app.package_info().version.to_string();
    let dir = config_dir(&app)?;
    let log_dir = logging::log_dir(&dir).to_string_lossy().into_owned();
    let config_dir = dir.to_string_lossy().into_owned();
    blocking(move || {
        let git_version = git::run(&std::env::temp_dir(), &["--version"])
            .map(|v| v.trim().trim_start_matches("git version ").to_string())
            .unwrap_or_else(|e| e);
        Ok(AboutInfo {
            version,
            git_version,
            config_dir,
            log_dir,
        })
    })
    .await
}

/// The last git invocations of this session (newest last), with masked arguments and output.
/// For the planned "Git log" panel (PLAN.md M23).
#[tauri::command]
fn git_call_history() -> Vec<git::GitCall> {
    git::history()
}

/// Write a record from the frontend to the log: errors shown in the error bar and uncaught
/// exceptions. `level` is a log level name; unknown names log at `info`.
#[tauri::command]
fn log_frontend(level: String, message: String) {
    let level = logging::parse_level(&level)
        .and_then(|l| l.to_level())
        .unwrap_or(log::Level::Info);
    log::log!(target: "git_manager_lib::frontend", level, "{}", redact::secrets(&message));
}

/// Start the app: set up logging and the panic hook, then either run the queue headless
/// (`--run-queue`) or open the window and serve the frontend's commands.
#[cfg_attr(mobile, tauri::mobile_entry_point)]
pub fn run() {
    // Started by Windows Task Scheduler while the app is closed: run the queue, no window.
    if std::env::args().any(|a| a == "--run-queue") {
        let dir = queue::config_dir_without_app();
        let level = dir.as_deref().map(|d| settings::load(d).log_level);
        logging::init(dir.as_deref(), logging::Process::Queue, level.as_deref());
        logging::install_panic_hook();
        queue::headless();
        log::info!("queue run finished");
        log::logger().flush();
        return;
    }
    let handler: Box<dyn Fn(tauri::ipc::Invoke) -> bool + Send + Sync> = Box::new(tauri::generate_handler![
            queue_list,
            queue_push,
            drip_source,
            queue_drip,
            queue_commit,
            queue_cancel,
            queue_run_now,
            queue_clear_finished,
            redate_load,
            redate_apply,
            list_repos,
            add_repo,
            remove_repo,
            list_branches,
            search_commits,
            list_files,
            graph_search,
            load_graph,
            commit_detail,
            cleanup_candidates,
            delete_branches,
            restore_branch,
            fetch_all,
            commit_file_diff,
            add_github_account,
            github_avatar,
            author_logins,
            gitignore_templates,
            create_repo,
            remote_repos,
            clone_repo,
            publish_info,
            publish_repo,
            pull_check,
            pull,
            update_check,
            update_from,
            stash_list,
            stash_save,
            stash_apply,
            stash_drop,
            stash_restore,
            branch_name_problem,
            create_branch,
            set_branch_parent,
            set_branch_off,
            rename_branch,
            delete_branch,
            commit_context,
            move_commit,
            copy_commit,
            revert_commit,
            reset_to,
            checkout_commit,
            get_settings,
            save_settings,
            set_title_bar_color,
            detect_ides,
            resolve_ide,
            open_in_ide,
            test_ide,
            about_info,
            working_status,
            file_diff,
            apply_lines,
            stage_files,
            unstage_files,
            commit,
            reshape_load,
            reshape_apply,
            operation_state,
            operation_continue,
            operation_abort,
            undo_last,
            suggest_message,
            commit_plan,
            commit_plan_message,
            commit_plan_apply,
            commit_plan_stage,
            suggest_branches,
            resplit_load,
            resplit_preview,
            resplit_create,
            merge_preview,
            merge_branch,
            branch_name_for,
            branch_name_preview,
            branch_groups,
            switch_branch,
            list_profiles,
            save_profile,
            delete_profile,
            repo_identity,
            use_profile,
            github_status,
            github_sign_in,
            push_branch,
            pr_draft,
            create_pr,
            git_call_history,
            log_frontend,
    ]);
    tauri::Builder::default()
        .plugin(tauri_plugin_dialog::init())
        .plugin(tauri_plugin_opener::init())
        .setup(|app| {
            let dir = config_dir(app.handle()).ok();
            let settings = dir.as_deref().map(settings::load);
            logging::init(
                dir.as_deref(),
                logging::Process::App,
                settings.as_ref().map(|s| s.log_level.as_str()),
            );
            logging::install_panic_hook();
            if let Some(s) = &settings {
                branching::install(&s.repo_branching);
            }
            start_queue_runner(app.handle().clone());
            Ok(())
        })
        // Log every IPC command by name before it runs (its result is logged where it fails).
        .invoke_handler(move |invoke| {
            let command = invoke.message.command();
            if command != "log_frontend" {
                log::debug!("ipc {command}");
            }
            handler(invoke)
        })
        .run(tauri::generate_context!())
        .unwrap_or_else(|e| {
            log::error!("the app stopped with an error: {e}");
            log::logger().flush();
            panic!("error while running tauri application: {e}");
        });
}
