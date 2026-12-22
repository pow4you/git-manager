//! The graph with hidden branches, with only this branch, and with other worktrees' changes (M43).

use std::collections::HashSet;

use crate::commands::testing::TestRepo;
use crate::core::repo_ctx::RepoCtx;
use crate::services::branches::nesting;
use crate::services::history::find;
use crate::services::history::graph::{self, Options, Request, Row, WorktreeRow};
use crate::services::history::marks::{Replaced, marks};

fn rows(ctx: &RepoCtx, opts: &Options) -> Vec<Row> {
    graph::load_with(ctx, 5000, opts).unwrap().rows
}

fn subjects(rows: &[Row]) -> Vec<&str> {
    rows.iter().map(|r| r.subject.as_str()).collect()
}

fn labels(rows: &[Row]) -> Vec<&str> {
    let mut all: Vec<&str> = rows.iter().flat_map(|r| &r.refs).map(|l| l.name.as_str()).collect();
    all.sort();
    all
}

fn hiding(names: &[&str]) -> Options {
    Options {
        hidden: names.iter().map(|n| n.to_string()).collect(),
        ..Default::default()
    }
}

fn only() -> Options {
    Options {
        only: true,
        ..Default::default()
    }
}

/// main: first, two; `one` and `other` each with a commit of their own on "first".
fn forked(name: &str) -> TestRepo {
    let r = TestRepo::new(name);
    r.git(&["switch", "-q", "-c", "one"]);
    r.commit("one.txt", "1\n", "on one");
    r.git(&["switch", "-q", "-c", "other", "main"]);
    r.commit("other.txt", "1\n", "on other");
    r.git(&["tag", "v-other"]);
    r.git(&["switch", "-q", "main"]);
    r.commit("a.txt", "two\n", "two");
    r
}

#[test]
fn a_hidden_branch_leaves_with_its_own_commits_and_tags() {
    let r = forked("scope-hidden");
    let ctx = RepoCtx::open(&r.dir);
    let all = rows(&ctx, &Options::default());
    assert_eq!(all.len(), 4);

    let shown = rows(&ctx, &hiding(&["refs/heads/other"]));
    let found: HashSet<&str> = subjects(&shown).into_iter().collect();
    assert_eq!(found, HashSet::from(["two", "on one", "first"]));
    assert_eq!(labels(&shown), ["main", "one"]);

    // A name that is no branch any more hides nothing.
    assert_eq!(rows(&ctx, &hiding(&["refs/heads/gone"])).len(), 4);
    // Everything is back at once, and hidden again.
    assert_eq!(rows(&ctx, &Options::default()).len(), 4);
    assert_eq!(rows(&ctx, &hiding(&["refs/heads/other"])).len(), 3);

    // The checked-out branch shows, hidden or not.
    r.git(&["switch", "-q", "other"]);
    let shown = rows(&ctx, &hiding(&["refs/heads/other", "refs/heads/main"]));
    assert_eq!(labels(&shown), ["one", "other", "v-other"]);
    // Column 0 is not kept free for a main that does not show.
    assert!(shown.iter().any(|r| r.col == 0 && r.subject != "first"), "{shown:?}");
}

#[test]
fn a_hidden_branch_that_others_contain_loses_only_its_label() {
    let r = forked("scope-merged");
    r.git(&["merge", "-q", "--no-ff", "-m", "merge one", "one"]);
    let ctx = RepoCtx::open(&r.dir);
    let shown = rows(&ctx, &hiding(&["refs/heads/one"]));
    assert!(subjects(&shown).contains(&"on one"));
    assert_eq!(labels(&shown), ["main", "other", "v-other"]);
}

