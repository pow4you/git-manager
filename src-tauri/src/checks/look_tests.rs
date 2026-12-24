//! Looking at a repository again (backend rework, step 7): whatever changes it, the window is told
//! once which version of each part is the true one, and reading alone never sets off a look.

use std::sync::Arc;
use std::sync::atomic::Ordering;
use std::sync::mpsc::{Receiver, channel};
use std::time::{Duration, Instant};

use serde_json::{Value, json};

use super::opening_tests::Counted;
use crate::commands::testing::{App, TestRepo, invoke};
use crate::commands::{branches, changes, history, queue, rewrite, sync, tags, undo, worktrees};
use crate::core::repo_ctx::RepoCtx;
use crate::services::sync::look::{self, StateChanged};
use crate::services::sync::watch::RepoWatcher;

/// Longer than the watcher gathers changes for and a look takes.
const QUIET: Duration = Duration::from_millis(1500);

fn app() -> App {
    App::new(tauri::generate_handler![
        branches::list_branches,
        branches::branch_groups,
        branches::cleanup_candidates,
        branches::create_branch,
        changes::working_status,
        changes::file_diff,
        changes::stage_files,
        changes::commit,
        changes::commit_plan,
        changes::suggest_message,
        history::load_graph,
        history::search_commits,
        queue::queue_list,
        rewrite::operation_state,
        rewrite::reshape_load,
        rewrite::commit_context,
        sync::stash_list,
        sync::stash_save,
        sync::background_fetch,
        sync::watch_repo,
        sync::unwatch_repo,
        sync::look_again,
        sync::settled,
        tags::remote_tags,
        undo::archive_list,
        undo::undo_last,
        worktrees::list_worktrees,
    ])
}

fn version(of: &Value, domain: &str) -> u64 {
    of[domain]
        .as_u64()
        .unwrap_or_else(|| panic!("{domain}: {of}"))
}

/// The next event that says something new about `domain`, after `than`.
fn next(events: &Receiver<Value>, domain: &str, than: u64) -> Value {
    loop {
        let e = events
            .recv_timeout(Duration::from_secs(20))
            .unwrap_or_else(|_| panic!("the window is told about the {domain}"));
        if e["versions"][domain].as_u64().is_some_and(|v| v > than) {
            return e;
        }
    }
}

/// Wait until nothing is told any more.
fn quiet(events: &Receiver<Value>) {
    while events.recv_timeout(QUIET).is_ok() {}
}

#[test]
fn after_an_action_the_window_is_told_what_is_different() {
    let r = TestRepo::new("look-actions");
    let (repo, app) = (r.path(), app());
    let events = app.listen("state-changed");
    invoke(&app, "watch_repo", json!({ "repo": repo })).unwrap();
    let before = invoke(&app, "look_again", json!({ "repo": repo })).unwrap()["versions"].take();
    assert_eq!(before.as_object().unwrap().len(), 5);

    // A branch: the branches and the graph's labels, not the files or stashes.
    let args = json!({ "repo": repo, "name": "side", "start": "main", "switch": false });
    invoke(&app, "create_branch", args).unwrap();
    let told = next(&events, "branches", version(&before, "branches"));
    assert_eq!(told["repo"], json!(repo));
    let now = &told["versions"];
    assert!(version(now, "graph") > version(&before, "graph"));
    assert_eq!(version(now, "status"), version(&before, "status"));
    assert_eq!(version(now, "stashes"), version(&before, "stashes"));

    // What it was told about is there, without another look.
    let args = json!({ "repo": repo, "since": version(now, "branches") });
    let list = invoke(&app, "list_branches", args).unwrap();
    assert_eq!(list["version"], now["branches"]);
    assert_eq!(list["value"]["branches"].as_array().unwrap().len(), 2);
    invoke(&app, "unwatch_repo", json!({})).unwrap();
}

