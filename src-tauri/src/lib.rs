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
//! Started with `--bench <repo>...`, it times the reads it makes when a repository opens and
//! prints them (see [`bench`]).
//!
//! Started with `--run-queue` (by Windows Task Scheduler), the binary runs due queue items
//! headless and exits without opening a window; see [`queue::headless`].
//!
//! Browse these docs with `cargo doc --document-private-items --open`: every module is
//! private to the crate.

// The crate docs link to its private modules, which `--document-private-items` renders.
#![allow(rustdoc::private_intra_doc_links)]

mod archive;
mod authors;
mod autosync;
mod bench;
mod branches;
mod branching;
mod changes;
mod cleanup;
mod cloning;
mod commit_plan;
mod commits;
mod detached;
mod facts;
mod feedback;
mod find;
mod forge;
mod git;
mod graph;
mod hub;
mod ide;
mod logging;
mod merge;
mod nesting;
mod numstat;
mod precheck;
mod profiles;
mod queue;
mod redact;
mod redate;
mod repos;
mod repo_ctx;
mod repo_state;
mod reshape;
mod resplit;
mod settings;
mod suggest;
mod symbols;
mod sync;
mod tags;
mod titlebar;
mod undo;
mod updates;
mod watch;
mod worktrees;

#[cfg(test)]
mod fixture_tests;
#[cfg(test)]
mod layer_rules;
#[cfg(test)]
mod test_git;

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

/// The saved repository list for the switcher; empty when nothing was added yet.
#[tauri::command]
fn list_repos(app: AppHandle) -> Result<Vec<repos::RepoEntry>, String> {
    repos::load(&app)
}

/// Add a folder to the repository list. Any folder inside a work tree resolves to the work
/// tree's top level.
#[tauri::command]
async fn add_repo(app: AppHandle, path: String) -> Result<Vec<repos::RepoEntry>, String> {
    blocking(move || repos::add(&app, &path)).await
}

/// Drop a repository from the list; its folder is left alone.
#[tauri::command]
fn remove_repo(app: AppHandle, path: String) -> Result<Vec<repos::RepoEntry>, String> {
    repos::remove(&app, &path)
}

/// Local and remote branches, the default branch and the checked-out branch, for the sidebar.
#[tauri::command]
async fn list_branches(repo: String) -> Result<branches::BranchInfo, String> {
    blocking(move || branches::list(&PathBuf::from(repo))).await
}

/// Commits whose message or author contains `query`, newest first (the search box). See
/// [`find::search_commits`].
#[tauri::command]
async fn search_commits(
    repo: String,
    query: String,
    limit: Option<usize>,
) -> Result<Vec<find::CommitHit>, String> {
    blocking(move || Ok(find::search_commits(&PathBuf::from(repo), &query, limit.unwrap_or(50)))).await
}

/// Commits of the graph that match a search, optionally also by their diffs. See
/// [`find::graph_search`].
#[tauri::command]
async fn graph_search(
    repo: String,
    query: String,
    diffs: bool,
    limit: Option<usize>,
) -> Result<find::GraphSearch, String> {
    blocking(move || Ok(find::graph_search(&PathBuf::from(repo), &query, diffs, limit.unwrap_or(5000)))).await
}

/// Files tracked in the index, as repository-relative paths with forward slashes.
#[tauri::command]
async fn list_files(repo: String) -> Result<Vec<String>, String> {
    blocking(move || find::list_files(&PathBuf::from(repo))).await
}

/// A page of the history graph: rows laid out in lanes, with `folded` merges collapsed and
/// stashes as rows when asked. `have_key` and `have_rows` name the rows the frontend holds, so
/// only rows after them are sent while they still hold; `want` is the row count wanted in all,
/// and `until` loads on until one of those commits is a row. See [`graph::page`].
#[tauri::command]
#[allow(clippy::too_many_arguments)]
async fn load_graph(
    repo: String,
    want: Option<usize>,
    have_key: Option<String>,
    have_rows: Option<usize>,
    until: Option<Vec<String>>,
    folded: Option<Vec<String>>,
    stashes: Option<bool>,
) -> Result<graph::Page, String> {
    let opts = graph::Options {
        folded: folded.unwrap_or_default().into_iter().collect(),
        stashes: stashes.unwrap_or(false),
    };
    let req = graph::Request {
        have: have_key.zip(have_rows),
        want: want.unwrap_or(graph::PAGE),
        until: until.unwrap_or_default(),
    };
    blocking(move || graph::page(&PathBuf::from(repo), &req, &opts)).await
}

/// Everything the commit panel shows for one commit: message, author, parents and changed
/// files.
#[tauri::command]
async fn commit_detail(repo: String, hash: String) -> Result<graph::CommitDetail, String> {
    blocking(move || graph::detail(&PathBuf::from(repo), &hash)).await
}

/// Branches that Clean up proposes to delete: merged, gone upstream, or stale for
/// `stale_days`.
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

/// Delete the chosen branches (local and remote), one outcome per branch.
#[tauri::command]
async fn delete_branches(
    repo: String,
    targets: Vec<cleanup::Target>,
) -> Result<Vec<cleanup::Outcome>, String> {
    blocking(move || Ok(cleanup::delete(&PathBuf::from(repo), &targets))).await
}

/// Put a branch deleted in Clean up back where it was.
#[tauri::command]
async fn restore_branch(repo: String, target: cleanup::Target) -> Result<String, String> {
    blocking(move || cleanup::restore(&PathBuf::from(repo), &target)).await
}

/// `git fetch --all --prune` for the repository.
#[tauri::command]
async fn fetch_all(repo: String) -> Result<String, String> {
    blocking(move || {
        let path = PathBuf::from(repo);
        let out = autosync::exclusive(|| cleanup::fetch(&path))?;
        tags::refresh(&path);
        Ok(out)
    })
    .await
}

/// Fetches without being asked (focus, timer); true when a remote-tracking branch moved.
#[tauri::command]
async fn background_fetch(repo: String, full: bool) -> Result<bool, String> {
    blocking(move || {
        let path = PathBuf::from(repo);
        let changed = autosync::background_fetch(&path, full)?;
        if full {
            tags::refresh(&path);
        }
        Ok(changed)
    })
    .await
}

