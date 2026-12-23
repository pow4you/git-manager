//! The timeline on real repositories.

use std::path::PathBuf;
use std::time::{Duration, Instant};

use super::*;
use crate::commands::testing::TestRepo;
use crate::services::changes::discard::discard;
use crate::services::rewrite::commits::{create_branch, delete_branch};
use crate::services::rewrite::merge::switch;
use crate::services::undo::{archive, redo_last, undo_last};

struct Repo {
    r: TestRepo,
    ctx: RepoCtx,
}

impl Repo {
    /// `main` with one commit, of `a.txt`.
    fn new(name: &str) -> Self {
        let r = TestRepo::new(&format!("timeline-{name}"));
        let ctx = RepoCtx::open(r.path());
        Self { r, ctx }
    }

    fn file(&self, name: &str) -> PathBuf {
        self.ctx.path().join(name)
    }

    fn write(&self, name: &str, text: &str) {
        std::fs::write(self.file(name), text).unwrap();
    }

    fn read(&self, name: &str) -> String {
        std::fs::read_to_string(self.file(name)).unwrap().replace("\r\n", "\n")
    }

    fn git(&self, args: &[&str]) -> String {
        self.r.git(args)
    }

    fn status(&self) -> String {
        self.git(&["status", "--porcelain"])
    }

    /// Notes the moment, and gives its id.
    fn noted(&self) -> String {
        list(&self.ctx).points[0].id.clone()
    }

    /// The labels of the points, newest first, with their kinds.
    fn labels(&self) -> Vec<(Kind, String)> {
        Log::load(&self.ctx).points.iter().rev().map(|p| (p.kind, p.label.clone())).collect()
    }
}

#[test]
fn every_operation_is_a_point_and_so_is_what_happened_outside() {
    let r = Repo::new("points");
    r.noted();
    create_branch(&r.ctx, "side", "HEAD", false).unwrap();
    switch(&r.ctx, "side").unwrap();
    r.r.commit("b.txt", "b\n", "from a terminal");
    delete_branch(&r.ctx, "main").unwrap();
    let labels = r.labels();
    assert_eq!(labels[0], (Kind::App, "Delete branch main".into()));
    assert_eq!(labels[1].0, Kind::Outside, "noticed before the next operation: {labels:?}");
    assert!(labels[1].1.contains("from a terminal"), "{labels:?}");
    assert_eq!(labels[2], (Kind::App, "Switch to side".into()));
    assert_eq!(labels.last().unwrap().0, Kind::Start);
    let before = r.labels().len();
    r.noted();
    assert_eq!(r.labels().len(), before, "nothing changed since");
}

#[test]
fn a_fetch_or_a_tag_is_not_called_a_change_from_outside() {
    let r = Repo::new("remote");
    r.noted();
    r.git(&["update-ref", "refs/remotes/origin/main", "HEAD"]);
    r.noted();
    assert_eq!(r.labels()[0], (Kind::Remote, String::new()));
}

#[test]
fn a_snapshot_changes_nothing_and_survives_gc() {
    let r = Repo::new("snapshot");
    r.write("b.txt", "staged\n");
    r.git(&["add", "b.txt"]);
    r.write("a.txt", "changed\n");
    r.write("loose.txt", "loose\n");
    let status = r.status();
    r.noted();
    assert_eq!(r.status(), status);
    assert_eq!(r.git(&["stash", "list"]), "");
    let log = Log::load(&r.ctx);
    let work = log.points[0].work.clone().unwrap();
    assert_eq!(work.paths(&r.ctx), ["a.txt", "b.txt"], "untracked files only when asked for");
    assert_eq!(work.files, 2);
    r.git(&["reflog", "expire", "--expire=now", "--all"]);
    r.git(&["gc", "-q", "--prune=now"]);
    assert_eq!(r.git(&["show", &format!("{}:a.txt", work.commit)]), "changed");
}