#[test]
fn the_window_can_wait_for_what_its_action_did() {
    let r = TestRepo::new("look-settled").with_origin();
    let (repo, app) = (r.path(), app());
    let at = json!({ "repo": repo });
    invoke(&app, "watch_repo", at.clone()).unwrap();
    // Asked before any look, as when nothing was opened.
    let settled = || invoke(&app, "settled", at.clone()).unwrap()["versions"].take();
    let mut last = settled();
    for i in 0..3 {
        r.write("a.txt", &format!("{i}\n"));
        let paths = json!({ "repo": repo, "paths": ["a.txt"] });
        invoke(&app, "stage_files", paths).unwrap();
        let args = json!({ "repo": repo, "message": format!("commit {i}") });
        invoke(&app, "commit", args).unwrap();
        let now = settled();
        assert!(version(&now, "graph") > version(&last, "graph"));
        let args = json!({ "repo": repo, "since": version(&now, "graph"), "stashes": true });
        let page = invoke(&app, "load_graph", args).unwrap();
        assert_eq!(page["value"]["rows"][0]["subject"], format!("commit {i}"));
        last = now;
    }
    // A ref that moved without the app or a watcher seeing it.
    invoke(&app, "unwatch_repo", json!({})).unwrap();
    settled();
    r.git(&["tag", "v1"]);
    let now = settled();
    assert!(version(&now, "branches") > version(&last, "branches"));
    assert_eq!(settled(), now);
}

#[test]
fn reading_never_sets_off_a_look() {
    let r = TestRepo::new("look-reads").with_origin();
    let (repo, app) = (r.path(), app());
    r.commit("b.txt", "two\n", "second");
    r.write("a.txt", "changed\n");
    r.write("c.txt", "staged\n");
    r.git(&["add", "c.txt"]);
    // The first fetch may add `origin/HEAD`, which is worth telling.
    r.git(&["fetch", "-q"]);
    let events = app.listen("state-changed");
    let at = json!({ "repo": repo });
    invoke(&app, "watch_repo", at.clone()).unwrap();
    invoke(&app, "look_again", at.clone()).unwrap();
    quiet(&events);

    let head = r.git(&["rev-parse", "HEAD"]);
    let options = json!({ "message": "" });
    let reads = [
        ("list_branches", json!({})),
        ("load_graph", json!({ "stashes": true })),
        ("working_status", json!({})),
        ("operation_state", json!({})),
        ("stash_list", json!({})),
        ("file_diff", json!({ "path": "a.txt", "untracked": false })),
        ("branch_groups", json!({ "branches": ["main"] })),
        ("archive_list", json!({ "keepDays": 30 })),
        ("remote_tags", json!({})),
        ("list_worktrees", json!({})),
        ("commit_plan", json!({ "options": options })),
        ("suggest_message", json!({})),
        ("cleanup_candidates", json!({ "staleDays": 30 })),
        ("commit_context", json!({ "hash": head })),
        ("reshape_load", json!({ "base": "HEAD~1" })),
        // Asks the remote, where nothing moved.
        ("background_fetch", json!({ "full": false })),
        ("queue_list", json!({})),
    ];
    // Twice: the system reports some of what the setup did late, during the first round.
    for (at, (cmd, mut args)) in reads.iter().chain(&reads).cloned().enumerate() {
        if at == reads.len() {
            quiet(&events);
        }
        args["repo"] = json!(repo);
        // The timeline notes the uncommitted changes meanwhile, under refs of its own.
        let list = || r.git(&["for-each-ref", "--exclude=refs/git-manager/timeline"]);
        let refs = list();
        if let Err(e) = invoke(&app, cmd, args) {
            panic!("{cmd}: {e}");
        }
        assert_eq!(list(), refs, "{cmd} moved a ref");
    }
    let told = events.recv_timeout(QUIET);
    assert!(told.is_err(), "a read set off a look: {told:?}");
    invoke(&app, "unwatch_repo", json!({})).unwrap();
}

/// Follow `ctx` without its files: the events of the app's own changes only.
fn follow(ctx: &RepoCtx) -> Receiver<StateChanged> {
    let (send, events) = channel();
    look::start(ctx, move |c| send.send(c).unwrap());
    let watcher = RepoWatcher::default();
    look::follow(&watcher, ctx).unwrap();
    watcher.stop();
    events
}