/// Watches the open repository and sends `repo-changed` events; replaces the previous watcher.
#[tauri::command]
async fn watch_repo(app: AppHandle, repo: String) -> Result<(), String> {
    blocking(move || {
        watch::start(&repo, move |change| {
            let _ = app.emit("repo-changed", change);
        })
    })
    .await
}

#[tauri::command]
fn unwatch_repo() {
    watch::stop();
}

/// Why `name` cannot be used for a new branch, if it cannot; `except` is the branch being
/// renamed, which may keep its name. Never fails: a check that cannot run reports no problem.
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

/// Create a branch at `start`, switching to it when asked, and put it under `parent` in the
/// sidebar when given.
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

/// Put `branch` under `parent` in the sidebar, or back at the top with None.
#[tauri::command]
async fn set_branch_parent(
    repo: String,
    branch: String,
    parent: Option<String>,
) -> Result<(), String> {
    blocking(move || nesting::set_parent(&PathBuf::from(repo), &branch, parent.as_deref())).await
}

/// Choose whether commits on `branch` start child branches; None goes back to the default.
#[tauri::command]
async fn set_branch_off(repo: String, branch: String, on: Option<bool>) -> Result<(), String> {
    blocking(move || nesting::set_branch_off(&PathBuf::from(repo), &branch, on)).await
}

/// Rename a local branch, recorded in the undo log.
#[tauri::command]
async fn rename_branch(repo: String, old: String, new: String) -> Result<String, String> {
    blocking(move || commits::rename_branch(&PathBuf::from(repo), &old, &new)).await
}

/// Delete a local branch, merged or not; the undo log keeps its commits reachable.
#[tauri::command]
async fn delete_branch(repo: String, name: String) -> Result<String, String> {
    blocking(move || commits::delete_branch(&PathBuf::from(repo), &name)).await
}

/// What the commit menu needs to know about a commit: whether it is on the checked-out or the
/// default branch, and whether it is a merge or a root commit.
#[tauri::command]
async fn commit_context(repo: String, hash: String) -> Result<commits::CommitContext, String> {
    blocking(move || commits::commit_context(&PathBuf::from(repo), &hash)).await
}

/// Move a commit onto `target`, dropping it from the checked-out branch, as one undoable
/// operation.
#[tauri::command]
async fn move_commit(repo: String, hash: String, target: String) -> Result<String, String> {
    blocking(move || commits::move_commit(&PathBuf::from(repo), &hash, &target)).await
}

/// Copy a commit onto `target`; may stop for conflicts when `target` is checked out.
#[tauri::command]
async fn copy_commit(
    repo: String,
    hash: String,
    target: String,
) -> Result<reshape::OperationState, String> {
    blocking(move || commits::copy_commit(&PathBuf::from(repo), &hash, &target)).await
}

/// A new commit on the checked-out branch that undoes `hash`; conflicts go to the operation
/// bar.
#[tauri::command]
async fn revert_commit(repo: String, hash: String) -> Result<reshape::OperationState, String> {
    blocking(move || commits::revert_commit(&PathBuf::from(repo), &hash)).await
}

/// Conflict check before moving or copying a commit: the files that would conflict on each of
/// `targets`, and with `moving`, a later commit of the checked-out branch that would no longer
/// apply. Nothing is changed.
#[tauri::command]
async fn check_commit_targets(
    repo: String,
    hash: String,
    targets: Vec<String>,
    moving: bool,
) -> Result<precheck::CommitTargetCheck, String> {
    blocking(move || precheck::commit_targets(&PathBuf::from(repo), &hash, &targets, moving)).await
}

/// Conflict check before reverting a commit on the checked-out branch: the files that would
/// conflict. Nothing is changed.
#[tauri::command]
async fn check_revert(repo: String, hash: String) -> Result<Vec<String>, String> {
    blocking(move || precheck::revert(&PathBuf::from(repo), &hash)).await
}

/// Reset the checked-out branch to one of its commits; `mode` is `soft`, `mixed` (the
/// default) or `hard`.
#[tauri::command]
async fn reset_to(repo: String, hash: String, mode: Option<String>) -> Result<String, String> {
    let mode = mode.unwrap_or_else(|| "mixed".into());
    blocking(move || commits::reset_to(&PathBuf::from(repo), &hash, &mode)).await
}

/// Check out a commit with a detached HEAD.
#[tauri::command]
async fn checkout_commit(repo: String, hash: String) -> Result<String, String> {
    blocking(move || commits::checkout_commit(&PathBuf::from(repo), &hash)).await
}

/// A repository that was just created or cloned, and the repo list with it.
#[derive(serde::Serialize)]
struct AddedRepo {
    /// The repository list after the change.
    repos: Vec<repos::RepoEntry>,
    /// The repository that was added.
    entry: repos::RepoEntry,
}

/// Sign in to an account on `host` (empty: github.com) through Git Credential Manager and
/// return the account.
#[tauri::command]
async fn add_forge_account(host: Option<String>, login: String) -> Result<forge::NewAccount, String> {
    blocking(move || hub::add_account(host.as_deref().unwrap_or(""), &login)).await
}

/// GitHub logins for the authors of the rows in view (`[hash, email]`), keyed by lower-case
/// email. Cached on disk.
#[tauri::command]
async fn author_logins(
    app: AppHandle,
    repo: String,
    rows: Vec<[String; 2]>,
) -> Result<std::collections::BTreeMap<String, String>, String> {
    let dir = app.path().app_cache_dir().map_err(|e| e.to_string())?;
    blocking(move || Ok(authors::logins(&dir, &PathBuf::from(repo), &rows))).await
}

/// An account's profile picture on `host` (empty: github.com) as a data URL, cached for a
/// week; None when there is no copy and the forge cannot be reached.
#[tauri::command]
async fn forge_avatar(app: AppHandle, host: Option<String>, login: String) -> Option<String> {
    let dir = app.path().app_cache_dir().ok()?;
    blocking(move || Ok::<_, String>(hub::avatar(&dir, host.as_deref().unwrap_or(""), &login)))
        .await
        .ok()
        .flatten()
}

/// The names of GitHub's .gitignore templates, for the New repository dialog.
#[tauri::command]
async fn gitignore_templates() -> Result<Vec<String>, String> {
    blocking(hub::gitignore_templates).await
}