#[test]
fn discarded_changes_come_back_after_a_restart() {
    let r = Repo::new("discard");
    r.write("a.txt", "work\n");
    r.write("new.txt", "new\n");
    discard(&r.ctx, &["a.txt".into(), "new.txt".into()]).unwrap();
    assert_eq!(r.read("a.txt"), "one\n");
    // The app again, with nothing in memory.
    let ctx = RepoCtx::open(r.r.path());
    let points = list(&ctx).points;
    assert!(points[0].next, "Undo takes the discard back");
    undo_last(&ctx).unwrap();
    assert_eq!((r.read("a.txt"), r.read("new.txt")), ("work\n".into(), "new\n".into()));
    assert!(archive::list(&ctx, 0).is_empty(), "the stash that kept them is not needed any more");
    assert_eq!(redo_last(&ctx).unwrap_err(), "Nothing to redo.");
}

#[test]
fn uncommitted_work_comes_back_from_its_point() {
    let r = Repo::new("work");
    r.write("a.txt", "work\n");
    r.git(&["add", "a.txt"]);
    r.write("a.txt", "work\nmore\n");
    let id = r.noted();
    // Lost in a way that the app had no part in.
    r.git(&["reset", "-q", "--hard"]);
    restore::work(&r.ctx, &id).unwrap();
    assert_eq!(r.read("a.txt"), "work\nmore\n");
    assert_eq!(r.git(&["show", ":a.txt"]), "work", "staged as it was");
}

#[test]
fn a_branch_deleted_two_operations_ago_comes_back_alone() {
    let r = Repo::new("branch");
    r.git(&["switch", "-q", "-c", "gone"]);
    let tip = r.r.commit("b.txt", "b\n", "work");
    r.git(&["switch", "-q", "main"]);
    let id = r.noted();
    delete_branch(&r.ctx, "gone").unwrap();
    create_branch(&r.ctx, "other", "HEAD", false).unwrap();
    r.write("a.txt", "busy\n");
    let head = r.git(&["rev-parse", "HEAD"]);
    restore::branch(&r.ctx, &id, "gone").unwrap();
    assert_eq!(r.git(&["rev-parse", "gone"]), tip);
    assert_eq!(r.git(&["rev-parse", "HEAD", "other"]), format!("{head}\n{head}"));
    assert_eq!(r.read("a.txt"), "busy\n");
    undo_last(&r.ctx).unwrap();
    assert!(r.ctx.rev("refs/heads/gone").is_none(), "it is one step for Undo");
}

#[test]
fn everything_goes_back_and_undo_and_redo_walk_it() {
    let r = Repo::new("everything");
    r.git(&["switch", "-q", "-c", "feat"]);
    let feat = r.r.commit("b.txt", "b\n", "work");
    r.write("b.txt", "staged\n");
    r.git(&["add", "b.txt"]);
    r.write("a.txt", "changed\n");
    let status = r.status();
    let id = r.noted();

    r.git(&["reset", "-q", "--hard"]);
    r.git(&["switch", "-q", "main"]);
    delete_branch(&r.ctx, "feat").unwrap();
    // A name that needs the old one gone.
    create_branch(&r.ctx, "feat/x", "HEAD", false).unwrap();
    r.write("a.txt", "later\n");
    r.git(&["update-ref", "refs/remotes/origin/main", "HEAD"]);

    let then = restore::at(&r.ctx, &id).unwrap();
    assert!(!then.same);
    assert_eq!(then.files, ["a.txt", "b.txt"]);
    assert_eq!(then.graph.rows[0].hash, crate::services::history::graph::WORK_TREE);
    assert_eq!(then.graph.rows[1].refs[0].kind, "head");

    let back = |ctx: &RepoCtx| {
        assert_eq!(r.git(&["branch", "--show-current"]), "feat");
        assert_eq!(r.git(&["rev-parse", "HEAD"]), feat);
        assert_eq!(r.status(), status);
        assert_eq!((r.read("a.txt"), r.read("b.txt")), ("changed\n".into(), "staged\n".into()));
        assert!(ctx.rev("refs/heads/feat/x").is_none());
        assert!(ctx.rev("refs/remotes/origin/main").is_some(), "what the remote has is not history of ours");
    };
    let here = || {
        assert_eq!(r.git(&["branch", "--format=%(refname:short)"]), "feat/x\nmain");
        assert_eq!(r.git(&["branch", "--show-current"]), "main");
        assert_eq!(r.read("a.txt"), "later\n");
        assert_eq!(r.git(&["diff", "--cached", "--name-only"]), "");
    };
    restore::everything(&r.ctx, &id).unwrap();
    back(&r.ctx);
    assert!(restore::at(&r.ctx, &id).unwrap().same);
    undo_last(&r.ctx).unwrap();
    here();
    redo_last(&r.ctx).unwrap();
    back(&r.ctx);

    r.write("a.txt", "newer\n");
    assert!(undo_last(&r.ctx).unwrap_err().contains("Something changed"));
    assert_eq!(r.read("a.txt"), "newer\n");
}

