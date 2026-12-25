//! Commands of the forge group (`src/gateway/forge.ts`): GitHub and GitLab: sign-in, requests, pipelines and releases.

use tauri::{AppHandle, Emitter, Runtime, State};

use crate::services::AppServices;
use crate::blocking;
use super::waited_for;
use crate::services::forge;
use crate::services::forge::authors;
use crate::services::forge::outgoing::{self, PushReceipt, SecretLines};
use crate::services::repositories::hub;

/// An account's profile picture on `host` (empty: github.com) as a data URL, cached for a
/// week; None when there is no copy and the forge cannot be reached.
#[tauri::command]
pub async fn forge_avatar(
    services: State<'_, AppServices>,
    host: Option<String>,
    login: String,
) -> Result<Option<String>, String> {
    let ctx = services.anywhere();
    let host = host.unwrap_or_default();
    blocking(move || Ok(hub::avatar(&ctx, &host, &login))).await
}

/// The accounts of the authors of the rows in view (`[hash, email]`), keyed by lower-case
/// email. Cached in `cache.db`.
#[tauri::command]
pub async fn author_logins(
    services: State<'_, AppServices>,
    repo: String,
    rows: Vec<[String; 2]>,
) -> Result<std::collections::BTreeMap<String, authors::Author>, String> {
    let ctx = services.repo(repo);
    blocking(move || Ok(authors::logins(&ctx, &rows))).await
}

/// The forge state of the repository (GitHub or GitLab): remote, login, requests and checks.
/// Never fails: when the forge cannot be reached, the result carries the reason and the last
/// state that was saved.
#[tauri::command]
pub async fn forge_status(
    services: State<'_, AppServices>,
    repo: String,
) -> Result<forge::ForgeStatus, String> {
    let ctx = services.repo(repo);
    blocking(move || Ok(forge::status(&ctx))).await
}

/// The last forge state saved for the repository, shown while the fresh one loads.
#[tauri::command]
pub async fn cached_forge_status(
    services: State<'_, AppServices>,
    repo: String,
) -> Result<Option<forge::ForgeStatus>, String> {
    let ctx = services.repo(repo);
    blocking(move || Ok(forge::cache::load(&ctx))).await
}

/// Sign in as the repository's login, showing Git Credential Manager's window when it has no
/// stored sign-in (the Sign in button next to "not signed in").
#[tauri::command]
pub async fn forge_sign_in(services: State<'_, AppServices>, repo: String) -> Result<(), String> {
    let ctx = services.repo(repo);
    blocking(move || forge::sign_in(&ctx)).await
}

/// Drop the stored sign-in for the repository's login and sign in again.
#[tauri::command]
pub async fn forge_sign_in_again(
    services: State<'_, AppServices>,
    repo: String,
) -> Result<(), String> {
    let ctx = services.repo(repo);
    blocking(move || forge::sign_in_again(&ctx)).await
}

/// What pushing a branch would do; `force`: replacing its upstream. Nothing is sent.
#[tauri::command]
pub async fn push_receipt(
    services: State<'_, AppServices>,
    repo: String,
    branch: String,
    force: bool,
) -> Result<PushReceipt, String> {
    let ctx = services.repo(repo);
    blocking(move || outgoing::receipt(&ctx, &branch, force)).await
}

/// The lines around something in the receipt that looks like a credential, in the clear.
#[tauri::command]
pub async fn secret_lines(
    services: State<'_, AppServices>,
    repo: String,
    commit: String,
    path: String,
    line: usize,
    id: String,
) -> Result<SecretLines, String> {
    let ctx = services.repo(repo);
    blocking(move || outgoing::secret_lines(&ctx, &commit, &path, line, &id)).await
}

/// Whether the forge protects the branch this one is pushed to; none when it cannot say.
#[tauri::command]
pub async fn branch_protected(
    services: State<'_, AppServices>,
    repo: String,
    branch: String,
    force: bool,
) -> Result<Option<bool>, String> {
    let ctx = services.repo(repo);
    blocking(move || Ok(outgoing::protected(&ctx, &branch, force))).await
}

/// Push a local branch and set it as upstream. With `lease` it replaces the remote branch, only if
/// that is still at this commit.
#[tauri::command]
pub async fn push_branch<R: Runtime>(
    app: AppHandle<R>,
    services: State<'_, AppServices>,
    repo: String,
    branch: String,
    lease: Option<String>,
) -> Result<String, String> {
    let ctx = waited_for(app, &services.repo(repo).interactive());
    blocking(move || forge::push(&ctx, &branch, lease.as_deref())).await
}