/// Create a new repository in `parent/name` with an optional .gitignore and README and a
/// first commit, using a profile's identity when given, and add it to the list.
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
                .map(|p| (p.name.as_str(), p.email.as_str(), p.login.as_str(), p.host.as_str())),
        })?;
        let (repos, entry) = repos::add_entry(&app, &path.to_string_lossy())?;
        Ok(AddedRepo { repos, entry })
    })
    .await
}

/// Repositories of every profile's GitHub or GitLab account (and GitHub organizations), for
/// the Clone dialog.
#[tauri::command]
async fn remote_repos(app: AppHandle) -> Result<hub::RemoteRepoList, String> {
    let mut accounts: Vec<(String, String)> = profiles::load(&config_dir(&app)?)?
        .into_iter()
        .filter(|p| !p.login.is_empty())
        .map(|p| (p.host.to_lowercase(), p.login))
        .collect();
    accounts.sort_by_key(|(h, l)| (h.clone(), l.to_lowercase()));
    accounts.dedup_by_key(|(h, l)| (h.clone(), l.to_lowercase()));
    blocking(move || Ok(hub::remote_repos(&accounts))).await
}

/// Clone `url` into `parent/folder` with the dialog's `options`, reporting progress as
/// `clone-progress` events, apply the profile of `login` when one matches, and add the clone
/// to the list. [`cancel_clone`] stops it and removes the half-made folder.
#[tauri::command]
async fn clone_repo(
    app: AppHandle,
    url: String,
    parent: String,
    folder: String,
    login: Option<String>,
    options: Option<cloning::Options>,
) -> Result<AddedRepo, String> {
    let list = profiles::load(&config_dir(&app)?)?;
    blocking(move || {
        let emitter = app.clone();
        let path = hub::clone(
            &PathBuf::from(parent),
            &url,
            &folder,
            login.as_deref(),
            &options.unwrap_or_default(),
            &mut |p| {
                let _ = emitter.emit("clone-progress", p);
            },
        )?;
        // The clone uses the profile of the account it was cloned with, on the URL's host.
        let host = forge::parse_url(&url).map_or_else(|| "github.com".to_string(), |(h, _)| h);
        if let Some(p) = login.as_deref().and_then(|l| {
            list.iter()
                .find(|p| p.login.eq_ignore_ascii_case(l) && p.host.eq_ignore_ascii_case(&host))
        })
        {
            profiles::apply(&path, p)?;
        }
        let (repos, entry) = repos::add_entry(&app, &path.to_string_lossy())?;
        Ok(AddedRepo { repos, entry })
    })
    .await
}

/// Stop the clone, or the fetch of the This clone part, that runs now.
#[tauri::command]
fn cancel_clone() {
    cloning::cancel();
}

/// The branches of a repository before cloning it (`git ls-remote`), signing in as `login`.
#[tauri::command]
async fn remote_heads(url: String, login: Option<String>) -> Result<cloning::RemoteHeads, String> {
    blocking(move || {
        let pin = login.as_deref().map(|l| hub::credential_pin(&url, l));
        cloning::remote_heads(&url, pin.as_deref())
    })
    .await
}

/// Top-level folders of HEAD with file counts, and those a sparse checkout holds now.
#[tauri::command]
async fn clone_folders(repo: String) -> Result<cloning::Folders, String> {
    blocking(move || cloning::folders(&PathBuf::from(repo))).await
}

/// Check out these top-level folders only, or every folder when None, reporting progress as
/// `clone-progress` events.
#[tauri::command]
async fn set_clone_folders(
    app: AppHandle,
    repo: String,
    folders: Option<Vec<String>>,
) -> Result<(), String> {
    blocking(move || {
        cloning::set_folders(&PathBuf::from(repo), folders.as_deref(), &mut |p| {
            let _ = app.emit("clone-progress", p);
        })
    })
    .await
}

/// What the open repository holds less of than the whole repository (the This clone part).
#[tauri::command]
async fn clone_state(repo: String) -> Result<cloning::CloneState, String> {
    blocking(move || Ok(cloning::state(&PathBuf::from(repo)))).await
}

/// About how much Download all files fetches: the forge's size and what the clone holds.
#[tauri::command]
async fn clone_size(repo: String) -> Result<cloning::SizeEstimate, String> {
    blocking(move || Ok(cloning::estimate(&PathBuf::from(repo)))).await
}

/// Complete a partial clone: more history, every file's contents, or every branch, reporting
/// progress as `clone-progress` events.
#[tauri::command]
async fn complete_clone(
    app: AppHandle,
    repo: String,
    action: String,
    more: Option<cloning::More>,
) -> Result<(), String> {
    blocking(move || {
        let repo = PathBuf::from(repo);
        let mut progress = |p| {
            let _ = app.emit("clone-progress", p);
        };
        match action.as_str() {
            "history" => cloning::fetch_more(&repo, more.unwrap_or(cloning::More::All), &mut progress),
            "files" => cloning::download_all(&repo, &mut progress),
            "branches" => cloning::fetch_every_branch(&repo, &mut progress),
            other => Err(format!("Unknown action {other}.")),
        }
    })
    .await
}

/// What the Publish dialog needs: where the repository can be created (the account, then its
/// organizations), the suggested name, and the branch and remote it will use.
#[tauri::command]
async fn publish_info(repo: String, login: String) -> Result<hub::PublishInfo, String> {
    blocking(move || forge::interactive(|| hub::publish_info(&PathBuf::from(repo), &login))).await
}

/// Create the repository on GitHub, add it as a remote and push the current branch.
#[tauri::command]
async fn publish_repo(
    repo: String,
    login: String,
    owner: String,
    name: String,
    description: String,
    private: bool,
) -> Result<hub::Published, String> {
    blocking(move || forge::interactive(|| {
        hub::publish(
            &PathBuf::from(repo),
            &login,
            &owner,
            &name,
            &description,
            private,
        )
    }))
    .await
}

/// Fetch the branch's remote and compare the branch with its upstream.
#[tauri::command]
async fn pull_check(repo: String) -> Result<sync::Divergence, String> {
    blocking(move || autosync::exclusive(|| sync::pull_check(&PathBuf::from(repo)))).await
}

