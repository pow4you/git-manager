//! Commands of the history group (`src/gateway/history.ts`): the graph, searching it and commit details.

use tauri::State;

use crate::core::saved::Answer;
use crate::services::AppServices;
use crate::blocking;
use crate::services::changes::{self, bounded};
use crate::services::history::{find, graph, marks, versions};

/// A page of the history graph: rows laid out in lanes, with `folded` merges collapsed and
/// stashes as rows when asked. `have_key` and `have_rows` name the rows the frontend holds, so
/// only rows after them are sent while they still hold; `want` is the row count wanted in all,
/// and `until` loads on until one of those commits is a row. `hidden` branches (full ref names) are
/// left out; `only` shows this branch, what it was made from and the default branch; `worktrees`
/// with changes get a row each. `since` says which saved answer will do (see [`crate::core::saved`]). See [`graph::answer`].
#[tauri::command]
#[allow(clippy::too_many_arguments)]
pub async fn load_graph(
    services: State<'_, AppServices>,
    repo: String,
    want: Option<usize>,
    have_key: Option<String>,
    have_rows: Option<usize>,
    until: Option<Vec<String>>,
    folded: Option<Vec<String>>,
    stashes: Option<bool>,
    hidden: Option<Vec<String>>,
    only: Option<bool>,
    worktrees: Option<Vec<graph::WorktreeRow>>,
    since: Option<u64>,
) -> Result<Answer<graph::Page>, String> {
    let ctx = services.repo(repo);
    blocking(move || {
        graph::answer(
            &ctx,
            &graph::Request {
                have: have_key.zip(have_rows),
                want: want.unwrap_or(graph::PAGE),
                until: until.unwrap_or_default(),
            },
            &graph::Options {
                folded: folded.unwrap_or_default().into_iter().collect(),
                stashes: stashes.unwrap_or(false),
                hidden: hidden.unwrap_or_default().into_iter().collect(),
                only: only.unwrap_or(false),
                worktrees: worktrees.unwrap_or_default(),
            },
            since,
        )
    })
    .await
}

/// What "Only this branch" says about its commits: not pushed, landed, rewritten. See
/// [`marks::marks`].
#[tauri::command]
pub async fn graph_marks(
    services: State<'_, AppServices>,
    repo: String,
) -> Result<marks::Marks, String> {
    let ctx = services.repo(repo);
    blocking(move || Ok(marks::marks(&ctx))).await
}

/// The change a commit is a version of.
#[tauri::command]
pub async fn change_of(services: State<'_, AppServices>, repo: String, hash: String) -> Result<versions::ChangeId, String> {
    let ctx = services.repo(repo);
    blocking(move || versions::change_of(&ctx, &hash)).await
}

/// Every version of the change a commit belongs to, newest first.
#[tauri::command]
pub async fn change_history(
    services: State<'_, AppServices>,
    repo: String,
    hash: String,
) -> Result<versions::History, String> {
    let ctx = services.repo(repo);
    blocking(move || versions::history(&ctx, &hash)).await
}

/// What is different between two versions of a change.
#[tauri::command]
pub async fn version_difference(
    services: State<'_, AppServices>,
    repo: String,
    old: String,
    new: String,
) -> Result<versions::Shown, String> {
    let ctx = services.repo(repo);
    blocking(move || versions::difference(&ctx, &old, &new)).await
}

/// What one version of a change changes, as a patch.
#[tauri::command]
pub async fn version_patch(
    services: State<'_, AppServices>,
    repo: String,
    hash: String,
) -> Result<versions::Shown, String> {
    let ctx = services.repo(repo);
    blocking(move || versions::patch(&ctx, &hash)).await
}

/// Commits that are one of several versions of a change that went different ways.
#[tauri::command]
pub async fn diverged_changes(services: State<'_, AppServices>, repo: String) -> Result<Vec<String>, String> {
    let ctx = services.repo(repo);
    blocking(move || versions::diverged(&ctx)).await
}

/// Commits of the graph that match a search, optionally also by their diffs; `hidden` and `only`
/// as in [`load_graph`]. See [`find::graph_search`].
#[tauri::command]
pub async fn graph_search(
    services: State<'_, AppServices>,
    repo: String,
    query: String,
    diffs: bool,
    limit: Option<usize>,
    hidden: Option<Vec<String>>,
    only: Option<bool>,
) -> Result<find::GraphSearch, String> {
    let ctx = services.repo(repo);
    blocking(move || {
        let from = graph::shown_from(
            &ctx,
            &graph::Options {
                hidden: hidden.unwrap_or_default().into_iter().collect(),
                only: only.unwrap_or(false),
                ..Default::default()
            },
        );
        Ok(find::graph_search(
            &ctx,
            &query,
            diffs,
            limit.unwrap_or(5000),
            from.as_deref(),
        ))
    })
    .await
}

/// Commits whose message or author contains `query`, newest first (the search box). See
/// [`find::search_commits`].
#[tauri::command]
pub async fn search_commits(
    services: State<'_, AppServices>,
    repo: String,
    query: String,
    limit: Option<usize>,
) -> Result<Vec<find::CommitHit>, String> {
    let ctx = services.repo(repo);
    blocking(move || Ok(find::search_commits(&ctx, &query, limit.unwrap_or(50)))).await
}

