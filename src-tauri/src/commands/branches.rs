//! Commands of the branches group (`src/gateway/branches.ts`): the branch list, creating, renaming, deleting and nesting branches, and Clean up.

use tauri::State;

use crate::core::saved::Answer;
use crate::services::AppServices;
use crate::blocking;
use crate::core::repo_state;
use crate::services::branches;
use crate::services::branches::{branching, cleanup, names, nesting};
use crate::services::rewrite::{commits, merge};

/// Local and remote branches, the default branch and the checked-out branch, for the sidebar. `since`
/// says which saved answer will do (see [`crate::core::saved`]).
#[tauri::command]
pub async fn list_branches(
    services: State<'_, AppServices>,
    repo: String,
    since: Option<u64>,
) -> Result<Answer<branches::BranchInfo>, String> {
    let ctx = services.repo(repo);
    blocking(move || branches::BRANCHES.answer(&ctx, since)).await
}

/// Branches that Clean up proposes to delete: merged, gone upstream, or stale for
/// `stale_days`.
#[tauri::command]
pub async fn cleanup_candidates(
    services: State<'_, AppServices>,
    repo: String,
    stale_days: Option<i64>,
) -> Result<cleanup::Candidates, String> {
    let ctx = services.repo(repo);
    blocking(move || cleanup::candidates(&ctx, stale_days.unwrap_or(90), repo_state::now())).await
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
        Ok(names::free(
            &ctx,
            &branching::name_for(&ctx, &subject),
            &[],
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
    blocking(move || Ok(branches::groups(&ctx, &branches))).await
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
    blocking(move || Ok(names::problem(&ctx, &name, except.as_deref())))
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
    blocking(move || branches::create(&ctx, &name, &start, switch, parent.as_deref())).await
}

/// The same for new branches that are made together: a name also cannot clash with one before it.
#[tauri::command]
pub async fn branch_name_problems(
    services: State<'_, AppServices>,
    repo: String,
    names: Vec<String>,
) -> Result<Vec<Option<String>>, String> {
    let ctx = services.repo(repo);
    blocking(move || {
        let names: Vec<&str> = names.iter().map(String::as_str).collect();
        Ok(names::problems(&ctx, &names))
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

#[cfg(test)]
mod tests {
    use super::*;
    use crate::commands::testing::{App, TestRepo, invoke};
    use serde_json::json;

    #[test]
    fn the_frontend_reaches_the_branches_service() {
        let r = TestRepo::new("branches").with_origin();
        let repo = r.path();
        let app = App::new(tauri::generate_handler![
            list_branches,
            cleanup_candidates,
            delete_branches,
            restore_branch,
            branch_name_for,
            branch_name_preview,
            branch_groups,
            branch_name_problem,
            branch_name_problems,
            create_branch,
            set_branch_parent,
            set_branch_off,
            rename_branch,
            delete_branch,
            switch_branch,
        ]);
        let list = || invoke(&app, "list_branches", json!({ "repo": repo })).unwrap()["value"].take();

        let create = |name: &str, parent: Option<&str>| {
            let args = json!({ "repo": repo, "name": name, "start": "main", "switch": false, "parent": parent });
            invoke(&app, "create_branch", args)
        };
        create("epic", None).unwrap();
        create("epic-a", Some("epic")).unwrap();
        assert_eq!(list()["parents"]["epic-a"], json!("epic"));
        // The branch is made even when it cannot go under the parent asked for.
        let msg = create("lost", Some("no-such-branch")).unwrap();
        assert!(
            msg.to_string()
                .contains("could not be put under no-such-branch"),
            "{msg}"
        );

        let args = json!({ "repo": repo, "branch": "epic-a", "parent": null });
        invoke(&app, "set_branch_parent", args).unwrap();
        assert_eq!(list()["parents"], json!({}));
        let args = json!({ "repo": repo, "branch": "epic", "on": false });
        invoke(&app, "set_branch_off", args).unwrap();
        let off = list()["branchOff"].clone();
        assert!(!off.as_array().unwrap().contains(&json!("epic")), "{off}");

        // `old` and `new`, as the frontend spells them.
        let args = json!({ "repo": repo, "old": "epic-a", "new": "epic-b" });
        invoke(&app, "rename_branch", args).unwrap();
        let problem = |name: &str, except: Option<&str>| {
            let args = json!({ "repo": repo, "name": name, "except": except });
            invoke(&app, "branch_name_problem", args).unwrap()
        };
        assert!(problem("epic-b", None).is_string());
        assert!(problem("epic-b", Some("epic-b")).is_null());
        assert!(problem("free", None).is_null());
        let args = json!({ "repo": repo, "names": ["epic-b", "free", "free/too"] });
        let problems = invoke(&app, "branch_name_problems", args).unwrap();
        assert!(problems[0].is_string() && problems[1].is_null() && problems[2].is_string(), "{problems}");

        invoke(
            &app,
            "switch_branch",
            json!({ "repo": repo, "branch": "epic-b" }),
        )
        .unwrap();
        assert_eq!(list()["head"], json!("epic-b"));
        invoke(
            &app,
            "switch_branch",
            json!({ "repo": repo, "branch": "main" }),
        )
        .unwrap();

        let args = json!({ "repo": repo, "subject": "Fix the search box" });
        let name = invoke(&app, "branch_name_for", args).unwrap();
        assert!(name.as_str().unwrap().ends_with("/search-box"), "{name}");
        let args =
            json!({ "pattern": "lea/{name}", "words": 2, "subjects": ["Fix the search box"] });
        assert_eq!(
            invoke(&app, "branch_name_preview", args),
            Ok(json!(["lea/search-box"]))
        );
        let args = json!({ "repo": repo, "branches": ["epic", "main"] });
        assert_eq!(invoke(&app, "branch_groups", args), Ok(json!([])));

        // Clean up: everything here is merged.
        let args = json!({ "repo": repo, "staleDays": 90 });
        let found = invoke(&app, "cleanup_candidates", args).unwrap();
        let lost = found["candidates"]
            .as_array()
            .unwrap()
            .iter()
            .find(|c| c["name"] == json!("lost"))
            .unwrap_or_else(|| panic!("{found}"));
        let args = json!({ "repo": repo, "targets": [lost["target"]] });
        let gone = invoke(&app, "delete_branches", args).unwrap();
        assert_eq!(gone[0]["ok"], json!(true), "{gone}");
        assert!(!r.git(&["branch"]).contains("lost"));
        let args = json!({ "repo": repo, "target": lost["target"] });
        invoke(&app, "restore_branch", args).unwrap();
        invoke(
            &app,
            "delete_branch",
            json!({ "repo": repo, "name": "lost" }),
        )
        .unwrap();
        assert!(!r.git(&["branch"]).contains("lost"));
    }
}