/// Pull the checked-out branch; `mode` is `ff` (only fast-forward), `merge` or `rebase`.
#[tauri::command]
async fn pull(repo: String, mode: String) -> Result<String, String> {
    blocking(move || sync::pull(&PathBuf::from(repo), &mode)).await
}

/// Fast-forward a branch that is not checked out to its upstream, without switching to it.
#[tauri::command]
async fn pull_branch(repo: String, branch: String) -> Result<String, String> {
    blocking(move || autosync::exclusive(|| sync::pull_branch(&PathBuf::from(repo), &branch))).await
}

/// Compare the checked-out branch with `base` (Update from), after fetching it.
#[tauri::command]
async fn update_check(repo: String, base: String) -> Result<sync::Divergence, String> {
    blocking(move || sync::update_check(&PathBuf::from(repo), &base)).await
}

/// Bring `base` into the checked-out branch: a merge commit, or a rebase onto it (`mode`).
#[tauri::command]
async fn update_from(repo: String, base: String, mode: String) -> Result<String, String> {
    blocking(move || sync::update_from(&PathBuf::from(repo), &base, &mode)).await
}

/// The stash list, newest first.
#[tauri::command]
async fn stash_list(repo: String) -> Result<Vec<sync::Stash>, String> {
    blocking(move || sync::stash_list(&PathBuf::from(repo))).await
}

/// Stash the uncommitted changes (and untracked files if asked); returns the new stash.
#[tauri::command]
async fn stash_save(repo: String, message: String, untracked: bool) -> Result<sync::Stash, String> {
    blocking(move || sync::stash_save(&PathBuf::from(repo), &message, untracked)).await
}

/// Apply a stash; `pop` also drops it when it applied cleanly.
#[tauri::command]
async fn stash_apply(repo: String, hash: String, pop: bool) -> Result<String, String> {
    blocking(move || sync::stash_apply(&PathBuf::from(repo), &hash, pop)).await
}

/// Drop a stash; returns it so that it can be restored.
#[tauri::command]
async fn stash_drop(repo: String, hash: String) -> Result<sync::Stash, String> {
    blocking(move || sync::stash_drop(&PathBuf::from(repo), &hash)).await
}

/// Put a dropped stash back on the list (its commit is still in the object store).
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

/// The diff of one file in a commit, against its parent (the first parent for merges). In a
/// partial clone it fails with [`git::NOT_DOWNLOADED`] when the contents are missing, unless
/// `download` lets git fetch them.
#[tauri::command]
async fn commit_file_diff(
    repo: String,
    hash: String,
    path: String,
    old_path: Option<String>,
    download: Option<bool>,
) -> Result<changes::CommitFileDiff, String> {
    blocking(move || {
        let read = || {
            changes::commit_file_diff(&PathBuf::from(&repo), &hash, &path, old_path.as_deref())
        };
        if download.unwrap_or(false) {
            git::with_downloads(read)
        } else {
            read()
        }
    })
    .await
}

/// The working tree's changed files, staged and unstaged.
#[tauri::command]
async fn working_status(repo: String) -> Result<Vec<changes::FileStatus>, String> {
    blocking(move || changes::status(&PathBuf::from(repo))).await
}

/// The diff of one changed file in the working tree or the index, as hunks with line ids.
#[tauri::command]
async fn file_diff(
    repo: String,
    path: String,
    untracked: bool,
) -> Result<changes::FileDiff, String> {
    blocking(move || changes::file_diff(&PathBuf::from(repo), &path, untracked)).await
}

/// Stage (`section == "unstaged"`) or unstage (`section == "staged"`) the selected lines.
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

/// Stage whole files.
#[tauri::command]
async fn stage_files(repo: String, paths: Vec<String>) -> Result<(), String> {
    blocking(move || changes::stage_files(&PathBuf::from(repo), &paths)).await
}

/// Unstage whole files.
#[tauri::command]
async fn unstage_files(repo: String, paths: Vec<String>) -> Result<(), String> {
    blocking(move || changes::unstage_files(&PathBuf::from(repo), &paths)).await
}

/// Commit the index with `message`; returns the new commit's hash.
#[tauri::command]
async fn commit(repo: String, message: String) -> Result<String, String> {
    blocking(move || changes::commit(&PathBuf::from(repo), &message)).await
}

/// The commits of the checked-out branch since `base`, for the Reshape (interactive rebase)
/// board.
#[tauri::command]
async fn reshape_load(repo: String, base: Option<String>) -> Result<reshape::Plan, String> {
    blocking(move || reshape::load_plan(&PathBuf::from(repo), base.as_deref())).await
}

/// Rewrite the branch as the Reshape board says: reorder, squash, reword or drop commits.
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

/// Conflict check for the Reshape board: the first step that would stop on a conflict, if any.
/// Nothing is changed.
#[tauri::command]
async fn check_reshape(
    repo: String,
    base: String,
    steps: Vec<reshape::Step>,
) -> Result<Option<precheck::StepConflict>, String> {
    blocking(move || precheck::reshape(&PathBuf::from(repo), &base, &steps)).await
}

/// The rebase, merge, cherry-pick or revert in progress, if any, for the operation bar.
#[tauri::command]
async fn operation_state(repo: String) -> Result<reshape::OperationState, String> {
    blocking(move || reshape::state(&PathBuf::from(repo))).await
}

/// Continue the operation in progress after conflicts were resolved.
#[tauri::command]
async fn operation_continue(repo: String) -> Result<reshape::OperationState, String> {
    blocking(move || reshape::continue_op(&PathBuf::from(repo))).await
}

/// Abort the operation in progress.
#[tauri::command]
async fn operation_abort(repo: String) -> Result<reshape::OperationState, String> {
    blocking(move || reshape::abort_op(&PathBuf::from(repo))).await
}

/// Put every ref of the newest operation back where it was.
#[tauri::command]
async fn undo_last(repo: String) -> Result<String, String> {
    blocking(move || undo::undo_last(&PathBuf::from(repo))).await
}

/// Archived branches, stashes and detached work, newest first; prunes entries older than
/// `keep_days` (0 keeps them all).
#[tauri::command]
async fn archive_list(repo: String, keep_days: u32) -> Result<Vec<archive::Archived>, String> {
    blocking(move || Ok(archive::list(&PathBuf::from(repo), keep_days))).await
}