#[test]
fn untracked_files_are_never_lost_by_going_back() {
    let r = Repo::new("untracked");
    r.r.commit("b.txt", "b\n", "b");
    let id = r.noted();
    r.git(&["rm", "-q", "b.txt"]);
    r.git(&["commit", "-q", "-m", "without b"]);
    let head = r.git(&["rev-parse", "HEAD"]);
    r.write("b.txt", "mine\n");
    r.write("loose.txt", "loose\n");
    let e = restore::everything(&r.ctx, &id).unwrap_err();
    assert!(e.contains("b.txt"), "{e}");
    assert_eq!((r.read("b.txt"), r.git(&["rev-parse", "HEAD"])), ("mine\n".into(), head));
    // The same content is no obstacle.
    r.write("b.txt", "b\n");
    restore::everything(&r.ctx, &id).unwrap();
    assert_eq!(r.status(), "?? loose.txt");
}

#[test]
fn untracked_files_are_in_the_snapshots_when_asked_for() {
    let r = Repo::new("opt-in");
    r.write("loose.txt", "loose\n");
    assert_eq!(list(&r.ctx).points[0].files, 0);
    set_untracked(&r.ctx, true).unwrap();
    let id = r.noted();
    assert_eq!(list(&r.ctx).points[0].files, 1);
    std::fs::remove_file(r.file("loose.txt")).unwrap();
    restore::work(&r.ctx, &id).unwrap();
    assert_eq!(r.read("loose.txt"), "loose\n");
}

#[test]
fn a_branch_that_another_worktree_has_stays() {
    let r = Repo::new("worktree");
    r.git(&["branch", "side"]);
    let id = r.noted();
    let folder = r.ctx.path().with_file_name(format!("{}-wt", r.ctx.path().file_name().unwrap().to_string_lossy()));
    let _ = std::fs::remove_dir_all(&folder);
    r.git(&["worktree", "add", "-q", folder.to_str().unwrap(), "side"]);
    let wt = r.ctx.at(&folder);
    wt.run(&["log", "-1"]).unwrap();
    crate::checks::test_git::sh(&folder, &["commit", "-q", "--allow-empty", "-m", "there"]);
    let there = r.git(&["rev-parse", "side"]);
    r.git(&["branch", "extra"]);
    assert!(restore::branch(&r.ctx, &id, "side").is_err());
    let said = restore::everything(&r.ctx, &id).unwrap();
    assert!(said.contains("side stayed"), "{said}");
    assert_eq!(r.git(&["rev-parse", "side"]), there);
    assert!(r.ctx.rev("refs/heads/extra").is_none());

    // Its uncommitted changes go to the Archive with it.
    std::fs::write(folder.join("a.txt"), "left\n").unwrap();
    let seen = crate::services::worktrees::changes(&wt).unwrap();
    crate::services::worktrees::remove(&r.ctx, folder.to_str().unwrap(), true, &seen).unwrap();
    let kept = archive::list(&r.ctx, 0).into_iter().find(|a| a.kind == "stash").unwrap();
    assert!(kept.name.contains("Left in the worktree"), "{kept:?}");
    archive::restore(&r.ctx, &kept.ref_name).unwrap();
    r.git(&["stash", "apply", "-q"]);
    assert_eq!(r.read("a.txt"), "left\n");
}