#[test]
fn only_the_open_repository_is_followed_in_all_its_worktrees() {
    let r = TestRepo::new("look-worktrees");
    let linked = r.root.join("linked");
    let path = linked.to_string_lossy();
    r.git(&["worktree", "add", "-q", "-b", "side", &path]);
    let other = TestRepo::new("look-other");
    let ctx = RepoCtx::open(&r.dir);
    let events = follow(&ctx);
    drop(ctx.at(&other.dir).write_lane());
    assert!(events.recv_timeout(QUIET).is_err(), "another repository");
    for worktree in [&r.dir, &linked] {
        drop(ctx.at(worktree).write_lane());
        let told = events.recv_timeout(Duration::from_secs(20)).unwrap();
        assert_eq!(told.repo, r.path());
        assert_eq!(told.looked.versions.len(), 5);
    }
    look::follow_none(&RepoWatcher::default(), &ctx);
    drop(ctx.write_lane());
    assert!(events.recv_timeout(QUIET).is_err(), "nothing is open");
}

#[test]
fn a_worktree_made_in_a_terminal_is_worth_a_look_at_everything() {
    let r = TestRepo::new("look-new-worktree");
    let (repo, app) = (r.path(), app());
    let events = app.listen("state-changed");
    invoke(&app, "watch_repo", json!({ "repo": repo })).unwrap();
    invoke(&app, "look_again", json!({ "repo": repo })).unwrap();
    quiet(&events);
    // No ref moves, but the list of worktrees is another one.
    let path = r.root.join("tree").to_string_lossy().into_owned();
    r.git(&["worktree", "add", "-q", "--detach", &path]);
    while next(&events, "status", 0)["versions"]["branches"].is_null() {}
    invoke(&app, "unwatch_repo", json!({})).unwrap();
}

#[test]
fn what_happens_during_a_look_is_told_once_after_it() {
    let r = TestRepo::new("look-once");
    let git = Arc::new(Counted::default());
    let ctx = RepoCtx::with_runner(&r.dir, git.clone());
    let events = follow(&ctx);
    let first = look::now(&ctx);
    let told = events.recv_timeout(Duration::from_secs(20)).unwrap();
    assert_eq!(told.looked, first);
    // The timeline notes where the repository starts, in the write lane.
    let end = std::time::Instant::now() + Duration::from_secs(20);
    let noted = || r.dir.join(".git/git-manager/timeline.json").exists() && ctx.try_write_lane().is_some();
    while !noted() {
        assert!(std::time::Instant::now() < end, "the first look is noted");
        std::thread::sleep(Duration::from_millis(5));
    }

    // Git hangs while the first look asks it, and five actions end meanwhile.
    git.stuck.store(true, Ordering::Relaxed);
    let before = git.calls.load(Ordering::Relaxed);
    drop(ctx.write_lane());
    while git.calls.load(Ordering::Relaxed) == before {
        std::thread::sleep(Duration::from_millis(5));
    }
    r.git(&["tag", "v1"]);
    for _ in 0..5 {
        // An action made of others is one.
        let _action = ctx.write_lane();
        drop(ctx.write_lane());
    }
    // A clean-up is none.
    drop(ctx.try_write_lane());
    assert!(events.try_recv().is_err());
    git.stuck.store(false, Ordering::Relaxed);
    let told = events.recv_timeout(Duration::from_secs(20)).unwrap();
    assert!(told.looked.versions["branches"] > first.versions["branches"]);
    assert_eq!(look::settled(&ctx), told.looked, "the same look");
    assert!(events.recv_timeout(QUIET).is_err(), "told once");
}

#[test]
fn when_git_cannot_say_the_window_is_told_to_ask() {
    let r = TestRepo::new("look-gone");
    let ctx = RepoCtx::open(&r.dir);
    assert!(look::now(&ctx).versions.values().all(|v| *v > 0));
    // The look still writes its timeline there for a moment after it has answered.
    let git_dir = r.dir.join(".git");
    let deadline = Instant::now() + Duration::from_secs(10);
    while let Err(e) = std::fs::remove_dir_all(&git_dir) {
        assert!(Instant::now() < deadline, "{e}");
        std::thread::sleep(Duration::from_millis(50));
    }
    let versions = look::settled(&ctx).versions;
    assert_eq!(versions["status"], 0, "{versions:?}");
    assert_eq!(versions["branches"], 0, "{versions:?}");
}
