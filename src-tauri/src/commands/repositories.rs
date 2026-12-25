//! Commands of the repositories group (`src/gateway/repositories.ts`): the repository list, new, clone, complete and publish.

use std::path::PathBuf;

use tauri::{AppHandle, Emitter, Runtime, State};

use crate::services::AppServices;
use crate::services::repositories::{AddedRepo, CloneRequest, CreateRequest, RepoEntry, typed_folder};
use crate::blocking;
use super::waited_for;
use crate::services::repositories::{cloning, details, health, hub};

/// The saved repository list for the switcher; empty when nothing was added yet.
#[tauri::command]
pub fn list_repos(services: State<'_, AppServices>) -> Result<Vec<RepoEntry>, String> {
    services.repositories()?.list()
}

/// Add a folder to the repository list. Any folder inside a work tree resolves to the work
/// tree's top level; the path may be typed by hand.
#[tauri::command]
pub async fn add_repo(
    services: State<'_, AppServices>,
    path: PathBuf,
) -> Result<AddedRepo, String> {
    let repositories = services.repositories()?;
    blocking(move || repositories.add(typed_folder(&path))).await
}

/// Drop a repository from the list; its folder is left alone.
#[tauri::command]
pub fn remove_repo(
    services: State<'_, AppServices>,
    path: String,
) -> Result<Vec<RepoEntry>, String> {
    services.repositories()?.remove(&path)
}

/// What the switcher shows of a repository besides its name: where it is published, its owner,
/// contributors and last change. With `pictures`, GitHub may be asked for contributors' logins.
#[tauri::command]
pub async fn repo_details(
    services: State<'_, AppServices>,
    repo: String,
    pictures: bool,
) -> Result<details::RepoDetails, String> {
    let ctx = services.repo(repo);
    blocking(move || details::details(&ctx, pictures)).await
}

/// The names of GitHub's .gitignore templates, for the New repository dialog.
#[tauri::command]
pub async fn gitignore_templates(services: State<'_, AppServices>) -> Result<Vec<String>, String> {
    let ctx = services.anywhere();
    blocking(move || hub::gitignore_templates(&ctx)).await
}

/// Create a new repository in `parent/name` with an optional .gitignore and README and a
/// first commit, using a profile's identity when given, and add it to the list.
#[tauri::command]
pub async fn create_repo(
    services: State<'_, AppServices>,
    parent: PathBuf,
    name: String,
    gitignore: Option<String>,
    readme: bool,
    profile: Option<String>,
) -> Result<AddedRepo, String> {
    let repositories = services.repositories()?;
    let request = CreateRequest {
        parent: typed_folder(&parent),
        name,
        gitignore,
        readme,
        profile,
    };
    blocking(move || repositories.create(&request)).await
}

/// Repositories of every profile's GitHub or GitLab account (and GitHub organizations), for
/// the Clone dialog.
#[tauri::command]
pub async fn remote_repos(services: State<'_, AppServices>) -> Result<hub::RemoteRepoList, String> {
    let repositories = services.repositories()?;
    blocking(move || repositories.on_hosts()).await
}

/// Clone `url` into `parent/folder` with the dialog's `options`, reporting progress as
/// `clone-progress` events, apply the profile of `login` when one matches, and add the clone
/// to the list. [`cancel_clone`] stops it and removes the half-made folder.
#[tauri::command]
pub async fn clone_repo<R: Runtime>(
    app: AppHandle<R>,
    services: State<'_, AppServices>,
    url: String,
    parent: PathBuf,
    folder: String,
    login: Option<String>,
    options: Option<cloning::Options>,
) -> Result<AddedRepo, String> {
    let repositories = services.repositories()?;
    let request = CloneRequest {
        url,
        parent: typed_folder(&parent),
        folder,
        login,
        options: options.unwrap_or_default(),
    };
    blocking(move || repositories.clone_repo(&request, &mut tell_progress(app))).await
}

/// Sends each step of a clone or fetch as a `clone-progress` event.
fn tell_progress<R: Runtime>(app: AppHandle<R>) -> impl FnMut(hub::CloneProgress) {
    move |p| drop(app.emit("clone-progress", p))
}

