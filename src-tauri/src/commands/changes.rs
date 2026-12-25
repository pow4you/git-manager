//! Commands of the changes group (`src/gateway/changes.ts`): the working tree, staging, commits and Suggest split.

use std::path::PathBuf;

use tauri::{AppHandle, Runtime, State};

use crate::core::saved::Answer;
use crate::services::AppServices;
use crate::blocking;
use super::waited_for;
use crate::core::repo_state;
use crate::services::changes::{self, bounded, contents};
use crate::services::changes::discard::{self, DiscardPreview};
use crate::services::changes::engine::{self as commit_plan, absorb};
use crate::services::changes::receipt::{self, CommitReceipt};
use crate::services::sync::Stash;

/// The working tree's changed files, staged and unstaged. `since`
/// says which saved answer will do (see [`crate::core::saved`]).
#[tauri::command]
pub async fn working_status(
    services: State<'_, AppServices>,
    repo: String,
    since: Option<u64>,
) -> Result<Answer<Vec<changes::FileStatus>>, String> {
    let ctx = services.repo(repo);
    blocking(move || changes::STATUS.answer(&ctx, since)).await
}

/// The diff of one changed file in the working tree or the index, as hunks with line ids: the
/// first `lines` lines of each section. A large new file is only read with `big`.
#[tauri::command]
pub async fn file_diff(
    services: State<'_, AppServices>,
    repo: String,
    path: String,
    untracked: bool,
    lines: Option<usize>,
    big: Option<bool>,
) -> Result<changes::FileDiff, String> {
    let ctx = services.repo(repo);
    blocking(move || bounded::file_diff(&ctx, &path, untracked, lines, big.unwrap_or(false))).await
}

/// What there is of a file before and after a change, to show it as a picture, sound, video or
/// document: of commit `hash`, or of the work tree without one.
#[tauri::command]
pub async fn file_sides(
    services: State<'_, AppServices>,
    repo: String,
    hash: Option<String>,
    path: String,
    old_path: Option<String>,
) -> Result<contents::Sides, String> {
    let ctx = services.repo(repo);
    blocking(move || contents::sides(&ctx, hash.as_deref(), &path, old_path.as_deref())).await
}