#[test]
fn a_commit_that_only_a_hidden_branch_has_is_not_looked_for() {
    let r = forked("scope-until");
    let other = r.git(&["rev-parse", "other"]);
    let ctx = RepoCtx::open(&r.dir);
    let ask = |until: &str| {
        let request = Request {
            want: 1,
            until: vec![until.to_string()],
            ..Default::default()
        };
        graph::page(&ctx, &request, &hiding(&["refs/heads/other"])).unwrap()
    };
    let page = ask(&other);
    assert_eq!(page.rows.len(), 1);
    assert!(page.truncated);
    // One that shows is loaded down to.
    let first = r.git(&["rev-list", "--max-parents=0", "main"]);
    assert_eq!(ask(&first).rows.last().unwrap().hash, first);
}

#[test]
fn search_finds_only_what_the_graph_shows() {
    let r = forked("scope-search");
    let ctx = RepoCtx::open(&r.dir);
    let search = |opts: &Options| {
        let from = graph::shown_from(&ctx, opts);
        find::graph_search(&ctx, "on o", false, 100, from.as_deref()).hashes.len()
    };
    assert_eq!(search(&Options::default()), 2);
    assert_eq!(search(&hiding(&["refs/heads/other"])), 1);
    assert_eq!(search(&only()), 0);
}

#[test]
fn only_this_branch_shows_what_it_was_made_from_and_the_default_branch() {
    let r = forked("scope-only");
    r.git(&["switch", "-q", "-c", "child", "one"]);
    r.commit("child.txt", "1\n", "on child");
    let ctx = RepoCtx::open(&r.dir);
    nesting::set_parent(&ctx, "child", Some("one")).unwrap();
    let shown = rows(&ctx, &only());
    let found: HashSet<&str> = subjects(&shown).into_iter().collect();
    assert_eq!(found, HashSet::from(["on child", "on one", "two", "first"]));
    assert_eq!(labels(&shown), ["child", "main", "one"]);

    // From main there is nothing else to show; a detached HEAD shows itself.
    r.git(&["switch", "-q", "main"]);
    assert_eq!(subjects(&rows(&ctx, &only())), ["two", "first"]);
    r.git(&["switch", "-q", "--detach", "other"]);
    let shown = rows(&ctx, &only());
    assert_eq!(labels(&shown), ["HEAD", "main", "v-other"]);
}

#[test]
fn the_window_gets_the_same_scope_from_a_saved_answer() {
    let r = forked("scope-saved");
    let ctx = RepoCtx::open(&r.dir);
    let request = Request { want: 100, ..Default::default() };
    let hidden = hiding(&["refs/heads/other"]);
    let now = graph::answer(&ctx, &request, &hidden, None).unwrap();
    assert_eq!((now.stale, now.value.rows.len()), (false, 3));
    let saved = graph::answer(&ctx, &request, &hidden, Some(0)).unwrap();
    assert_eq!((saved.stale, saved.value.rows.len()), (true, 3));
    assert_eq!(saved.value.key, now.value.key);
    // What is held is not sent again.
    let held = Request { have: Some((now.value.key.clone(), 3)), want: 100, until: Vec::new() };
    let next = graph::answer(&ctx, &held, &hidden, Some(now.version)).unwrap();
    assert_eq!((next.value.from, next.value.rows.len()), (3, 0));
}

#[test]
fn another_worktree_with_changes_is_a_row_above_its_commit() {
    let r = forked("scope-worktree");
    let one = r.git(&["rev-parse", "one"]);
    let ctx = RepoCtx::open(&r.dir);
    let there = WorktreeRow {
        path: "/work/repo-one".into(),
        name: "repo-one".into(),
        branch: Some("one".into()),
        head: one.clone(),
        changes: 2,
    };
    let gone = WorktreeRow { path: "/x".into(), head: "0".repeat(40), ..there.clone() };
    let opts = Options {
        worktrees: vec![there.clone(), gone],
        ..Default::default()
    };
    let shown = rows(&ctx, &opts);
    let at = shown.iter().position(|r| r.worktree.is_some()).unwrap();
    assert_eq!(shown[at].worktree, Some(there));
    assert_eq!(shown[at].hash, "worktree:/work/repo-one");
    assert_eq!(shown[at].parents, [one.clone()]);
    assert!(shown[at].dotted_bottom.contains(&shown[at].col));
    assert_eq!(shown[at + 1].hash, one);
    // The one whose commit is not in the graph has no row.
    assert_eq!(shown.iter().filter(|r| r.worktree.is_some()).count(), 1);
}