#[test]
fn moving_a_branch_is_labelled_and_undo_is_a_point_too() {
    let r = Repo::new("undo");
    let first = r.git(&["rev-parse", "HEAD"]);
    r.r.commit("b.txt", "b\n", "b");
    r.git(&["branch", "side"]);
    r.noted();
    let lane = r.ctx.write_lane();
    crate::services::undo::move_refs(&r.ctx, "Move side", vec![RefChange::branch("side", r.ctx.rev("side"), Some(first))]).unwrap();
    drop(lane);
    undo_last(&r.ctx).unwrap();
    let points = list(&r.ctx).points;
    assert!(points[0].label.starts_with("Undo "), "{points:?}");
    assert!(points[1].undone, "{points:?}");
    redo_last(&r.ctx).unwrap();
    let points = list(&r.ctx).points;
    assert!(points[0].label.starts_with("Redo ") && points[0].next, "{points:?}");
}

#[test]
fn old_points_go_with_their_refs_and_the_rest_still_work() {
    let r = Repo::new("prune");
    r.noted();
    create_branch(&r.ctx, "one", "HEAD", false).unwrap();
    create_branch(&r.ctx, "two", "HEAD", false).unwrap();
    let count = || r.git(&["for-each-ref", "--format=x", PREFIX]).lines().count();
    assert_eq!(count(), 3);
    let mut log = Log::load(&r.ctx);
    log.points[0].time -= 40 * 86_400;
    log.points[1].time -= 40 * 86_400;
    log.save(&r.ctx).unwrap();
    prune(&r.ctx, 0);
    assert_eq!(count(), 3, "0 keeps them");
    prune(&r.ctx, 30);
    assert_eq!((count(), r.labels().len()), (1, 1));
    let id = r.noted();
    assert!(restore::at(&r.ctx, &id).unwrap().same);
}

#[test]
fn old_snapshots_are_thinned_to_one_an_hour() {
    let point = |id: &str, time, kind| Point {
        id: id.into(),
        time,
        label: String::new(),
        kind,
        head: Head { branch: None, hash: String::new() },
        work: None,
        changes: Vec::new(),
        undo: None,
    };
    let mut log = Log {
        points: vec![
            point("a", 100, Kind::Work),
            point("b", 200, Kind::Work),
            point("c", 300, Kind::App),
            point("d", 400, Kind::Work),
            point("e", 4000, Kind::Work),
        ],
        ..Log::default()
    };
    assert_eq!(log.thin(1_000_000), ["a"]);
    assert!(log.thin(1_000_000).is_empty());
}

#[test]
fn work_that_is_left_alone_gets_a_snapshot() {
    let r = Repo::new("idle");
    recorder::looked(&r.ctx, false);
    assert_eq!(r.labels().len(), 1, "the first look notes where it starts");
    r.write("a.txt", "typing\n");
    recorder::looked(&r.ctx, false);
    let end = Instant::now() + Duration::from_secs(20);
    while r.labels().len() < 2 && Instant::now() < end {
        std::thread::sleep(Duration::from_millis(100));
    }
    assert_eq!(r.labels()[0], (Kind::Work, String::new()));
}

/// Every git process takes a while to start, and this runs around everything the app does.
#[test]
fn noting_an_operation_takes_few_git_calls() {
    let r = Repo::new("cost");
    r.noted();
    let calls = |work: &dyn Fn()| {
        let before = r.ctx.git().history().len();
        work();
        r.ctx.git().history().len() - before
    };
    assert_eq!(calls(&|| before(&r.ctx)), 4, "nothing new");
    let _lane = r.ctx.write_lane();
    r.ctx.run(&["branch", "side"]).unwrap();
    assert_eq!(calls(&|| after(&r.ctx, "Create branch side", None)), 6);
}