/// One side's contents, as they are: git's `blob`, or the file on disk without one.
#[tauri::command]
pub async fn file_bytes(
    services: State<'_, AppServices>,
    repo: String,
    path: String,
    blob: Option<String>,
) -> Result<tauri::ipc::Response, String> {
    let ctx = services.repo(repo);
    blocking(move || contents::bytes(&ctx, &path, blob.as_deref()).map(tauri::ipc::Response::new)).await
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

/// What looks off about what is staged; everything empty when nothing does.
#[tauri::command]
pub async fn commit_receipt(
    services: State<'_, AppServices>,
    repo: String,
) -> Result<CommitReceipt, String> {
    let (accounts, ctx) = (services.accounts()?, services.repo(repo));
    blocking(move || receipt::check(&ctx, &accounts)).await
}

/// What discarding these files (every change when there are none) would do. Nothing is changed.
#[tauri::command]
pub async fn discard_preview(
    services: State<'_, AppServices>,
    repo: String,
    paths: Vec<String>,
) -> Result<DiscardPreview, String> {
    let ctx = services.repo(repo);
    blocking(move || discard::preview(&ctx, &paths)).await
}

/// Discard the changes in these files. Returns the stash that keeps them, which is in the Archive.
#[tauri::command]
pub async fn discard_changes(
    services: State<'_, AppServices>,
    repo: String,
    paths: Vec<String>,
) -> Result<Stash, String> {
    let ctx = services.repo(repo);
    blocking(move || discard::discard(&ctx, &paths)).await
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

/// A commit message suggested for what is staged. In a partial clone this and the other
/// suggestions fail with [`git::NOT_DOWNLOADED`](crate::core::git::NOT_DOWNLOADED) and how many
/// versions of files are missing, unless `download` lets git fetch them.
#[tauri::command]
pub async fn suggest_message(
    services: State<'_, AppServices>,
    repo: String,
    download: Option<bool>,
) -> Result<commit_plan::Suggestion, String> {
    let ctx = services.repo(repo).downloading(download.unwrap_or(false));
    blocking(move || commit_plan::message_for_staged(&ctx)).await
}

/// What clicking Commit would do with the changes: commits, branches and messages.
#[tauri::command]
pub async fn commit_plan(
    services: State<'_, AppServices>,
    repo: String,
    options: commit_plan::Options,
    download: Option<bool>,
) -> Result<commit_plan::Plan, String> {
    let ctx = services.repo(repo).downloading(download.unwrap_or(false));
    blocking(move || commit_plan::propose(&ctx, &options)).await
}

/// Stage the first suggested commit from every change.
#[tauri::command]
pub async fn commit_plan_stage(
    services: State<'_, AppServices>,
    repo: String,
    download: Option<bool>,
) -> Result<(), String> {
    let ctx = services.repo(repo).downloading(download.unwrap_or(false));
    blocking(move || commit_plan::suggest_stage(&ctx)).await
}

/// The message suggested for some blocks and lines, for a commit edited by hand.
#[tauri::command]
pub async fn commit_plan_message(
    services: State<'_, AppServices>,
    repo: String,
    units: Vec<String>,
) -> Result<commit_plan::Suggestion, String> {
    let ctx = services.repo(repo);
    blocking(move || commit_plan::message_for(&ctx, &units)).await
}

/// Commit the reviewed plan as one undoable step.
#[tauri::command]
pub async fn commit_plan_apply<R: Runtime>(
    app: AppHandle<R>,
    services: State<'_, AppServices>,
    repo: String,
    commits: Vec<commit_plan::PlannedCommit>,
    lanes: Vec<commit_plan::LaneChoice>,
    merge_back: Option<bool>,
) -> Result<String, String> {
    let ctx = waited_for(app, &services.repo(repo));
    blocking(move || commit_plan::apply(&ctx, &commits, &lanes, merge_back.unwrap_or(false))).await
}

/// Where everything that is staged would go among the earlier commits of the branch.
#[tauri::command]
pub async fn absorb_plan(
    services: State<'_, AppServices>,
    repo: String,
    allow: absorb::Allow,
    download: Option<bool>,
) -> Result<absorb::Plan, String> {
    let ctx = services.repo(repo).downloading(download.unwrap_or(false));
    blocking(move || absorb::plan(&ctx, allow)).await
}

/// What absorbing these groups would rewrite, and the first commit that would conflict. No ref
/// moves.
#[tauri::command]
pub async fn absorb_check(
    services: State<'_, AppServices>,
    repo: String,
    head: String,
    groups: Vec<absorb::Group>,
    allow: absorb::Allow,
) -> Result<absorb::Check, String> {
    let ctx = services.repo(repo);
    blocking(move || absorb::check(&ctx, &head, &groups, allow)).await
}

/// Put the groups into their commits, as one undoable step.
#[tauri::command]
pub async fn absorb_apply(
    services: State<'_, AppServices>,
    repo: String,
    head: String,
    groups: Vec<absorb::Group>,
    allow: absorb::Allow,
) -> Result<String, String> {
    let ctx = services.repo(repo);
    blocking(move || absorb::apply(&ctx, &head, &groups, allow)).await
}

/// Branches for existing commits (oldest first), by evidence: for the resplit board and the
/// sidebar hint.
#[tauri::command]
pub async fn suggest_branches(
    services: State<'_, AppServices>,
    repo: String,
    commits: Vec<String>,
    download: Option<bool>,
) -> Result<Vec<commit_plan::BranchSuggestion>, String> {
    let ctx = services.repo(repo).downloading(download.unwrap_or(false));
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

#[cfg(test)]
mod tests {
    use super::*;
    use crate::commands::testing::{App, TestRepo, invoke};
    use serde_json::{Value, json};

    fn app() -> App {
        App::new(tauri::generate_handler![
            working_status,
            file_diff,
            file_sides,
            file_bytes,
            apply_lines,
            stage_files,
            unstage_files,
            commit_receipt,
            discard_preview,
            discard_changes,
            commit,
            suggest_message,
            commit_plan,
            commit_plan_stage,
            commit_plan_message,
            commit_plan_apply,
            absorb_plan,
            absorb_check,
            absorb_apply,
            suggest_branches,
            remove_lock,
        ])
    }

    #[test]
    fn the_frontend_absorbs_what_is_staged() {
        let r = TestRepo::new("changes-absorb");
        let (repo, app) = (r.path(), app());
        r.git(&["switch", "-q", "-c", "work"]);
        r.commit("b.txt", "two\n", "second");
        let third = r.commit("c.txt", "three\n", "third");
        r.write("b.txt", "too\n");
        r.git(&["add", "."]);
        let allow = json!({ "pushed": false, "merges": false, "authors": false });
        let plan = invoke(&app, "absorb_plan", json!({ "repo": repo, "allow": allow, "download": false })).unwrap();
        assert_eq!((&plan["branch"], &plan["head"], &plan["stopped"]), (&json!("work"), &json!(third), &Value::Null));
        assert_eq!((&plan["commits"][1]["subject"], &plan["targets"][0]), (&json!("second"), &plan["commits"][1]["hash"]));
        let groups = json!([{ "commit": plan["targets"][0], "units": [plan["units"][0]["id"]] }]);
        let args = json!({ "repo": repo, "head": third, "groups": groups, "allow": allow });
        let check = invoke(&app, "absorb_check", args.clone()).unwrap();
        assert_eq!((&check["conflict"], &check["receipt"]["ontoSubject"]), (&Value::Null, &json!("first")));
        let said = invoke(&app, "absorb_apply", args).unwrap();
        assert_eq!(said, json!("Absorbed 1 change into 1 commit."));
        assert_eq!(r.git(&["show", "HEAD~1:b.txt"]), "too");

        r.git(&["branch", "-q", "--set-upstream-to=main"]);
        r.git(&["update-ref", "refs/remotes/origin/work", "HEAD"]);
        r.write("b.txt", "2\n");
        r.git(&["add", "."]);
        let plan = invoke(&app, "absorb_plan", json!({ "repo": repo, "allow": allow, "download": false })).unwrap();
        assert_eq!((&plan["stopped"]["why"], &plan["stopped"]["at"]["subject"]), (&json!("pushed"), &json!("third")));
    }

    #[test]
    fn the_frontend_discards_what_it_previewed() {
        let r = TestRepo::new("changes-discard");
        let (repo, app) = (r.path(), app());
        r.write("a.txt", "changed\n");
        r.write("new.txt", "new\n");
        let preview = invoke(&app, "discard_preview", json!({ "repo": repo, "paths": [] })).unwrap();
        assert_eq!(
            (&preview["tracked"][0]["path"], &preview["untracked"][0]["path"]),
            (&json!("a.txt"), &json!("new.txt"))
        );
        let stash = invoke(&app, "discard_changes", json!({ "repo": repo, "paths": ["a.txt", "new.txt"] })).unwrap();
        assert_eq!(stash["message"], json!("Discarded a.txt and 1 more"));
        assert_eq!(r.git(&["status", "--porcelain"]), "");
    }

    #[test]
    fn the_frontend_stages_and_commits() {
        let r = TestRepo::new("changes-stage");
        let (repo, app) = (r.path(), app());
        r.write("a.txt", "one\ntwo\nthree\n");
        let status = || invoke(&app, "working_status", json!({ "repo": repo })).unwrap()["value"].take();
        let staged = || r.git(&["show", ":a.txt"]);
        assert_eq!(
            (&status()[0]["path"], &status()[0]["staged"]),
            (&json!("a.txt"), &json!("none"))
        );

        // One line of two, by the hunk and line the diff names.
        let args = json!({ "repo": repo, "path": "a.txt", "untracked": false });
        let diff = invoke(&app, "file_diff", args).unwrap();
        let hunk = &diff["unstaged"]["hunks"][0];
        let line = hunk["lines"]
            .as_array()
            .unwrap()
            .iter()
            .position(|l| l["text"] == json!("two"))
            .unwrap_or_else(|| panic!("{diff}"));
        let args = json!({
            "repo": repo, "path": "a.txt", "untracked": false, "section": "unstaged",
            "selections": [{ "hunk": 0, "id": hunk["id"], "lines": [line] }],
        });
        invoke(&app, "apply_lines", args).unwrap();
        assert_eq!(staged(), "one\ntwo");
        assert_eq!(status()[0]["staged"], json!("partial"));

        let files = json!({ "repo": repo, "paths": ["a.txt"] });
        invoke(&app, "unstage_files", files.clone()).unwrap();
        assert_eq!(staged(), "one");
        invoke(&app, "stage_files", files).unwrap();
        assert_eq!(staged(), "one\ntwo\nthree");
        let message = invoke(&app, "suggest_message", json!({ "repo": repo })).unwrap();
        assert!(!message["summary"].as_str().unwrap().is_empty());
        let receipt = invoke(&app, "commit_receipt", json!({ "repo": repo })).unwrap();
        assert_eq!(receipt["large"], json!([]), "{receipt}");
        let args = json!({ "repo": repo, "message": "More lines" });
        assert_eq!(
            invoke(&app, "commit", args),
            Ok(json!(r.git(&["rev-parse", "HEAD"])))
        );
        assert_eq!(status(), json!([]));

        // Only a real lock file of this repository is removed.
        let args = json!({ "repo": repo, "lock": r.dir.join("a.txt").to_string_lossy() });
        let refused = invoke(&app, "remove_lock", args).unwrap_err();
        assert!(
            refused.to_string().contains("is not a lock file"),
            "{refused}"
        );
    }

    #[test]
    fn the_frontend_plans_and_applies_commits() {
        let r = TestRepo::new("changes-plan");
        let (repo, app) = (r.path(), app());
        r.write("a.txt", "one\ntwo\n");
        r.write("src/new.ts", "export function find() {\n  return 1;\n}\n");
        r.git(&["add", "-A"]);
        let at = json!({ "repo": repo });

        let args = json!({ "repo": repo, "options": { "noBranching": true, "oneCommit": true } });
        let plan = invoke(&app, "commit_plan", args).unwrap();
        let planned = &plan["commits"][0];
        assert_eq!(plan["commits"].as_array().unwrap().len(), 1, "{plan}");
        let args = json!({ "repo": repo, "units": planned["units"] });
        let message = invoke(&app, "commit_plan_message", args).unwrap();
        assert!(!message["summary"].as_str().unwrap().is_empty());
        let args = json!({
            "repo": repo,
            "commits": [{ "message": "Both", "units": planned["units"], "lane": 0 }],
            "lanes": plan["lanes"],
            "mergeBack": false,
        });
        invoke(&app, "commit_plan_apply", args).unwrap();
        assert_eq!(r.git(&["log", "-1", "--format=%s"]), "Both");
        assert_eq!(r.git(&["status", "--porcelain"]), "");

        r.write("a.txt", "one\ntwo\nthree\n");
        invoke(&app, "commit_plan_stage", at).unwrap();
        assert_eq!(r.git(&["diff", "--cached", "--name-only"]), "a.txt");
        let args = json!({ "repo": repo, "commits": [r.git(&["rev-parse", "HEAD"])] });
        let groups = invoke(&app, "suggest_branches", args).unwrap();
        assert!(matches!(groups, Value::Array(_)), "{groups}");
    }
}
