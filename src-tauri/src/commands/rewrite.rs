//! Commands of the rewrite group (`src/gateway/rewrite.ts`): operations that rewrite or move commits, and the one in progress.

use tauri::{AppHandle, Runtime, State};

use crate::core::saved::Answer;
use crate::services::AppServices;
use crate::blocking;
use super::waited_for;
use crate::services::rewrite::radar::Radar;
use crate::services::rewrite::{commits, merge, patches, precheck, radar, receipt, recordings, redate, reshape, resplit, restore_version};

/// The commits of the checked-out branch for the Reshape (interactive rebase) board: since the
/// commit `from`, else its own, and `earlier` more before them.
#[tauri::command]
pub async fn reshape_load(
    services: State<'_, AppServices>,
    repo: String,
    from: Option<String>,
    earlier: Option<usize>,
) -> Result<reshape::Plan, String> {
    let ctx = services.repo(repo);
    blocking(move || reshape::load_plan(&ctx, from.as_deref(), earlier.unwrap_or(0))).await
}

/// Rewrite the branch as the Reshape board says: reorder, squash, reword or drop commits.
#[tauri::command]
pub async fn reshape_apply<R: Runtime>(
    app: AppHandle<R>,
    services: State<'_, AppServices>,
    repo: String,
    branch: String,
    base: String,
    steps: Vec<reshape::Step>,
    label: String,
) -> Result<reshape::OperationState, String> {
    let ctx = waited_for(app, &services.repo(repo));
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

/// What the Reshape board's steps would rewrite, and what keeps the old commits. Nothing is
/// changed.
#[tauri::command]
pub async fn reshape_receipt(
    services: State<'_, AppServices>,
    repo: String,
    base: String,
    steps: Vec<reshape::Step>,
) -> Result<receipt::Receipt, String> {
    let ctx = services.repo(repo);
    blocking(move || receipt::reshape(&ctx, &base, &steps)).await
}

/// The newest operation's old and new commits, paired, with what changed in each patch.
#[tauri::command]
pub async fn patch_changes(
    services: State<'_, AppServices>,
    repo: String,
) -> Result<patches::PatchChanges, String> {
    let ctx = services.repo(repo);
    blocking(move || patches::changes(&ctx)).await
}

/// The rebase, merge, cherry-pick or revert in progress, if any, for the operation bar. `since`
/// says which saved answer will do (see [`crate::core::saved`]).
#[tauri::command]
pub async fn operation_state(
    services: State<'_, AppServices>,
    repo: String,
    since: Option<u64>,
) -> Result<Answer<reshape::OperationState>, String> {
    let ctx = services.repo(repo);
    blocking(move || reshape::OPERATION.answer(&ctx, since)).await
}

/// Continue the operation in progress after conflicts were resolved.
#[tauri::command]
pub async fn operation_continue<R: Runtime>(
    app: AppHandle<R>,
    services: State<'_, AppServices>,
    repo: String,
) -> Result<reshape::OperationState, String> {
    let ctx = waited_for(app, &services.repo(repo));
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

/// Bring one conflict of the step in progress back that was resolved from a recording, and forget
/// that recording.
#[tauri::command]
pub async fn undo_recorded(
    services: State<'_, AppServices>,
    repo: String,
    path: String,
) -> Result<reshape::OperationState, String> {
    let ctx = services.repo(repo);
    blocking(move || recordings::undo(&ctx, &path)).await
}

/// The recorded conflict resolutions, newest first.
#[tauri::command]
pub async fn list_recordings(
    services: State<'_, AppServices>,
    repo: String,
) -> Result<Vec<recordings::Recording>, String> {
    let ctx = services.repo(repo);
    blocking(move || recordings::list(&ctx)).await
}

/// Delete recorded conflict resolutions.
#[tauri::command]
pub async fn forget_recordings(
    services: State<'_, AppServices>,
    repo: String,
    ids: Vec<String>,
) -> Result<(), String> {
    let ctx = services.repo(repo);
    blocking(move || recordings::forget(&ctx, &ids)).await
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

/// Copy a commit onto `target`; may stop for conflicts when `target` is checked out. With
/// `same_change` the copy keeps the change ID.
#[tauri::command]
pub async fn copy_commit(
    services: State<'_, AppServices>,
    repo: String,
    hash: String,
    target: String,
    same_change: Option<bool>,
) -> Result<reshape::OperationState, String> {
    let ctx = services.repo(repo);
    blocking(move || commits::copy_commit(&ctx, &hash, &target, same_change.unwrap_or(false))).await
}

/// What bringing `version` of the change that is `now` back would do: all of it, or only
/// `files`. Nothing is changed.
#[tauri::command]
pub async fn check_restore_version(
    services: State<'_, AppServices>,
    repo: String,
    now: String,
    version: String,
    files: Vec<String>,
) -> Result<restore_version::Outlook, String> {
    let ctx = services.repo(repo);
    blocking(move || {
        restore_version::check(&ctx, &restore_version::Wanted { now: &now, version: &version, files: &files })
    })
    .await
}

/// Bring `version` back in place of `now`; `pushed_too` allows rewriting commits a remote has.
#[tauri::command]
pub async fn restore_version(
    services: State<'_, AppServices>,
    repo: String,
    now: String,
    version: String,
    files: Vec<String>,
    pushed_too: bool,
) -> Result<String, String> {
    let ctx = services.repo(repo);
    blocking(move || {
        let want = restore_version::Wanted { now: &now, version: &version, files: &files };
        restore_version::restore(&ctx, &want, pushed_too)
    })
    .await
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
pub async fn resplit_create<R: Runtime>(
    app: AppHandle<R>,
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
    let ctx = waited_for(app, &services.repo(repo));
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

/// Where the checked-out branch would conflict with other branches that change the same files.
/// Nothing is changed.
#[tauri::command]
pub async fn conflict_radar(services: State<'_, AppServices>, repo: String) -> Result<Radar, String> {
    let ctx = services.repo(repo);
    blocking(move || radar::scan(&ctx)).await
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

#[cfg(test)]
mod tests {
    use super::*;
    use crate::commands::testing::{App, TestRepo, invoke};
    use serde_json::{Value, json};

    fn app() -> App {
        App::new(tauri::generate_handler![
            reshape_load,
            reshape_apply,
            check_reshape,
            reshape_receipt,
            patch_changes,
            operation_state,
            operation_continue,
            operation_abort,
            undo_recorded,
            list_recordings,
            forget_recordings,
            commit_context,
            move_commit,
            copy_commit,
            check_restore_version,
            restore_version,
            check_commit_targets,
            revert_commit,
            check_revert,
            reset_to,
            checkout_commit,
            redate_load,
            redate_apply,
            resplit_load,
            resplit_preview,
            resplit_create,
            merge_preview,
            conflict_radar,
            merge_branch,
        ])
    }

    #[test]
    fn the_frontend_sees_undoes_and_deletes_recorded_resolutions() {
        let r = TestRepo::new("rewrite-recordings");
        r.git(&["switch", "-q", "-c", "side"]);
        r.commit("a.txt", "side\n", "side");
        r.git(&["switch", "-q", "main"]);
        r.commit("a.txt", "main\n", "main");
        let (repo, app) = (r.path(), app());
        let merge = json!({ "repo": repo, "source": "side", "target": "main", "message": "Merge side" });
        let state = invoke(&app, "merge_branch", merge.clone()).unwrap();
        assert_eq!((&state["conflicted"], &state["recorded"]), (&json!(["a.txt"]), &json!([])));
        r.write("a.txt", "both\n");
        r.git(&["add", "."]);
        invoke(&app, "operation_continue", json!({ "repo": repo })).unwrap();
        r.git(&["reset", "-q", "--hard", "HEAD~1"]);

        let state = invoke(&app, "merge_branch", merge).unwrap();
        assert_eq!((&state["recorded"][0]["path"], &state["recorded"][0]["edited"]), (&json!("a.txt"), &json!(false)));
        assert!(state["recorded"][0]["recorded"].as_i64().unwrap() > 0);
        let list = invoke(&app, "list_recordings", json!({ "repo": repo })).unwrap();
        assert_eq!((&list[0]["path"], &list[0]["more"]), (&json!("a.txt"), &json!(0)));
        let state = invoke(&app, "undo_recorded", json!({ "repo": repo, "path": "a.txt" })).unwrap();
        assert_eq!((&state["conflicted"], &state["recorded"]), (&json!(["a.txt"]), &json!([])));
        invoke(&app, "forget_recordings", json!({ "repo": repo, "ids": [list[0]["id"]] })).unwrap();
        assert_eq!(invoke(&app, "list_recordings", json!({ "repo": repo })).unwrap(), json!([]));
    }

    #[test]
    fn the_frontend_reaches_single_commit_actions() {
        let r = TestRepo::new("rewrite-commits");
        r.git(&["branch", "other"]);
        r.git(&["switch", "-q", "-c", "work"]);
        let second = r.commit("b.txt", "two\n", "second");
        let third = r.commit("c.txt", "three\n", "third");
        let (repo, app) = (r.path(), app());
        let subjects = |rev: &str| r.git(&["log", "--format=%s", rev]);

        let at = json!({ "repo": repo, "hash": third });
        let about = invoke(&app, "commit_context", at.clone()).unwrap();
        assert_eq!(about["isHead"], json!(true), "{about}");
        let args = json!({ "repo": repo, "hash": third, "targets": ["other"], "moving": true });
        let check = invoke(&app, "check_commit_targets", args).unwrap();
        assert_eq!(check["targets"][0]["files"], json!([]), "{check}");
        let args = json!({ "repo": repo, "hash": third, "target": "other" });
        invoke(&app, "move_commit", args).unwrap();
        assert_eq!(
            (subjects("work"), subjects("other")),
            ("second\nfirst".into(), "third\nfirst".into())
        );
        let args = json!({ "repo": repo, "hash": second, "target": "other", "sameChange": true });
        let state = invoke(&app, "copy_commit", args).unwrap();
        assert_eq!(state["kind"], json!("none"));
        assert_eq!(subjects("other"), "second\nthird\nfirst");

        let at = json!({ "repo": repo, "hash": second });
        assert_eq!(invoke(&app, "check_revert", at.clone()), Ok(json!([])));
        invoke(&app, "revert_commit", at.clone()).unwrap();
        assert!(!r.dir.join("b.txt").exists());
        invoke(
            &app,
            "reset_to",
            json!({ "repo": repo, "hash": second, "mode": "hard" }),
        )
        .unwrap();
        assert!(r.dir.join("b.txt").exists());
        invoke(&app, "checkout_commit", at).unwrap();
        assert_eq!(r.git(&["branch", "--show-current"]), "");
    }

    #[test]
    fn the_frontend_reaches_bringing_a_version_back() {
        let r = TestRepo::new("rewrite-version");
        r.git(&["switch", "-q", "-c", "work"]);
        let first = r.commit("b.txt", "one\n", "second");
        let (repo, app) = (r.path(), app());
        invoke(&app, "check_restore_version", json!({ "repo": repo, "now": first, "version": first, "files": [] })).unwrap();
        r.write("b.txt", "two\n");
        r.git(&["commit", "-q", "-a", "--amend", "-m", "second"]);
        let now = r.git(&["rev-parse", "HEAD"]);
        let want = json!({ "repo": repo, "now": now, "version": first, "files": ["b.txt"], "pushedToo": false });
        let outlook = invoke(&app, "check_restore_version", want.clone()).unwrap();
        assert_eq!(outlook, json!({ "branch": "work", "later": 0, "pushed": 0, "refusal": null }));
        invoke(&app, "restore_version", want).unwrap();
        assert_eq!(r.git(&["show", "HEAD:b.txt"]), "one");
    }

    #[test]
    fn the_frontend_reaches_whole_branch_actions() {
        let r = TestRepo::new("rewrite-branch");
        let base = r.git(&["rev-parse", "HEAD"]);
        r.git(&["switch", "-q", "-c", "work"]);
        r.commit("b.txt", "two\n", "second");
        r.commit("c.txt", "three\n", "third");
        let (repo, app) = (r.path(), app());
        let hashes = || -> Vec<String> {
            let log = r.git(&["log", "--reverse", "--format=%H", "main..work"]);
            log.lines().map(String::from).collect()
        };

        let plan = invoke(&app, "reshape_load", json!({ "repo": repo, "from": hashes()[0] })).unwrap();
        assert_eq!(plan["base"], json!(base));
        assert_eq!(plan["commits"].as_array().unwrap().len(), 2, "{plan}");
        let steps: Vec<Value> = hashes()
            .iter()
            .rev()
            .map(|h| json!({ "hash": h, "action": "pick", "message": null }))
            .collect();
        let args = json!({ "repo": repo, "base": base, "steps": steps });
        assert_eq!(invoke(&app, "check_reshape", args.clone()), Ok(Value::Null));
        let receipt = invoke(&app, "reshape_receipt", args).unwrap();
        assert_eq!(receipt["commits"][0]["fate"], json!("rewritten"), "{receipt}");
        let args = json!({ "repo": repo, "branch": "work", "base": base, "steps": steps, "label": "Reorder" });
        let state = invoke(&app, "reshape_apply", args).unwrap();
        assert_eq!(
            (&state["kind"], &state["undo"]),
            (&json!("none"), &json!("Reorder"))
        );
        assert_eq!(r.git(&["log", "--format=%s", "-2"]), "second\nthird");
        let changes = invoke(&app, "patch_changes", json!({ "repo": repo })).unwrap();
        assert_eq!(changes["label"], json!("Reorder"), "{changes}");
        assert_eq!(changes["pairs"][0]["change"], json!("same"), "{changes}");

        let at = json!({ "repo": repo, "branch": "work" });
        let dates = invoke(&app, "redate_load", at).unwrap();
        assert_eq!(dates["commits"].as_array().unwrap().len(), 3, "{dates}");
        let made: i64 = r.git(&["log", "-1", "--format=%ct"]).parse().unwrap();
        let new = json!([{ "hash": hashes()[1], "time": made, "offset": 60 }]);
        invoke(
            &app,
            "redate_apply",
            json!({ "repo": repo, "branch": "work", "dates": new }),
        )
        .unwrap();
        assert_eq!(
            r.git(&["log", "-1", "--date=raw", "--format=%ad"]),
            format!("{made} +0100")
        );

        let args = json!({ "repo": repo, "branch": "work", "base": null });
        let source = invoke(&app, "resplit_load", args).unwrap();
        let groups = json!([{ "name": "feat/two", "commits": [hashes()[1]] }]);
        let args = json!({ "repo": repo, "branch": "work", "baseRef": source["baseRef"], "groups": groups });
        let preview = invoke(&app, "resplit_preview", args).unwrap();
        assert_eq!(
            (&preview[0]["problem"], &preview[0]["conflict"]),
            (&Value::Null, &Value::Null)
        );
        let args = json!({
            "repo": repo, "branch": "work", "baseRef": source["baseRef"], "base": source["base"],
            "groups": groups, "deleteSource": false, "mergeInto": null, "moveOff": false, "intoChildren": false,
        });
        invoke(&app, "resplit_create", args).unwrap();
        assert_eq!(r.git(&["log", "--format=%s", "feat/two"]), "second\nfirst");
    }

    #[test]
    fn the_frontend_merges_and_leaves_a_conflict() {
        let r = TestRepo::new("rewrite-merge");
        r.git(&["switch", "-q", "-c", "side"]);
        r.commit("a.txt", "side\n", "side");
        r.git(&["switch", "-q", "main"]);
        r.commit("a.txt", "main\n", "main");
        let (repo, app) = (r.path(), app());

        let args = json!({ "repo": repo, "source": "side", "target": "main" });
        let preview = invoke(&app, "merge_preview", args).unwrap();
        assert_eq!(preview["conflicts"], json!(["a.txt"]), "{preview}");
        let radar = invoke(&app, "conflict_radar", json!({ "repo": repo })).unwrap();
        assert_eq!(radar["overlaps"][0]["conflicts"], json!(["a.txt"]), "{radar}");
        let merge =
            json!({ "repo": repo, "source": "side", "target": "main", "message": "Merge side" });
        let state = invoke(&app, "merge_branch", merge.clone()).unwrap();
        assert_eq!(state["kind"], json!("merge"), "{state}");
        let at = json!({ "repo": repo });
        assert_eq!(
            invoke(&app, "operation_state", at.clone()).unwrap()["value"]["conflicted"],
            json!(["a.txt"])
        );
        let state = invoke(&app, "operation_abort", at.clone()).unwrap();
        assert_eq!(state["kind"], json!("none"));

        invoke(&app, "merge_branch", merge).unwrap();
        r.write("a.txt", "both\n");
        r.git(&["add", "a.txt"]);
        let state = invoke(&app, "operation_continue", at).unwrap();
        assert_eq!(state["kind"], json!("none"), "{state}");
        assert_eq!(r.git(&["log", "-1", "--format=%s"]), "Merge side");
    }
}