/// Suggested title and body for a pull or merge request from `head` into `base`, and what
/// still needs pushing.
#[tauri::command]
pub async fn pr_draft(
    services: State<'_, AppServices>,
    repo: String,
    head: String,
    base: String,
) -> Result<forge::PrDraft, String> {
    let ctx = services.repo(repo).interactive();
    blocking(move || forge::pr_draft(&ctx, &head, &base)).await
}

/// Open a pull or merge request for a branch that is already pushed.
#[tauri::command]
pub async fn create_pr(
    services: State<'_, AppServices>,
    repo: String,
    head: String,
    base: String,
    title: String,
    body: String,
    draft: bool,
) -> Result<forge::PullRequest, String> {
    let ctx = services.repo(repo).interactive();
    blocking(move || forge::create_request(&ctx, &head, &base, &title, &body, draft)).await
}

/// Ask people (and GitHub teams, `organization/team`) to review a pull or merge request.
#[tauri::command]
pub async fn ask_reviewers(
    services: State<'_, AppServices>,
    repo: String,
    number: u64,
    names: Vec<String>,
) -> Result<(), String> {
    let ctx = services.repo(repo).interactive();
    blocking(move || forge::requests::ask_reviewers(&ctx, number, &names)).await
}

/// Fetch the head of a pull or merge request (also from a fork) and return its commit.
#[tauri::command]
pub async fn fetch_request_head(
    services: State<'_, AppServices>,
    repo: String,
    number: u64,
) -> Result<String, String> {
    let ctx = services.repo(repo).interactive();
    blocking(move || forge::requests::fetch_head(&ctx, number)).await
}

/// Check out a pull or merge request from a fork as the local branch `pr-<n>`.
#[tauri::command]
pub async fn check_out_fork_request(
    services: State<'_, AppServices>,
    repo: String,
    number: u64,
) -> Result<String, String> {
    let ctx = services.repo(repo).interactive();
    blocking(move || forge::requests::check_out_fork(&ctx, number)).await
}

/// Run the failed jobs of a pipeline again.
#[tauri::command]
pub async fn run_pipeline_again(
    services: State<'_, AppServices>,
    repo: String,
    id: u64,
) -> Result<String, String> {
    let ctx = services.repo(repo).interactive();
    blocking(move || forge::pipelines::run_again(&ctx, id)).await
}

/// The workflows and branches a new pipeline can run on.
#[tauri::command]
pub async fn pipeline_choices(
    services: State<'_, AppServices>,
    repo: String,
) -> Result<forge::pipelines::RunChoices, String> {
    let ctx = services.repo(repo);
    blocking(move || forge::pipelines::run_choices(&ctx)).await
}

/// Start a pipeline on a branch (GitHub: the given workflow).
#[tauri::command]
pub async fn run_pipeline(
    services: State<'_, AppServices>,
    repo: String,
    workflow: Option<String>,
    branch: String,
) -> Result<String, String> {
    let ctx = services.repo(repo).interactive();
    blocking(move || forge::pipelines::run_new(&ctx, workflow.as_deref(), &branch)).await
}

/// A new pipeline file from a starter (GitHub: a workflow named `name`); its path in the work tree.
#[tauri::command]
pub async fn create_workflow(
    services: State<'_, AppServices>,
    repo: String,
    name: String,
) -> Result<String, String> {
    let ctx = services.repo(repo);
    blocking(move || forge::pipelines::create_workflow(&ctx, &name)).await
}

/// Notes for a release of `tag`, drafted from the commits since the tag before it.
#[tauri::command]
pub async fn release_draft(
    services: State<'_, AppServices>,
    repo: String,
    tag: String,
) -> Result<forge::releases::ReleaseDraft, String> {
    let ctx = services.repo(repo).interactive();
    blocking(move || forge::releases::draft(&ctx, &tag)).await
}

/// Make a release from a tag (a draft on GitHub unless `publish`), pushing the tag first when
/// the remote does not have it.
#[tauri::command]
pub async fn create_release<R: Runtime>(
    app: AppHandle<R>,
    services: State<'_, AppServices>,
    repo: String,
    release: forge::releases::NewRelease,
) -> Result<forge::releases::Release, String> {
    let ctx = services.repo(repo).interactive();
    blocking(move || {
        forge::releases::create(&ctx, &release, &mut |p| {
            let _ = app.emit("release-upload", p);
        })
    })
    .await
}

/// The title and notes a release has now, read from the forge to be edited.
#[tauri::command]
pub async fn release_text(
    services: State<'_, AppServices>,
    repo: String,
    id: u64,
    tag: String,
) -> Result<forge::releases::ReleaseText, String> {
    let ctx = services.repo(repo).interactive();
    blocking(move || forge::releases::text(&ctx, id, &tag)).await
}

