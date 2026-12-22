//! Commands of the changes group (`src/gateway/changes.ts`): the working tree, staging, commits and Suggest split.

use std::path::PathBuf;

use tauri::State;

use crate::core::saved::Answer;
use crate::services::AppServices;
use crate::blocking;
use crate::core::repo_state;
use crate::services::changes::{self, bounded};
use crate::services::changes::discard::{self, DiscardPreview};
use crate::services::changes::engine as commit_plan;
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
            suggest_branches,
            remove_lock,
        ])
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