/// Stop the clone, or the fetch of the This clone part, that runs now.
#[tauri::command]
pub fn cancel_clone(services: State<'_, AppServices>) {
    cloning::cancel(&services.anywhere());
}

/// The branches of a repository before cloning it (`git ls-remote`), signing in as `login`.
#[tauri::command]
pub async fn remote_heads(
    services: State<'_, AppServices>,
    url: String,
    login: Option<String>,
) -> Result<cloning::RemoteHeads, String> {
    let ctx = services.anywhere();
    blocking(move || cloning::remote_heads(&ctx, &url, login.as_deref())).await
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
pub async fn set_clone_folders<R: Runtime>(
    app: AppHandle<R>,
    services: State<'_, AppServices>,
    repo: String,
    folders: Option<Vec<String>>,
) -> Result<(), String> {
    let ctx = services.repo(repo);
    blocking(move || cloning::set_folders(&ctx, folders.as_deref(), &mut tell_progress(app))).await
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

/// The repository's size and shape, and what keeps it fast (Repository health).
#[tauri::command]
pub async fn repo_health(
    services: State<'_, AppServices>,
    repo: String,
) -> Result<health::Health, String> {
    let ctx = services.repo(repo);
    blocking(move || health::health(&ctx)).await
}

/// Run `git maintenance` now; answers with how long the app's reads took before and after.
#[tauri::command]
pub async fn run_maintenance(
    services: State<'_, AppServices>,
    repo: String,
) -> Result<health::Maintained, String> {
    let ctx = services.repo(repo);
    blocking(move || health::maintain(&ctx)).await
}

/// Have git maintain the repository on a schedule, or no longer.
#[tauri::command]
pub async fn schedule_maintenance(
    services: State<'_, AppServices>,
    repo: String,
    on: bool,
) -> Result<(), String> {
    let ctx = services.repo(repo);
    blocking(move || health::schedule(&ctx, on)).await
}

/// Complete a partial clone: more history, every file's contents, or every branch, reporting
/// progress as `clone-progress` events.
#[tauri::command]
pub async fn complete_clone<R: Runtime>(
    app: AppHandle<R>,
    services: State<'_, AppServices>,
    repo: String,
    action: String,
    more: Option<cloning::More>,
) -> Result<(), String> {
    let ctx = services.repo(repo);
    blocking(move || cloning::complete(&ctx, &action, more, &mut tell_progress(app))).await
}

/// What the Publish dialog needs for an account on `host`: where the repository can be created
/// (the account, then its organizations or groups), the suggested name, and the branch and remote it will use.
#[tauri::command]
pub async fn publish_info(
    services: State<'_, AppServices>,
    repo: String,
    host: String,
    login: String,
) -> Result<hub::PublishInfo, String> {
    let ctx = services.repo(repo).interactive();
    blocking(move || hub::publish_info(&ctx, &host, &login)).await
}

/// Create the repository on GitHub or GitLab, add it as a remote and push the current branch.
#[tauri::command]
pub async fn publish_repo<R: Runtime>(
    app: AppHandle<R>,
    services: State<'_, AppServices>,
    repo: String,
    publish: hub::Publish,
) -> Result<hub::Published, String> {
    let ctx = waited_for(app, &services.repo(repo).interactive());
    blocking(move || hub::publish(&ctx, &publish)).await
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::commands::testing::{App, TestRepo, invoke};
    use crate::checks::test_git::sh;
    use serde_json::json;

    fn app() -> App {
        App::new(tauri::generate_handler![
            list_repos,
            add_repo,
            remove_repo,
            repo_details,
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
            crate::commands::accounts::save_profile,
        ])
    }

    #[test]
    fn the_frontend_keeps_a_list_of_repositories() {
        let r = TestRepo::new("repos-list");
        let app = app();
        assert_eq!(invoke(&app, "list_repos", json!({})), Ok(json!([])));
        std::fs::create_dir(r.dir.join("sub")).unwrap();
        // A folder inside a work tree adds its top level, once.
        let sub = json!({ "path": r.dir.join("sub").to_string_lossy() });
        let added = invoke(&app, "add_repo", sub).unwrap();
        let list = added["repos"].clone();
        assert_eq!(added["entry"], list[0]);
        // Pasted with quotes around it, as Windows copies a path.
        let quoted = json!({ "path": format!(" \"{}\" ", r.path()) });
        assert_eq!(invoke(&app, "add_repo", quoted), Ok(added));
        let half = invoke(&app, "add_repo", json!({ "path": "code/app" })).unwrap_err().to_string();
        assert!(half.contains("not a full path"), "{half}");
        assert_eq!(list.as_array().unwrap().len(), 1, "{list}");
        assert_eq!(invoke(&app, "list_repos", json!({})), Ok(list.clone()));
        let outside = json!({ "path": r.root.join("missing").to_string_lossy() });
        let refused = invoke(&app, "add_repo", outside).unwrap_err().to_string();
        assert!(refused.contains("does not exist"), "{refused}");
        let gone = invoke(&app, "remove_repo", json!({ "path": list[0]["path"] }));
        assert_eq!(gone, Ok(json!([])));

        // Accounts without a login have nothing to list, so no host is asked.
        let none = invoke(&app, "remote_repos", json!({}));
        assert_eq!(none, Ok(json!({ "repos": [], "errors": [] })));
    }

    #[test]
    fn the_frontend_shows_the_details_of_a_repository() {
        let r = TestRepo::new("repos-details");
        let app = app();
        // Without pictures, no test asks GitHub anything.
        let ask = |path: String| {
            invoke(&app, "repo_details", json!({ "repo": path, "pictures": false })).unwrap()
        };
        let committed: i64 = r.git(&["log", "-1", "--format=%ct"]).parse().unwrap();
        let plain = ask(r.path());
        assert_eq!(plain["forge"], json!(null));
        assert_eq!(plain["edited"], json!(committed));
        assert_eq!(plain["contributorCount"], json!(1));
        assert_eq!(plain["contributors"][0]["name"], json!("Test"));

        // Its remote, another author, and a file written after the last commit.
        r.git(&["remote", "add", "origin", "https://github.com/octo/demo.git"]);
        let author = "--author=Octo <12+octo@users.noreply.github.com>";
        r.git(&["commit", "-q", "--allow-empty", "-m", "second", author]);
        r.write("new file.txt", "x\n");
        let file = std::fs::File::options()
            .write(true)
            .open(r.dir.join("new file.txt"))
            .unwrap();
        let ahead = std::time::SystemTime::now() + std::time::Duration::from_secs(3600);
        file.set_modified(ahead).unwrap();
        let before = crate::core::repo_state::now();
        let changed = ask(r.path());
        assert_eq!(changed["forge"]["owner"], json!("octo"));
        assert_eq!(changed["contributorCount"], json!(2));
        assert!(changed["contributors"].to_string().contains(r#""login":"octo""#));
        // Never in the future.
        let edited = changed["edited"].as_i64().unwrap();
        assert!((before..=before + 60).contains(&edited), "{edited}");

        // A folder that is gone has nothing to show.
        let gone = ask(r.root.join("missing").to_string_lossy().into_owned());
        assert_eq!(
            gone,
            json!({ "forge": null, "contributors": [], "contributorCount": 0, "edited": null, "worktrees": [] })
        );
    }

    #[test]
    fn the_frontend_creates_a_repository_with_a_profile() {
        let r = TestRepo::new("repos-create");
        let app = app();
        let profile = json!({
            "id": "", "label": "Work", "name": "Lea", "email": "lea@example.org",
            "login": "", "host": "github.com",
        });
        let saved = invoke(&app, "save_profile", json!({ "profile": profile })).unwrap();
        let mut args = json!({
            "parent": r.root.to_string_lossy(), "name": "fresh", "gitignore": null,
            "readme": true, "profile": saved[0]["id"],
        });
        let made = invoke(&app, "create_repo", args.clone()).unwrap();
        assert_eq!(made["entry"]["name"], json!("fresh"));
        assert_eq!(made["repos"].as_array().unwrap().len(), 1);
        let fresh = r.root.join("fresh");
        assert_eq!(
            sh(&fresh, &["log", "--format=%an <%ae>"]),
            "Lea <lea@example.org>"
        );
        let info = json!({ "repo": r.path(), "host": "github.com", "login": "lea" });
        r.git(&["remote", "add", "origin", "https://github.com/lea/demo.git"]);
        let refused = invoke(&app, "publish_info", info).unwrap_err().to_string();
        assert!(refused.contains("already has a GitHub"), "{refused}");
        for (host, expected) in [
            ("github.com", "is not a repository name GitHub accepts"),
            ("gitlab.com", "is not a repository name GitLab accepts"),
            ("code.example.org", "is not a known host"),
        ] {
            let publish = json!({
                "host": host, "login": "lea", "owner": "lea",
                "name": "not a name", "description": "", "private": true,
            });
            let args = json!({ "repo": fresh.to_string_lossy(), "publish": publish });
            let refused = invoke(&app, "publish_repo", args).unwrap_err().to_string();
            assert!(refused.contains(expected), "{refused}");
        }
        args["name"] = json!("other");
        args["profile"] = json!("gone");
        let refused = invoke(&app, "create_repo", args).unwrap_err().to_string();
        assert!(refused.contains("no longer exists"), "{refused}");
        assert!(!r.root.join("other").exists());
    }

    #[test]
    fn the_frontend_clones_partly_and_completes_the_clone() {
        let r = TestRepo::new("repos-clone").with_origin();
        let app = app();
        r.commit("docs/x.txt", "x\n", "second");
        r.git(&["push", "-q", "origin", "main", "main:refs/heads/feat"]);
        let progress = app.listen("clone-progress");
        // A file URL goes through the transport, so the depth counts.
        let url = format!(
            "file:///{}",
            r.root
                .join("origin.git")
                .to_string_lossy()
                .replace('\\', "/")
        );
        let heads = invoke(&app, "remote_heads", json!({ "url": url, "login": null })).unwrap();
        assert_eq!(heads["default"], json!("main"), "{heads}");
        let made = invoke(
            &app,
            "clone_repo",
            json!({
                "url": url, "parent": r.root.to_string_lossy(), "folder": "part", "login": null,
                "options": { "depth": 1, "branch": "main" },
            }),
        )
        .unwrap();
        assert!(progress.try_iter().count() > 0);
        let part = r.root.join("part");
        let at = json!({ "repo": made["entry"]["path"] });
        let count = || sh(&part, &["rev-list", "--count", "HEAD"]);
        assert_eq!(count(), "1");
        let state = invoke(&app, "clone_state", at.clone()).unwrap();
        assert!(state["shallowSince"].is_string(), "{state}");
        assert_eq!(
            invoke(&app, "clone_size", at.clone()).unwrap()["full"],
            json!(null)
        );

        let folders = invoke(&app, "clone_folders", at.clone()).unwrap();
        assert!(folders.to_string().contains("docs"), "{folders}");
        let only = |folders| json!({ "repo": made["entry"]["path"], "folders": folders });
        invoke(&app, "set_clone_folders", only(json!([]))).unwrap();
        assert!(!part.join("docs").exists());
        invoke(&app, "set_clone_folders", only(json!(null))).unwrap();
        assert!(part.join("docs/x.txt").exists());

        invoke(&app, "cancel_clone", json!({})).unwrap();
        let complete = |action: &str| {
            let args = json!({ "repo": made["entry"]["path"], "action": action, "more": null });
            invoke(&app, "complete_clone", args)
        };
        complete("history").unwrap();
        assert_eq!(count(), "2");
        complete("branches").unwrap();
        assert!(sh(&part, &["branch", "-r"]).contains("origin/feat"));
        assert_eq!(complete("all"), Err(json!("Unknown action all.")));
    }
}