/// Change a release's title, notes and pre-release mark, on a draft or a published one.
#[tauri::command]
pub async fn edit_release(
    services: State<'_, AppServices>,
    repo: String,
    edit: forge::releases::EditRelease,
) -> Result<forge::releases::Release, String> {
    let ctx = services.repo(repo).interactive();
    blocking(move || forge::releases::edit(&ctx, &edit)).await
}

/// Publish a draft release (GitHub).
#[tauri::command]
pub async fn publish_release(
    services: State<'_, AppServices>,
    repo: String,
    id: u64,
) -> Result<forge::releases::Release, String> {
    let ctx = services.repo(repo).interactive();
    blocking(move || forge::releases::publish(&ctx, id)).await
}

/// Delete a draft release (GitHub).
#[tauri::command]
pub async fn delete_release_draft(
    services: State<'_, AppServices>,
    repo: String,
    id: u64,
) -> Result<(), String> {
    let ctx = services.repo(repo).interactive();
    blocking(move || forge::releases::delete_draft(&ctx, id)).await
}

/// Attach files from this computer to a draft release (GitHub), reporting each file's progress
/// as `release-upload` events. [`cancel_release_upload`] stops it.
#[tauri::command]
pub async fn attach_release_files<R: Runtime>(
    app: AppHandle<R>,
    services: State<'_, AppServices>,
    repo: String,
    attach: forge::releases::Attach,
) -> Result<forge::releases::Release, String> {
    let ctx = services.repo(repo).interactive();
    blocking(move || {
        forge::releases::attach(&ctx, &attach, &mut |p| {
            let _ = app.emit("release-upload", p);
        })
    })
    .await
}

/// Look at files picked for the release of `tag`: sizes, and whether they can be from the tag.
#[tauri::command]
pub async fn check_release_files(
    services: State<'_, AppServices>,
    repo: String,
    tag: String,
    paths: Vec<String>,
) -> Result<forge::releases::AttachCheck, String> {
    let ctx = services.repo(repo).interactive();
    blocking(move || forge::releases::check_files(&ctx, &tag, &paths)).await
}

/// Stop the upload of release files that runs now.
#[tauri::command]
pub fn cancel_release_upload(services: State<'_, AppServices>) {
    forge::releases::cancel(&services.anywhere());
}