/// Files tracked in the index, as repository-relative paths with forward slashes.
#[tauri::command]
pub async fn list_files(
    services: State<'_, AppServices>,
    repo: String,
) -> Result<Vec<String>, String> {
    let ctx = services.repo(repo);
    blocking(move || find::list_files(&ctx)).await
}

/// Everything the commit panel shows for one commit: message, author, parents and changed
/// files. In a partial clone it says how many versions of files are missing; `download` fetches
/// them first, in one go.
#[tauri::command]
pub async fn commit_detail(
    services: State<'_, AppServices>,
    repo: String,
    hash: String,
    download: Option<bool>,
) -> Result<graph::CommitDetail, String> {
    let ctx = services.repo(repo).downloading(download.unwrap_or(false));
    blocking(move || graph::detail(&ctx, &hash)).await
}

/// The diff of one file in a commit, against its parent (the first parent for merges). In a
/// partial clone it fails with [`git::NOT_DOWNLOADED`] when the contents are missing, unless
/// `download` lets git fetch them. Only the first `lines` lines come back, and how many are left.
#[tauri::command]
pub async fn commit_file_diff(
    services: State<'_, AppServices>,
    repo: String,
    hash: String,
    path: String,
    old_path: Option<String>,
    download: Option<bool>,
    lines: Option<usize>,
) -> Result<changes::CommitFileDiff, String> {
    let ctx = services
        .repo(repo)
        .downloading(download.unwrap_or(false));
    blocking(move || {
        bounded::commit_file_diff(&ctx, &hash, &path, old_path.as_deref(), lines)
    })
    .await
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::commands::testing::{App, TestRepo, invoke};
    use serde_json::json;

    #[test]
    fn the_frontend_reaches_the_history_service() {
        let r = TestRepo::new("history");
        let first = r.git(&["rev-parse", "HEAD"]);
        let second = r.commit("a.txt", "one\ntwo\n", "Add a second line");
        let repo = r.path();
        let app = App::new(tauri::generate_handler![
            load_graph,
            graph_search,
            search_commits,
            list_files,
            commit_detail,
            commit_file_diff,
            change_of,
            change_history,
            version_difference,
            version_patch,
            diverged_changes,
        ]);

        let page = invoke(&app, "load_graph", json!({ "repo": repo })).unwrap();
        let page = &page["value"];
        let rows = page["rows"].as_array().unwrap();
        assert_eq!(rows.len(), 2, "{page}");
        assert_eq!(rows[0]["hash"], json!(second));
        // The rows already held are not sent again: the walk is remembered between calls.
        let next = invoke(
            &app,
            "load_graph",
            json!({ "repo": repo, "want": 100, "haveKey": page["key"], "haveRows": 2 }),
        )
        .unwrap();
        let next = &next["value"];
        assert_eq!(next["from"], json!(2), "{next}");
        assert_eq!(next["rows"], json!([]));

        let found = invoke(
            &app,
            "graph_search",
            json!({ "repo": repo, "query": "second line", "diffs": false }),
        )
        .unwrap();
        assert!(found.to_string().contains(&second), "{found}");
        let hits = invoke(
            &app,
            "search_commits",
            json!({ "repo": repo, "query": "first" }),
        );
        assert!(hits.unwrap().to_string().contains(&first));
        assert_eq!(
            invoke(&app, "list_files", json!({ "repo": repo })),
            Ok(json!(["a.txt"]))
        );

        let detail = invoke(
            &app,
            "commit_detail",
            json!({ "repo": repo, "hash": second }),
        )
        .unwrap();
        assert_eq!(detail["files"][0]["path"], json!("a.txt"), "{detail}");
        let diff = invoke(
            &app,
            "commit_file_diff",
            json!({ "repo": repo, "hash": second, "path": "a.txt", "oldPath": null }),
        )
        .unwrap();
        assert!(diff.to_string().contains("two"), "{diff}");

        let fresh = invoke(&app, "change_of", json!({ "repo": repo, "hash": second })).unwrap();
        assert_eq!(fresh["versions"], json!(1), "{fresh}");
        r.git(&["commit", "-q", "--amend", "-m", "second, said better"]);
        let amended = r.git(&["rev-parse", "HEAD"]);
        let at = json!({ "repo": repo, "hash": amended });
        let change = invoke(&app, "change_of", at.clone()).unwrap();
        assert_eq!((&change["number"], &change["versions"]), (&json!(2), &json!(2)), "{change}");
        assert_eq!(change["id"], fresh["id"]);
        let history = invoke(&app, "change_history", at.clone()).unwrap();
        assert_eq!(history["id"], change["id"]);
        assert_eq!(history["versions"][0]["from"], json!(second), "{history}");
        assert_eq!(history["versions"][0]["messageChanged"], json!(true), "{history}");
        let between = json!({ "repo": repo, "old": second, "new": amended });
        let difference = invoke(&app, "version_difference", between).unwrap();
        assert!(difference["text"].as_str().unwrap().contains("said better"), "{difference}");
        let patch = invoke(&app, "version_patch", at).unwrap();
        assert!(patch["text"].as_str().unwrap().contains("+two"), "{patch}");
        assert_eq!(invoke(&app, "diverged_changes", json!({ "repo": repo })), Ok(json!([])));
    }
}