/// Bring an archived branch or stash back.
#[tauri::command]
async fn archive_restore(repo: String, ref_name: String) -> Result<String, String> {
    blocking(move || archive::restore(&PathBuf::from(repo), &ref_name)).await
}

/// Remove an archive entry for good.
#[tauri::command]
async fn archive_forget(repo: String, ref_name: String) -> Result<String, String> {
    blocking(move || archive::forget(&PathBuf::from(repo), &ref_name)).await
}

/// Apply the newest undone operation again.
#[tauri::command]
async fn redo_last(repo: String) -> Result<String, String> {
    blocking(move || undo::redo_last(&PathBuf::from(repo))).await
}

/// The queue and whether the scheduled task that runs it is set up.
#[derive(serde::Serialize)]
#[serde(rename_all = "camelCase")]
struct QueueState {
    /// Every queued item, finished ones included.
    items: Vec<queue::Item>,
    /// The Windows scheduled task that runs the queue while the app is closed.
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

/// The queue and the state of its scheduled task.
#[tauri::command]
async fn queue_list(app: AppHandle) -> Result<QueueState, String> {
    let dir = config_dir(&app)?;
    blocking(move || queue_state(&dir)).await
}

/// Queue a push of a whole branch at `due` (Unix seconds).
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

/// The commits a drip-feed would push one by one.
#[tauri::command]
async fn drip_source(repo: String, branch: String) -> Result<queue::DripSource, String> {
    blocking(move || queue::drip_source(&PathBuf::from(repo), &branch)).await
}

/// Queue one push per unpushed commit of `branch`, at the given times (one per commit, in
/// order).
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

/// Queue a commit of what is staged now, on the checked-out branch, at `due`.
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

/// Remove a queued item; with `rest`, also the later steps of its drip-feed.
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

/// Remove the finished items from the queue.
#[tauri::command]
async fn queue_clear_finished(app: AppHandle) -> Result<QueueState, String> {
    let dir = config_dir(&app)?;
    blocking(move || {
        queue::clear_finished(&dir)?;
        queue_state(&dir)
    })
    .await
}

/// The commits of `branch` with their dates, for the Redate dialog.
#[tauri::command]
async fn redate_load(repo: String, branch: String) -> Result<redate::RedateSource, String> {
    blocking(move || redate::load(&PathBuf::from(repo), &branch)).await
}

/// Rewrite the commits from `dates[0].hash` to the branch tip with the new dates.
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

/// A commit message suggested for what is staged.
#[tauri::command]
async fn suggest_message(repo: String) -> Result<suggest::Suggestion, String> {
    blocking(move || suggest::suggest_staged(&PathBuf::from(repo))).await
}

/// What clicking Commit would do with the changes: commits, branches and messages.
#[tauri::command]
async fn commit_plan(
    repo: String,
    options: commit_plan::Options,
) -> Result<commit_plan::Plan, String> {
    blocking(move || commit_plan::propose(&PathBuf::from(repo), &options)).await
}

/// The message suggested for some blocks and lines, for a commit edited by hand.
#[tauri::command]
async fn commit_plan_message(repo: String, units: Vec<String>) -> Result<suggest::Suggestion, String> {
    blocking(move || commit_plan::message_for(&PathBuf::from(repo), &units)).await
}

/// Stage the first suggested commit from every change; returns its message.
#[tauri::command]
async fn commit_plan_stage(repo: String) -> Result<suggest::Suggestion, String> {
    blocking(move || commit_plan::suggest_stage(&PathBuf::from(repo))).await
}

/// Commit the reviewed plan as one undoable step.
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

/// Branches for existing commits (oldest first), by evidence: for the resplit board and the
/// sidebar hint.
#[tauri::command]
async fn suggest_branches(
    repo: String,
    commits: Vec<String>,
) -> Result<Vec<commit_plan::BranchSuggestion>, String> {
    blocking(move || commit_plan::suggest_branches(&PathBuf::from(repo), &commits)).await
}

/// A branch's commits since its base, for the Resplit board.
#[tauri::command]
async fn resplit_load(
    repo: String,
    branch: String,
    base: Option<String>,
) -> Result<resplit::Source, String> {
    blocking(move || resplit::load(&PathBuf::from(repo), &branch, base.as_deref())).await
}

/// Check every proposed branch of a resplit: name problems and the first commit that does
/// not apply. Writes commit objects but no refs.
#[tauri::command]
async fn resplit_preview(
    repo: String,
    branch: String,
    base_ref: String,
    groups: Vec<resplit::Group>,
) -> Result<Vec<resplit::GroupPreview>, String> {
    blocking(move || resplit::preview(&PathBuf::from(repo), &branch, &base_ref, &groups)).await
}

/// Create the branches of a resplit, then delete, merge or move the source branch as
/// asked.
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

/// What merging `source` into `target` would do: commits, conflicts and whether it can
/// fast-forward.
#[tauri::command]
async fn merge_preview(
    repo: String,
    source: String,
    target: String,
) -> Result<merge::MergePreview, String> {
    blocking(move || merge::preview(&PathBuf::from(repo), &source, &target)).await
}

/// Merge `source` into `target`; conflicts go to the operation bar.
#[tauri::command]
async fn merge_branch(
    repo: String,
    source: String,
    target: String,
    message: String,
) -> Result<reshape::OperationState, String> {
    blocking(move || merge::merge(&PathBuf::from(repo), &source, &target, &message)).await
}

/// Check out a local branch, or create one tracking `origin/<name>` when only the remote one
/// exists.
#[tauri::command]
async fn switch_branch(repo: String, branch: String) -> Result<(), String> {
    blocking(move || merge::switch(&PathBuf::from(repo), &branch)).await
}

/// Every worktree of the repository, the main one first, with its uncommitted changes counted.
#[tauri::command]
async fn list_worktrees(repo: String) -> Result<Vec<worktrees::Worktree>, String> {
    blocking(move || worktrees::list(&PathBuf::from(repo))).await
}

/// The uncommitted changes of a worktree (`git status` lines), shown before removing it.
#[tauri::command]
async fn worktree_changes(path: String) -> Result<Vec<String>, String> {
    blocking(move || worktrees::changes(&PathBuf::from(path))).await
}

/// Where a new worktree for this branch or name goes by default: `<repo>-<name>` next to it.
#[tauri::command]
async fn worktree_default_path(repo: String, name: String) -> Result<String, String> {
    blocking(move || worktrees::default_path(&PathBuf::from(repo), &name)).await
}

/// `git worktree add`: a new branch at `start`, the local branch `start`, or `start` detached.
#[tauri::command]
async fn add_worktree(
    repo: String,
    path: String,
    start: String,
    new_branch: Option<String>,
) -> Result<String, String> {
    blocking(move || worktrees::add(&PathBuf::from(repo), &path, &start, new_branch.as_deref())).await
}

/// `git worktree remove`; `force` after the user saw its changes (`seen`) and agreed.
#[tauri::command]
async fn remove_worktree(
    repo: String,
    path: String,
    force: bool,
    seen: Vec<String>,
) -> Result<String, String> {
    blocking(move || worktrees::remove(&PathBuf::from(repo), &path, force, &seen)).await
}

/// `git worktree prune`: forget worktrees whose folders are gone.
#[tauri::command]
async fn prune_worktrees(repo: String) -> Result<String, String> {
    blocking(move || worktrees::prune(&PathBuf::from(repo))).await
}

/// The tags each remote had when last asked, and the local ones; no network.
#[tauri::command]
async fn remote_tags(repo: String) -> Result<tags::RemoteTags, String> {
    blocking(move || Ok(tags::remote_tags(&PathBuf::from(repo)))).await
}

/// Ask every remote for its tags (`git ls-remote --tags`) and keep the answer.
#[tauri::command]
async fn refresh_remote_tags(repo: String) -> Result<tags::RemoteTags, String> {
    blocking(move || Ok(tags::refresh(&PathBuf::from(repo)))).await
}

/// Why this cannot be a new tag's name, if it cannot.
#[tauri::command]
async fn tag_name_problem(repo: String, name: String) -> Result<Option<String>, String> {
    blocking(move || Ok(tags::name_problem(&PathBuf::from(repo), &name))).await
}

/// Tag a commit; annotated when there is a message. Undoable.
#[tauri::command]
async fn create_tag(repo: String, name: String, target: String, message: String) -> Result<String, String> {
    blocking(move || tags::create(&PathBuf::from(repo), &name, &target, &message)).await
}

/// Delete a local tag. Undoable.
#[tauri::command]
async fn delete_tag(repo: String, name: String) -> Result<String, String> {
    blocking(move || tags::delete(&PathBuf::from(repo), &name)).await
}

/// Push one tag to a remote, never forced.
#[tauri::command]
async fn push_tag(repo: String, remote: String, name: String) -> Result<String, String> {
    blocking(move || tags::push(&PathBuf::from(repo), &remote, &name)).await
}

/// Push every tag to a remote, never forced.
#[tauri::command]
async fn push_all_tags(repo: String, remote: String) -> Result<String, String> {
    blocking(move || tags::push_all(&PathBuf::from(repo), &remote)).await
}

/// Delete a tag on a remote; the local tag stays.
#[tauri::command]
async fn delete_remote_tag(repo: String, remote: String, name: String) -> Result<String, String> {
    blocking(move || tags::delete_remote(&PathBuf::from(repo), &remote, &name)).await
}

/// The app's config dir (settings, repositories, profiles, queue and logs).
fn config_dir(app: &AppHandle) -> Result<PathBuf, String> {
    app.path().app_config_dir().map_err(|e| e.to_string())
}

/// The saved profiles (name, email and GitHub login).
#[tauri::command]
fn list_profiles(app: AppHandle) -> Result<Vec<profiles::Profile>, String> {
    profiles::load(&config_dir(&app)?)
}

/// Add a profile (empty id) or replace the one with the same id; returns the list.
#[tauri::command]
fn save_profile(
    app: AppHandle,
    profile: profiles::Profile,
) -> Result<Vec<profiles::Profile>, String> {
    profiles::upsert(&config_dir(&app)?, profile)
}

/// Delete a profile; returns the list.
#[tauri::command]
fn delete_profile(app: AppHandle, id: String) -> Result<Vec<profiles::Profile>, String> {
    profiles::delete(&config_dir(&app)?, &id)
}

/// The identity the repository commits with, and the profile it matches.
#[tauri::command]
async fn repo_identity(app: AppHandle, repo: String) -> Result<profiles::Identity, String> {
    let list = profiles::load(&config_dir(&app)?)?;
    blocking(move || Ok(profiles::identity(&PathBuf::from(repo), &list))).await
}

/// Make the repository use a profile, written to the repository's own config.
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

/// The forge state of the repository (GitHub or GitLab): remote, login, requests and checks.
/// Never fails: when the forge cannot be reached, the result carries the reason and the last
/// state saved on disk.
#[tauri::command]
async fn forge_status(app: AppHandle, repo: String) -> Result<forge::ForgeStatus, String> {
    let cache = app.path().app_cache_dir().ok();
    blocking(move || Ok(forge::status(&PathBuf::from(repo), cache.as_deref()))).await
}

/// The last forge state saved on disk for the repository, shown while the fresh one loads.
#[tauri::command]
fn cached_forge_status(app: AppHandle, repo: String) -> Option<forge::ForgeStatus> {
    let cache = app.path().app_cache_dir().ok()?;
    forge::cache::load(&cache, &PathBuf::from(repo))
}

/// Remove a lock file a git program that stopped left behind (Remove lock file on an error
/// with `git::LOCKED`).
#[tauri::command]
async fn remove_lock(repo: String, lock: String) -> Result<(), String> {
    blocking(move || git::remove_lock(&PathBuf::from(repo), &PathBuf::from(lock))).await
}

/// Sign in as the repository's login, showing Git Credential Manager's window when it has no
/// stored sign-in (the Sign in button next to "not signed in").
#[tauri::command]
async fn forge_sign_in(repo: String) -> Result<(), String> {
    blocking(move || forge::sign_in(&PathBuf::from(repo))).await
}

/// Drop the stored sign-in for the repository's login and sign in again.
#[tauri::command]
async fn forge_sign_in_again(repo: String) -> Result<(), String> {
    blocking(move || forge::sign_in_again(&PathBuf::from(repo))).await
}

/// Push a local branch to the forge remote and set it as upstream. Never forces.
#[tauri::command]
async fn push_branch(repo: String, branch: String) -> Result<String, String> {
    blocking(move || forge::interactive(|| forge::push(&PathBuf::from(repo), &branch))).await
}

/// Suggested title and body for a pull or merge request from `head` into `base`, and what
/// still needs pushing.
#[tauri::command]
async fn pr_draft(repo: String, head: String, base: String) -> Result<forge::PrDraft, String> {
    blocking(move || forge::interactive(|| forge::pr_draft(&PathBuf::from(repo), &head, &base))).await
}

/// Open a pull or merge request for a branch that is already pushed.
#[tauri::command]
async fn create_pr(
    repo: String,
    head: String,
    base: String,
    title: String,
    body: String,
    draft: bool,
) -> Result<forge::PullRequest, String> {
    blocking(move || forge::interactive(|| forge::create_request(&PathBuf::from(repo), &head, &base, &title, &body, draft)))
        .await
}

/// Fetch the head of a pull or merge request (also from a fork) and return its commit.
#[tauri::command]
async fn fetch_request_head(repo: String, number: u64) -> Result<String, String> {
    blocking(move || forge::interactive(|| forge::requests::fetch_head(&PathBuf::from(repo), number))).await
}

/// Check out a pull or merge request from a fork as the local branch `pr-<n>`.
#[tauri::command]
async fn check_out_fork_request(repo: String, number: u64) -> Result<String, String> {
    blocking(move || forge::interactive(|| forge::requests::check_out_fork(&PathBuf::from(repo), number))).await
}

/// Run the failed jobs of a pipeline again.
#[tauri::command]
async fn run_pipeline_again(repo: String, id: u64) -> Result<String, String> {
    blocking(move || forge::interactive(|| forge::pipelines::run_again(&PathBuf::from(repo), id))).await
}

/// The workflows and branches a new pipeline can run on.
#[tauri::command]
async fn pipeline_choices(repo: String) -> Result<forge::pipelines::RunChoices, String> {
    blocking(move || forge::pipelines::run_choices(&PathBuf::from(repo))).await
}

/// A new pipeline file from a starter (GitHub: a workflow named `name`); its path in the work tree.
#[tauri::command]
async fn create_workflow(repo: String, name: String) -> Result<String, String> {
    blocking(move || forge::pipelines::create_workflow(&PathBuf::from(repo), &name)).await
}

/// Start a pipeline on a branch (GitHub: the given workflow).
#[tauri::command]
async fn run_pipeline(repo: String, workflow: Option<String>, branch: String) -> Result<String, String> {
    blocking(move || forge::interactive(|| forge::pipelines::run_new(&PathBuf::from(repo), workflow.as_deref(), &branch))).await
}

/// Notes for a release of `tag`, drafted from the commits since the tag before it.
#[tauri::command]
async fn release_draft(repo: String, tag: String) -> Result<forge::releases::ReleaseDraft, String> {
    blocking(move || forge::interactive(|| forge::releases::draft(&PathBuf::from(repo), &tag))).await
}

/// Make a release from a tag (a draft on GitHub unless `publish`), pushing the tag first when
/// the remote does not have it.
#[tauri::command]
async fn create_release(
    app: AppHandle,
    repo: String,
    release: forge::releases::NewRelease,
) -> Result<forge::releases::Release, String> {
    blocking(move || forge::interactive(|| {
        forge::releases::create(&PathBuf::from(repo), &release, &mut |p| {
            let _ = app.emit("release-upload", p);
        })
    }))
    .await
}

/// Publish a draft release (GitHub).
#[tauri::command]
async fn publish_release(repo: String, id: u64) -> Result<forge::releases::Release, String> {
    blocking(move || forge::interactive(|| forge::releases::publish(&PathBuf::from(repo), id))).await
}

/// Delete a draft release (GitHub).
#[tauri::command]
async fn delete_release_draft(repo: String, id: u64) -> Result<(), String> {
    blocking(move || forge::interactive(|| forge::releases::delete_draft(&PathBuf::from(repo), id))).await
}

/// Attach files from this computer to a draft release (GitHub), reporting each file's progress
/// as `release-upload` events. [`cancel_release_upload`] stops it.
#[tauri::command]
async fn attach_release_files(
    app: AppHandle,
    repo: String,
    attach: forge::releases::Attach,
) -> Result<forge::releases::Release, String> {
    blocking(move || forge::interactive(|| {
        forge::releases::attach(&PathBuf::from(repo), &attach, &mut |p| {
            let _ = app.emit("release-upload", p);
        })
    }))
    .await
}

/// Look at files picked for the release of `tag`: sizes, and whether they can be from the tag.
#[tauri::command]
async fn check_release_files(
    repo: String,
    tag: String,
    paths: Vec<String>,
) -> Result<forge::releases::AttachCheck, String> {
    blocking(move || forge::interactive(|| forge::releases::check_files(&PathBuf::from(repo), &tag, &paths))).await
}

/// Stop the upload of release files that runs now.
#[tauri::command]
fn cancel_release_upload() {
    forge::releases::cancel();
}

/// Delete one file of a draft release (GitHub).
#[tauri::command]
async fn delete_release_file(repo: String, id: u64, file: u64) -> Result<forge::releases::Release, String> {
    blocking(move || forge::interactive(|| forge::releases::delete_file(&PathBuf::from(repo), id, file))).await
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

/// The settings, also installing the branching rules they hold.
#[tauri::command]
fn get_settings(app: AppHandle) -> Result<settings::Settings, String> {
    let s = settings::load(&config_dir(&app)?);
    branching::install(&s.repo_branching);
    forge::install_rules(&s.forge_hosts);
    Ok(s)
}

/// Validate and save the settings, then apply the branching rules and log level.
#[tauri::command]
fn save_settings(
    app: AppHandle,
    settings: settings::Settings,
) -> Result<settings::Settings, String> {
    let saved = settings::save(&config_dir(&app)?, &settings)?;
    branching::install(&saved.repo_branching);
    forge::install_rules(&saved.forge_hosts);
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

/// Installed IDEs, cached for the session; `rescan` looks again.
#[tauri::command]
async fn detect_ides(rescan: bool) -> Result<Vec<ide::Ide>, String> {
    blocking(move || Ok(ide::detect(rescan))).await
}

/// The IDE that "Open in" uses for the repository, and where that choice comes from.
#[tauri::command]
async fn resolve_ide(app: AppHandle, repo: String) -> Result<settings::ResolvedIde, String> {
    let s = settings::load(&config_dir(&app)?);
    blocking(move || Ok(settings::resolve(&s, &repo, &ide::detect(false)))).await
}

/// Open the repository, or a file in it at `line`, in the IDE resolved for it.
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

/// The facts shown in Settings › About.
#[derive(serde::Serialize)]
#[serde(rename_all = "camelCase")]
struct AboutInfo {
    /// The app version.
    version: String,
    /// `git --version`, or why git could not run.
    git_version: String,
    /// The app config dir.
    config_dir: String,
    /// Where the log files are (`<config dir>/logs`).
    log_dir: String,
}

/// The tools Git Manager needs and newer versions of them and of the app (Settings › Updates,
/// the startup check). `force` asks GitHub again instead of using its answer from the last hours;
/// without `online` only the installed tools are looked at.
#[tauri::command]
async fn update_status(app: AppHandle, online: bool, force: bool) -> Result<updates::Status, String> {
    let version = app.package_info().version.to_string();
    let channel = settings::load(&config_dir(&app)?).release_channel;
    let pre = updates::wants_prereleases(&channel);
    blocking(move || Ok(updates::status(&version, online, pre, force))).await
}

/// Install or update a tool (`git` or `gcm`); returns what happened.
#[tauri::command]
async fn install_tool(id: String) -> Result<String, String> {
    blocking(move || updates::install(&id)).await
}

/// Version, git version and folders for Settings › About.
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

/// The git commands the app ran this session (the last [`git::HISTORY_LEN`]), oldest first,
/// masked, for the Git log panel.
#[tauri::command]
fn git_log() -> Vec<git::GitCall> {
    git::history()
}

/// Open the folder with the log files in the file manager.
#[tauri::command]
fn open_log_folder(app: AppHandle) -> Result<(), String> {
    use tauri_plugin_opener::OpenerExt;
    let dir = logging::log_dir(&config_dir(&app)?);
    std::fs::create_dir_all(&dir).map_err(|e| e.to_string())?;
    app.opener()
        .open_path(dir.to_string_lossy(), None::<&str>)
        .map_err(|e| e.to_string())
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

/// The crashes recorded since the last start, oldest first; each is returned once.
#[tauri::command]
fn take_crash_reports(app: AppHandle) -> Result<Vec<feedback::Crash>, String> {
    Ok(feedback::take_crashes(&config_dir(&app)?))
}

/// Versions and, when `log_lines` > 0, the end of the log, masked, for a report.
#[tauri::command]
async fn report_context(app: AppHandle, log_lines: usize) -> Result<feedback::ReportContext, String> {
    let version = app.package_info().version.to_string();
    let dir = config_dir(&app)?;
    blocking(move || {
        let git_version = git::run(&std::env::temp_dir(), &["--version"])
            .map(|v| v.trim().trim_start_matches("git version ").to_string())
            .unwrap_or_else(|e| e);
        Ok(feedback::ReportContext {
            version,
            os: feedback::os_label(),
            git_version,
            log: feedback::log_tail(&dir, log_lines),
        })
    })
    .await
}

/// File a report as an issue on the app's GitHub repository, as `login`.
#[tauri::command]
async fn send_feedback(login: String, title: String, body: String) -> Result<feedback::Sent, String> {
    blocking(move || forge::interactive(|| feedback::send(&login, &title, &body))).await
}

/// Start the app: set up logging and the panic hook, then either run the queue headless
/// (`--run-queue`) or open the window and serve the frontend's commands.
#[cfg_attr(mobile, tauri::mobile_entry_point)]
pub fn run() {
    // `--bench <repo>...`: time the reads the app makes when it opens a repository, no window.
    let args: Vec<String> = std::env::args().skip(1).collect();
    if args.iter().any(|a| a == "--bench") {
        bench::run(&args);
        return;
    }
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
            list_worktrees,
            worktree_changes,
            worktree_default_path,
            add_worktree,
            remove_worktree,
            prune_worktrees,
            remote_tags,
            refresh_remote_tags,
            tag_name_problem,
            create_tag,
            delete_tag,
            push_tag,
            push_all_tags,
            delete_remote_tag,
            search_commits,
            list_files,
            graph_search,
            load_graph,
            commit_detail,
            cleanup_candidates,
            delete_branches,
            restore_branch,
            fetch_all,
            background_fetch,
            watch_repo,
            unwatch_repo,
            commit_file_diff,
            add_forge_account,
            forge_avatar,
            author_logins,
            gitignore_templates,
            create_repo,
            remote_repos,
            clone_repo,
            cancel_clone,
            remote_heads,
            clone_folders,
            set_clone_folders,
            clone_state,
            clone_size,
            complete_clone,
            publish_info,
            publish_repo,
            pull_check,
            pull,
            pull_branch,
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
            check_commit_targets,
            check_revert,
            check_reshape,
            git_log,
            open_log_folder,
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
            update_status,
            install_tool,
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
            redo_last,
            archive_list,
            archive_restore,
            archive_forget,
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
            forge_status,
            cached_forge_status,
            forge_sign_in,
            forge_sign_in_again,
            remove_lock,
            fetch_request_head,
            check_out_fork_request,
            run_pipeline_again,
            pipeline_choices,
            run_pipeline,
            create_workflow,
            release_draft,
            create_release,
            publish_release,
            delete_release_draft,
            attach_release_files,
            check_release_files,
            cancel_release_upload,
            delete_release_file,
            push_branch,
            pr_draft,
            create_pr,
            git_call_history,
            log_frontend,
            take_crash_reports,
            report_context,
            send_feedback,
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
            if let Some(dir) = &dir {
                feedback::install(dir);
            }
            logging::install_panic_hook();
            if let Some(s) = &settings {
                branching::install(&s.repo_branching);
                forge::install_rules(&s.forge_hosts);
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