/// Delete one file of a draft release (GitHub).
#[tauri::command]
pub async fn delete_release_file(
    services: State<'_, AppServices>,
    repo: String,
    id: u64,
    file: u64,
) -> Result<forge::releases::Release, String> {
    let ctx = services.repo(repo).interactive();
    blocking(move || forge::releases::delete_file(&ctx, id, file)).await
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::commands::testing::{App, TestRepo, invoke};
    use serde_json::json;

    fn app() -> App {
        App::new(tauri::generate_handler![
            forge_avatar,
            author_logins,
            forge_status,
            cached_forge_status,
            forge_sign_in,
            forge_sign_in_again,
            push_receipt,
            secret_lines,
            branch_protected,
            push_branch,
            pr_draft,
            create_pr,
            ask_reviewers,
            fetch_request_head,
            check_out_fork_request,
            run_pipeline_again,
            pipeline_choices,
            run_pipeline,
            create_workflow,
            release_draft,
            create_release,
            release_text,
            edit_release,
            publish_release,
            delete_release_draft,
            attach_release_files,
            check_release_files,
            cancel_release_upload,
            delete_release_file,
        ])
    }

    /// The commands of a repository that is on no forge: every one reaches its service, which
    /// refuses before anything is asked of a host. The requests themselves are tested against a
    /// stub in `checks/fixture_tests.rs`.
    #[test]
    fn the_frontend_is_told_when_there_is_no_forge() {
        let r = TestRepo::new("forge-none");
        r.git(&["tag", "v1"]);
        let (repo, app) = (r.path(), app());
        let at = json!({ "repo": repo });
        let status = invoke(&app, "forge_status", at.clone()).unwrap();
        assert_eq!(
            (&status["repo"], &status["error"]),
            (&json!(null), &json!(null))
        );
        assert_eq!(
            invoke(&app, "cached_forge_status", at.clone()),
            Ok(json!(null))
        );
        let release = json!({
            "tag": "v1", "name": "", "notes": "", "prerelease": false, "publish": true,
        });
        let edit = json!({ "id": 1, "tag": "v1", "name": "", "notes": "", "prerelease": false });
        let attach = json!({ "id": 1, "paths": [], "checksums": false, "replace": false });
        for (command, args) in [
            ("pr_draft", json!({ "head": "main", "base": "main" })),
            (
                "create_pr",
                json!({ "head": "main", "base": "main", "title": "T", "body": "", "draft": false }),
            ),
            ("ask_reviewers", json!({ "number": 1, "names": ["kim"] })),
            ("fetch_request_head", json!({ "number": 1 })),
            ("check_out_fork_request", json!({ "number": 1 })),
            ("run_pipeline_again", json!({ "id": 1 })),
            ("pipeline_choices", json!({})),
            (
                "run_pipeline",
                json!({ "workflow": null, "branch": "main" }),
            ),
            ("create_workflow", json!({ "name": "CI" })),
            ("release_draft", json!({ "tag": "v1" })),
            ("create_release", json!({ "release": release })),
            ("release_text", json!({ "id": 1, "tag": "v1" })),
            ("edit_release", json!({ "edit": edit })),
            ("publish_release", json!({ "id": 1 })),
            ("delete_release_draft", json!({ "id": 1 })),
            ("attach_release_files", json!({ "attach": attach })),
            ("delete_release_file", json!({ "id": 1, "file": 2 })),
        ] {
            let mut args = args;
            args["repo"] = json!(repo);
            let refused = invoke(&app, command, args).unwrap_err().to_string();
            assert!(refused.contains("GitHub or GitLab"), "{command}: {refused}");
        }
        for command in ["forge_sign_in", "forge_sign_in_again"] {
            let refused = invoke(&app, command, at.clone()).unwrap_err().to_string();
            assert!(refused.contains("has no GitHub login"), "{refused}");
        }
        invoke(&app, "cancel_release_upload", json!({})).unwrap();
    }

    #[test]
    fn the_frontend_pushes_a_branch() {
        let r = TestRepo::new("forge-push").with_origin();
        r.git(&["branch", "feat"]);
        let args = json!({ "repo": r.path(), "branch": "feat" });
        let asked = json!({ "repo": r.path(), "branch": "feat", "force": false });
        let receipt = invoke(&app(), "push_receipt", asked.clone()).unwrap();
        assert_eq!(receipt["newBranch"], json!(true), "{receipt}");
        assert_eq!(invoke(&app(), "branch_protected", asked), Ok(json!(null)));
        invoke(&app(), "push_branch", args).unwrap();
        assert_eq!(
            r.git(&["rev-parse", "--abbrev-ref", "feat@{u}"]),
            "origin/feat"
        );
    }

    #[test]
    fn a_found_credential_is_shown_with_the_lines_around_it() {
        let r = TestRepo::new("forge-secret").with_origin();
        r.git(&["switch", "-q", "-c", "feat"]);
        let value = format!("https://lea:{}@example.org", "hunter22");
        let long = "ü".repeat(400);
        let text = format!("1\n2\n3\n4\n{long} \"{value}\"; // x\n6\n");
        std::fs::write(r.dir.join("my file.txt"), text).unwrap();
        r.git(&["add", "."]);
        r.git(&["commit", "-qm", "secret"]);
        let asked = json!({ "repo": r.path(), "branch": "feat", "force": false });
        let receipt = invoke(&app(), "push_receipt", asked).unwrap();
        let f = &receipt["findings"][0];
        let show = |line: &serde_json::Value| {
            let args = json!({ "repo": r.path(), "commit": f["commit"], "path": f["path"], "line": line, "id": f["id"] });
            invoke(&app(), "secret_lines", args)
        };
        let shown = show(&f["line"]).unwrap();
        assert_eq!(shown["value"], json!(value.strip_suffix("example.org")));
        assert_eq!(shown["after"], json!("example.org\"; // x"));
        assert_eq!(shown["before"], json!(format!("{} \"", "ü".repeat(298))));
        assert_eq!((&shown["above"], &shown["below"]), (&json!(["2", "3", "4"]), &json!(["6"])));
        for elsewhere in [0, 1, 99] {
            assert!(show(&json!(elsewhere)).is_err());
        }
    }

    #[test]
    fn the_frontend_gets_logins_and_file_checks_without_a_host() {
        let r = TestRepo::new("forge-files");
        r.git(&["tag", "v1"]);
        let (repo, app) = (r.path(), app());
        let rows = json!([
            ["abc", "12+octo@users.noreply.github.com"],
            ["def", "t@example.org"]
        ]);
        assert_eq!(
            invoke(&app, "author_logins", json!({ "repo": repo, "rows": rows })),
            Ok(json!({ "12+octo@users.noreply.github.com": { "host": "github.com", "login": "octo" } }))
        );
        let no_host = json!({ "host": "code.example.org", "login": "lea" });
        assert_eq!(invoke(&app, "forge_avatar", no_host), Ok(json!(null)));
        let file = r.dir.join("a.txt");
        let args = json!({ "repo": repo, "tag": "v1", "paths": [file.to_string_lossy()] });
        let check = invoke(&app, "check_release_files", args).unwrap();
        assert_eq!(check["headIsTag"], json!(true), "{check}");
    }
}
