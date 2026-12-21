//! Commands of the repositories group (`src/gateway/repositories.ts`): the repository list, new, clone, complete and publish.

use std::path::PathBuf;

use tauri::{AppHandle, Emitter, State};

use crate::repo_ctx::RepoCtx;
use crate::services::AppServices;
use crate::{accounts, blocking, cloning, forge, hub, repos};

/// A repository that was just created or cloned, and the repo list with it.
#[derive(serde::Serialize)]
pub struct AddedRepo {
    /// The repository list after the change.
    repos: Vec<repos::RepoEntry>,
    /// The repository that was added.
    entry: repos::RepoEntry,
}

/// The saved repository list for the switcher; empty when nothing was added yet.
#[tauri::command]
pub fn list_repos(app: AppHandle) -> Result<Vec<repos::RepoEntry>, String> {
    repos::load(&app)
}

/// Add a folder to the repository list. Any folder inside a work tree resolves to the work
/// tree's top level.
#[tauri::command]
pub async fn add_repo(app: AppHandle, path: String) -> Result<Vec<repos::RepoEntry>, String> {
    blocking(move || repos::add(&app, &path)).await
}

/// Drop a repository from the list; its folder is left alone.
#[tauri::command]
pub fn remove_repo(app: AppHandle, path: String) -> Result<Vec<repos::RepoEntry>, String> {
    repos::remove(&app, &path)
}

/// The names of GitHub's .gitignore templates, for the New repository dialog.
#[tauri::command]
pub async fn gitignore_templates() -> Result<Vec<String>, String> {
    blocking(hub::gitignore_templates).await
}

/// Create a new repository in `parent/name` with an optional .gitignore and README and a
/// first commit, using a profile's identity when given, and add it to the list.
#[tauri::command]
pub async fn create_repo(
    app: AppHandle,
    services: State<'_, AppServices>,
    parent: String,
    name: String,
    gitignore: Option<String>,
    readme: bool,
    profile: Option<String>,
) -> Result<AddedRepo, String> {
    let list = services.accounts()?.list()?;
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
            identity: p.as_ref().map(|p| {
                (
                    p.name.as_str(),
                    p.email.as_str(),
                    p.login.as_str(),
                    p.host.as_str(),
                )
            }),
        })?;
        let (repos, entry) = repos::add_entry(&app, &path.to_string_lossy())?;
        Ok(AddedRepo { repos, entry })
    })
    .await
}

/// Repositories of every profile's GitHub or GitLab account (and GitHub organizations), for
/// the Clone dialog.
#[tauri::command]
pub async fn remote_repos(services: State<'_, AppServices>) -> Result<hub::RemoteRepoList, String> {
    let mut accounts: Vec<(String, String)> = services
        .accounts()?
        .list()?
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
pub async fn clone_repo(
    app: AppHandle,
    services: State<'_, AppServices>,
    url: String,
    parent: String,
    folder: String,
    login: Option<String>,
    options: Option<cloning::Options>,
) -> Result<AddedRepo, String> {
    let list = services.accounts()?.list()?;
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
        }) {
            accounts::apply(&RepoCtx::open(&path), p)?;
        }
        let (repos, entry) = repos::add_entry(&app, &path.to_string_lossy())?;
        Ok(AddedRepo { repos, entry })
    })
    .await
}

/// Stop the clone, or the fetch of the This clone part, that runs now.
#[tauri::command]
pub fn cancel_clone() {
    cloning::cancel();
}

/// The branches of a repository before cloning it (`git ls-remote`), signing in as `login`.
#[tauri::command]
pub async fn remote_heads(
    url: String,
    login: Option<String>,
) -> Result<cloning::RemoteHeads, String> {
    blocking(move || {
        let pin = login.as_deref().map(|l| hub::credential_pin(&url, l));
        cloning::remote_heads(&url, pin.as_deref())
    })
    .await
}

/// Top-level folders of HEAD with file counts, and those a sparse checkout holds now.
#[tauri::command]
pub async fn clone_folders(
    services: State<'_, AppServices>,
    repo: String,
) -> Result<cloning::Folders, String> {
    let ctx = services.repo(repo);
    blocking(move || cloning::folders(&ctx)).await
}

/// Check out these top-level folders only, or every folder when None, reporting progress as
/// `clone-progress` events.
#[tauri::command]
pub async fn set_clone_folders(
    app: AppHandle,
    services: State<'_, AppServices>,
    repo: String,
    folders: Option<Vec<String>>,
) -> Result<(), String> {
    let ctx = services.repo(repo);
    blocking(move || {
        cloning::set_folders(&ctx, folders.as_deref(), &mut |p| {
            let _ = app.emit("clone-progress", p);
        })
    })
    .await
}

/// What the open repository holds less of than the whole repository (the This clone part).
#[tauri::command]
pub async fn clone_state(
    services: State<'_, AppServices>,
    repo: String,
) -> Result<cloning::CloneState, String> {
    let ctx = services.repo(repo);
    blocking(move || Ok(cloning::state(&ctx))).await
}

/// About how much Download all files fetches: the forge's size and what the clone holds.
#[tauri::command]
pub async fn clone_size(
    services: State<'_, AppServices>,
    repo: String,
) -> Result<cloning::SizeEstimate, String> {
    let ctx = services.repo(repo);
    blocking(move || Ok(cloning::estimate(&ctx))).await
}

/// Complete a partial clone: more history, every file's contents, or every branch, reporting
/// progress as `clone-progress` events.
#[tauri::command]
pub async fn complete_clone(
    app: AppHandle,
    services: State<'_, AppServices>,
    repo: String,
    action: String,
    more: Option<cloning::More>,
) -> Result<(), String> {
    let ctx = services.repo(repo);
    blocking(move || {
        let mut progress = |p| {
            let _ = app.emit("clone-progress", p);
        };
        match action.as_str() {
            "history" => {
                cloning::fetch_more(&ctx, more.unwrap_or(cloning::More::All), &mut progress)
            }
            "files" => cloning::download_all(&ctx, &mut progress),
            "branches" => cloning::fetch_every_branch(&ctx, &mut progress),
            other => Err(format!("Unknown action {other}.")),
        }
    })
    .await
}

/// What the Publish dialog needs: where the repository can be created (the account, then its
/// organizations), the suggested name, and the branch and remote it will use.
#[tauri::command]
pub async fn publish_info(
    services: State<'_, AppServices>,
    repo: String,
    login: String,
) -> Result<hub::PublishInfo, String> {
    let ctx = services.repo(repo);
    blocking(move || forge::interactive(|| hub::publish_info(&ctx, &login))).await
}

/// Create the repository on GitHub, add it as a remote and push the current branch.
#[tauri::command]
pub async fn publish_repo(
    services: State<'_, AppServices>,
    repo: String,
    login: String,
    owner: String,
    name: String,
    description: String,
    private: bool,
) -> Result<hub::Published, String> {
    let ctx = services.repo(repo);
    blocking(move || {
        forge::interactive(|| hub::publish(&ctx, &login, &owner, &name, &description, private))
    })
    .await
}