#[test]
fn commits_are_marked_as_not_pushed_landed_and_rewritten() {
    let r = TestRepo::new("scope-marks");
    let ctx = RepoCtx::open(&r.dir);
    assert_eq!(marks(&ctx), Default::default(), "no remote: nothing is unpushed");
    let r = r.with_origin();
    r.git(&["switch", "-q", "-c", "feat"]);
    let picked = r.commit("b.txt", "b\n", "add b");
    let before = r.commit("c.txt", "c\n", "add c");
    r.git(&["push", "-q", "-u", "origin", "feat"]);
    // Amended after the push: another patch, the same author date.
    r.write("c.txt", "c, better\n");
    r.git(&["commit", "-q", "--amend", "-a", "-m", "add c"]);
    let after = r.git(&["rev-parse", "HEAD"]);
    // "add b" lands on main as another commit, with another message.
    r.git(&["switch", "-q", "main"]);
    r.commit("a.txt", "two\n", "two");
    r.git(&["cherry-pick", &picked]);
    r.git(&["commit", "-q", "--amend", "-m", "add b (#1)"]);
    r.git(&["push", "-q"]);
    r.git(&["switch", "-q", "feat"]);

    let found = marks(&ctx);
    assert_eq!(found.unpushed, [after.clone()]);
    assert_eq!(found.replaced[&picked].how, "landed");
    assert_eq!(found.replaced[&picked].on, "origin/main");
    let rewritten = Replaced { how: "rewritten", on: "feat".into(), by: Some(after) };
    assert_eq!(found.replaced[&before], rewritten);
    assert_eq!(found.replaced.len(), 2, "{found:?}");
}

#[test]
fn every_commit_of_a_squash_merged_branch_landed() {
    let r = TestRepo::new("scope-squash");
    r.git(&["switch", "-q", "-c", "feat"]);
    let b = r.commit("b.txt", "b\n", "add b");
    let c = r.commit("c.txt", "c\n", "add c");
    r.git(&["switch", "-q", "main"]);
    r.commit("a.txt", "two\n", "two");
    r.git(&["merge", "-q", "--squash", "feat"]);
    r.git(&["commit", "-q", "-m", "feat (#2)"]);
    let squash = r.git(&["rev-parse", "HEAD"]);
    r.git(&["switch", "-q", "feat"]);
    let ctx = RepoCtx::open(&r.dir);
    let landed = Replaced { how: "landed", on: "main".into(), by: Some(squash) };
    let found = marks(&ctx).replaced;
    assert_eq!(found.get(&b), Some(&landed));
    assert_eq!(found.get(&c), Some(&landed));
    // More work on it: that commit did not land, so none is said to have.
    r.commit("d.txt", "d\n", "add d");
    assert!(marks(&ctx).replaced.is_empty());
}

#[test]
fn a_branch_on_its_parents_old_commits_shows_them_as_rewritten() {
    let r = TestRepo::new("scope-stack");
    r.git(&["switch", "-q", "-c", "base"]);
    let old = r.commit("b.txt", "b\n", "add b");
    r.git(&["switch", "-q", "-c", "top"]);
    r.commit("c.txt", "c\n", "add c");
    r.git(&["switch", "-q", "base"]);
    r.write("b.txt", "b, better\n");
    r.git(&["commit", "-q", "--amend", "-a", "-m", "add b"]);
    let new = r.git(&["rev-parse", "HEAD"]);
    r.git(&["switch", "-q", "top"]);
    let ctx = RepoCtx::open(&r.dir);
    nesting::set_parent(&ctx, "top", Some("base")).unwrap();
    let found = marks(&ctx).replaced;
    let rewritten = Replaced { how: "rewritten", on: "base".into(), by: Some(new) };
    assert_eq!(found.into_iter().collect::<Vec<_>>(), [(old, rewritten)]);
}
