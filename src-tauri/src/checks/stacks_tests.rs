//! Stacks (M51) against real repositories: the trial rebase and what it costs with many branches,
//! syncing with its receipt and undo, stacked requests against stub forges, the check cache, the
//! drip-feed that stops at a failing commit, and the guided bisect. A bare repository on disk plays
//! the remote.

use std::sync::Mutex;
use std::time::Instant;

use serde_json::{Value, json};

use super::fixture_tests::{Reply, forge_stub, profile};
use crate::checks::test_git::{fast_import, forge_api, json_of, sh};
use crate::commands::testing::TestRepo;
use crate::core::repo_ctx::{Contexts, RepoCtx};
use crate::core::store::Db;
use crate::services::branches::nesting;
use crate::services::queue::{self, Queue};
use crate::services::runs::checks::{self, CommitCheck, Told};
use crate::services::runs::{self, bisect};
use crate::services::stacks::sync::Plan;
use crate::services::stacks::{self, requests, sync, trial};
use crate::services::undo::{self, archive};
use crate::services::{accounts, forge};

fn ctx(r: &TestRepo) -> RepoCtx {
    RepoCtx::open(&r.dir)
}

/// Commits on a new branch on top of `below`, which becomes its parent branch unless that is main.
fn stack(r: &TestRepo, c: &RepoCtx, name: &str, below: &str, commits: &[(&str, &str, &str)]) {
    r.git(&["checkout", "-q", "-b", name, below]);
    for (file, text, message) in commits {
        r.commit(file, text, message);
    }
    if below != "main" {
        nesting::set_parent(c, name, Some(below)).unwrap();
    }
}

/// Another clone of the remote commits on `branch` and pushes.
fn someone_pushes(r: &TestRepo, branch: &str, file: &str, text: &str, message: &str) {
    let other = r.root.join("other");
    if !other.exists() {
        sh(&r.root, &["clone", "-q", "-c", "core.autocrlf=false", "origin.git", "other"]);
    }
    sh(&other, &["fetch", "-q"]);
    sh(&other, &["checkout", "-q", "-B", branch, &format!("origin/{branch}")]);
    std::fs::write(other.join(file), text).unwrap();
    sh(&other, &["add", "."]);
    sh(&other, &["commit", "-q", "-m", message]);
    sh(&other, &["push", "-q", "origin", branch]);
}

fn at_origin(r: &TestRepo, branch: &str) -> String {
    sh(&r.root.join("origin.git"), &["rev-parse", &format!("refs/heads/{branch}")])
}

fn fits(c: &RepoCtx) -> Vec<(String, &'static str)> {
    let mut all: Vec<_> = trial::all(c, &[]).unwrap().into_iter().map(|f| (f.branch, f.state)).collect();
    all.sort();
    all
}

#[test]
fn a_trial_says_how_each_branch_would_come_out() {
    let r = TestRepo::new("trial").with_origin();
    let c = ctx(&r);
    stack(&r, &c, "clean", "main", &[("clean.txt", "1\n", "Clean one"), ("clean.txt", "2\n", "Clean two")]);
    stack(&r, &c, "clean-top", "clean", &[("top.txt", "t\n", "Top")]);
    stack(&r, &c, "clash", "main", &[("fine.txt", "f\n", "Fine"), ("a.txt", "mine\n", "Mine")]);
    stack(&r, &c, "clash-top", "clash", &[("x.txt", "x\n", "On the clash")]);
    // Two commits that main gets as one, and a branch on top of them.
    stack(&r, &c, "squashed", "main", &[("s.txt", "1\n", "S one"), ("s.txt", "1\n2\n", "S two")]);
    stack(&r, &c, "after", "squashed", &[("s.txt", "1\n2\n3\n", "After")]);
    assert!(fits(&c).iter().all(|(_, state)| *state == "current"), "{:?}", fits(&c));

    someone_pushes(&r, "main", "a.txt", "theirs\n", "Theirs");
    someone_pushes(&r, "main", "s.txt", "1\n2\n", "S (#4)");
    r.git(&["fetch", "-q"]);
    let refs = r.git(&["for-each-ref"]);
    let seen = trial::all(&c, &[]).unwrap();
    let states: Vec<_> = fits(&c);
    let of = |b: &str| seen.iter().find(|f| f.branch == b).unwrap();
    assert_eq!((of("clean").state, of("clean-top").state), ("clean", "clean"), "{states:?}");
    let clash = of("clash");
    assert_eq!((clash.state, clash.subject.as_str(), &clash.files[..]), ("conflicts", "Mine", &["a.txt".to_string()][..]));
    assert_eq!(clash.base, "main");
    assert_eq!((of("clash-top").state, of("clash-top").below.as_deref()), ("waits", Some("clash")));
    assert_eq!((of("squashed").state, of("after").state), ("landed", "clean"), "{states:?}");
    assert_eq!(r.git(&["for-each-ref"]), refs, "no ref moved");
    assert_eq!(r.git(&["status", "--porcelain"]), "");

    // A protected branch carries stacks and is in none.
    let kept = trial::all(&c, &["clean".into()]).unwrap();
    let top = kept.iter().find(|f| f.branch == "clean-top").unwrap();
    assert_eq!((top.base.as_str(), top.state), ("clean", "current"));
    assert!(kept.iter().all(|f| f.branch != "clean"));
}

/// Writes main and many stacks with `git fast-import`: `stacks` of them, three branches of two
/// commits each. Every third changes a file that main changes too.
fn many(r: &TestRepo, stacks: usize) {
    use std::fmt::Write;
    let who = "committer T <t@example.invalid> 1700000000 +0000";
    let mut s = String::new();
    let mut mark = 1;
    let file = |s: &mut String, name: &str, text: &str| {
        write!(s, "M 100644 inline {name}\ndata {}\n{text}\n", text.len()).unwrap();
    };
    write!(s, "commit refs/heads/main\nmark :1\n{who}\ndata 4\nbase\n").unwrap();
    for d in 0..40 {
        for i in 0..50 {
            file(&mut s, &format!("src/d{d}/f{i}.txt"), &format!("{d} {i}\n"));
        }
    }
    for b in 0..stacks {
        let mut from = 1;
        for level in 0..3 {
            for n in 0..2 {
                mark += 1;
                // A date of its own: with the same one, these would be one commit amended.
                let who = format!("committer T <t@example.invalid> {} +0000", 1_700_000_000 + mark);
                write!(s, "commit refs/heads/s{b}-{level}\nmark :{mark}\n{who}\ndata 4\nwork\nfrom :{from}\n").unwrap();
                let name = match b % 3 == 0 && level == 1 && n == 0 {
                    true => "src/d0/f0.txt".to_string(),
                    false => format!("src/d{}/new{b}-{level}-{n}.txt", b % 40),
                };
                file(&mut s, &name, "branch\n");
                from = mark;
            }
        }
    }
    for n in 0..20 {
        write!(s, "commit refs/heads/main\n{who}\ndata 4\nmain\n").unwrap();
        file(&mut s, &format!("src/d0/f{n}.txt"), &format!("main {n}\n"));
    }
    fast_import(&r.dir, &s);
    let mut config = std::fs::read_to_string(r.dir.join(".git/config")).unwrap();
    for b in 0..stacks {
        for level in 1..3 {
            write!(config, "[branch \"s{b}-{level}\"]\n\tgm-parent = s{b}-{}\n", level - 1).unwrap();
        }
    }
    std::fs::write(r.dir.join(".git/config"), config).unwrap();
}

#[test]
fn a_trial_stays_cheap_with_many_branches() {
    let mut calls = Vec::new();
    for stacks in [10, 90] {
        let r = TestRepo::new(&format!("many{stacks}"));
        many(&r, stacks);
        let c = ctx(&r);
        let started = Instant::now();
        let seen = trial::all(&c, &[]).unwrap();
        let first = started.elapsed();
        let asked = c.git().history().len();
        let count = |state: &str| seen.iter().filter(|f| f.state == state).count();
        let hit = stacks.div_ceil(3);
        assert_eq!(seen.len(), stacks * 3);
        assert_eq!((count("conflicts"), count("waits")), (hit, hit));
        assert_eq!(count("clean"), stacks * 3 - 2 * hit);
        let started = Instant::now();
        assert_eq!(trial::all(&c, &[]).unwrap(), seen);
        let again = started.elapsed();
        let asked_again = c.git().history().len() - asked;
        println!("trial of {} branches: {first:?} in {asked} git calls, unchanged {again:?} in {asked_again}", seen.len());
        calls.push((asked, asked_again));
    }
    // More branches take no more git calls, and nothing new takes only the look at the branches.
    assert_eq!(calls[0], calls[1]);
    assert!(calls[1].0 <= 30 && calls[1].1 <= 10, "{calls:?}");
}

/// A stack of three that is on the remote, whose lowest branch main got as a squash merge; the
/// middle one is checked out.
fn synced_repo(name: &str) -> (TestRepo, RepoCtx) {
    let r = TestRepo::new(name).with_origin();
    let c = ctx(&r);
    stack(&r, &c, "one", "main", &[("one.txt", "1\n", "One a"), ("one.txt", "1\n2\n", "One b")]);
    stack(&r, &c, "two", "one", &[("two.txt", "2\n", "Two")]);
    stack(&r, &c, "three", "two", &[("three.txt", "3\n", "Three")]);
    r.git(&["push", "-q", "-u", "origin", "one", "two", "three"]);
    r.git(&["checkout", "-q", "two"]);
    someone_pushes(&r, "main", "one.txt", "1\n2\n", "One (#1)");
    (r, c)
}

#[test]
fn a_stack_is_synced_in_one_step_that_can_be_undone() {
    let (r, c) = synced_repo("sync-stack");
    let before: Vec<String> = ["main", "one", "two", "three"].iter().map(|b| r.git(&["rev-parse", b])).collect();
    r.write("a.txt", "not committed\n");
    let p = sync::preview(&c, "three", &[]).unwrap();
    assert_eq!((p.onto.as_str(), p.pulled, p.offline.as_deref()), ("origin/main", 1, None));
    let shown: Vec<_> = p.branches.iter().map(|b| (b.branch.as_str(), b.plan, b.onto.as_str(), b.push.as_deref())).collect();
    assert_eq!(
        shown,
        [
            ("one", Plan::Landed, "main", None),
            ("two", Plan::Rebased, "main", Some("origin/two")),
            ("three", Plan::Rebased, "two", Some("origin/three")),
        ]
    );
    let receipt = p.branches[1].receipt.as_ref().unwrap();
    assert_eq!((receipt.commits.len(), receipt.commits[0].subject.as_str(), receipt.pushed), (1, "Two", 1));
    assert!(receipt.left_behind.is_empty(), "three moves too: {:?}", receipt.left_behind);
    assert_eq!(r.git(&["rev-parse", "two"]), before[2], "a preview moves nothing");

    // Only as it was shown, and only landed branches are archived.
    assert!(sync::run(&c, "three", &[], "old", &[], false).unwrap_err().contains("changed"));
    assert!(sync::run(&c, "three", &[], &p.basis, &["two".into()], false).unwrap_err().contains("nowhere else"));
    assert_eq!(r.git(&["rev-parse", "two"]), before[2]);

    let done = sync::run(&c, "three", &[], &p.basis, &["one".into()], true).unwrap();
    assert_eq!(done.problems, Vec::<String>::new());
    assert_eq!(r.git(&["log", "--format=%s", "three"]), "Three\nTwo\nOne (#1)\nfirst");
    assert_eq!(r.git(&["rev-parse", "main"]), r.git(&["rev-parse", "origin/main"]));
    assert_eq!(r.git(&["rev-parse", "three~1"]), r.git(&["rev-parse", "two"]));
    assert_eq!(r.git(&["branch", "--list", "one"]), "");
    assert_eq!(nesting::load(&c).parents.get("two"), None, "it starts from main now");
    assert_eq!(nesting::load(&c).parents.get("three").map(String::as_str), Some("two"));
    assert!(archive::list(&c, 30).iter().any(|a| a.name == "one"));
    for b in ["two", "three"] {
        assert_eq!(at_origin(&r, b), r.git(&["rev-parse", b]));
    }
    assert_eq!(r.git(&["status", "--porcelain"]).trim(), "M a.txt", "uncommitted work stays");
    assert_eq!(sync::preview(&c, "three", &[]).unwrap().branches[0].plan, Plan::Current);

    undo::undo_last(&c).unwrap();
    let after: Vec<String> = ["main", "one", "two", "three"].iter().map(|b| r.git(&["rev-parse", b])).collect();
    assert_eq!(after, before, "one undo step takes all of it back");
    assert_eq!(r.git(&["status", "--porcelain"]).trim(), "M a.txt");
}

#[test]
fn a_sync_never_replaces_commits_it_has_not_shown() {
    let (r, c) = synced_repo("sync-lease");
    let p = sync::preview(&c, "two", &[]).unwrap();
    // Someone pushes to one of the branches in between: all branches of that remote stay.
    someone_pushes(&r, "three", "theirs.txt", "t\n", "Theirs");
    let theirs = at_origin(&r, "three");
    let two = at_origin(&r, "two");
    let done = sync::run(&c, "two", &[], &p.basis, &[], true).unwrap();
    assert_eq!(done.problems.len(), 1);
    assert!(done.problems[0].contains("newer commits"), "{done:?}");
    assert_eq!((at_origin(&r, "three"), at_origin(&r, "two")), (theirs, two));

    // The next look fetches it, and leaves that branch alone.
    let p = sync::preview(&c, "two", &[]).unwrap();
    let three = p.branches.iter().find(|b| b.branch == "three").unwrap();
    assert_eq!((three.plan, three.push.as_deref()), (Plan::Current, None));
    let two = p.branches.iter().find(|b| b.branch == "two").unwrap();
    assert_eq!((two.plan, two.push.as_deref()), (Plan::Current, Some("origin/two")), "still to push");
}

#[test]
fn what_cannot_move_stays_with_what_is_on_it() {
    let r = TestRepo::new("sync-stays").with_origin();
    let c = ctx(&r);
    stack(&r, &c, "low", "main", &[("low.txt", "l\n", "Low")]);
    stack(&r, &c, "clash", "low", &[("a.txt", "mine\n", "Mine")]);
    stack(&r, &c, "on-clash", "clash", &[("x.txt", "x\n", "X")]);
    stack(&r, &c, "beside", "low", &[("b.txt", "b\n", "Beside")]);
    stack(&r, &c, "linked", "low", &[("l.txt", "l\n", "Linked")]);
    r.git(&["checkout", "-q", "main"]);
    r.git(&["worktree", "add", "-q", "../linked", "linked"]);
    someone_pushes(&r, "main", "a.txt", "theirs\n", "Theirs");
    let clash = r.git(&["rev-parse", "clash"]);
    let p = sync::preview(&c, "low", &[]).unwrap();
    let of = |b: &str| p.branches.iter().find(|x| x.branch == b).unwrap();
    assert_eq!((of("low").plan, of("beside").plan), (Plan::Rebased, Plan::Rebased));
    assert_eq!((of("clash").plan, of("clash").subject.as_str(), &of("clash").because[..]), (Plan::Conflicts, "Mine", &["a.txt".to_string()][..]));
    assert_eq!((of("on-clash").plan, of("on-clash").below.as_deref()), (Plan::Waits, Some("clash")));
    assert_eq!(of("linked").plan, Plan::Elsewhere);
    // main is checked out: the files follow it.
    sync::run(&c, "low", &[], &p.basis, &[], false).unwrap();
    assert_eq!(std::fs::read_to_string(r.dir.join("a.txt")).unwrap(), "theirs\n");
    assert_eq!(r.git(&["status", "--porcelain"]), "");
    assert_eq!(r.git(&["rev-parse", "clash"]), clash);
    assert_eq!(r.git(&["log", "--format=%s", "beside"]), "Beside\nLow\nTheirs\nfirst");
}

#[test]
fn uncommitted_changes_in_the_way_take_the_sync_back() {
    let (r, c) = synced_repo("sync-dirty");
    // `one.txt` is untouched by the move of `two`; `late.txt` comes with main.
    someone_pushes(&r, "main", "late.txt", "late\n", "Late");
    let p = sync::preview(&c, "two", &[]).unwrap();
    r.write("late.txt", "mine\n");
    let refs = r.git(&["for-each-ref", "refs/heads"]);
    assert!(sync::run(&c, "two", &[], &p.basis, &["one".into()], true).is_err());
    assert_eq!(r.git(&["for-each-ref", "refs/heads"]), refs);
    assert_eq!(std::fs::read_to_string(r.dir.join("late.txt")).unwrap(), "mine\n");
}

/// Let the remote have a forge's address while it stays the bare repository on disk.
fn on_forge(r: &TestRepo, c: &RepoCtx, url: &str, host: &str) {
    let origin = r.root.join("origin.git").to_string_lossy().replace('\\', "/");
    r.git(&["config", "remote.origin.url", url]);
    r.git(&["config", &format!("url.{origin}.insteadOf"), url]);
    r.git(&["config", "credential.helper", ""]);
    r.git(&["config", "--add", "credential.helper", "!f() { echo username=test-login; echo password=tok123; }; f"]);
    let mut p = profile("Work", "test-login");
    p.host = host.into();
    accounts::apply(c, &p).unwrap();
}

/// A forge that keeps pull requests: `(number, head, base)`.
fn pulls(open: Vec<(u64, &str, &str)>) -> impl Fn(&str, &str, &str, &str, &str) -> Reply + Send + 'static {
    let pr = |(n, head, base): &(u64, String, String)| {
        json!({ "number": n, "title": format!("PR {head}"), "state": "open", "draft": false,
            "html_url": format!("https://github.com/lea/demo/pull/{n}"), "user": { "login": "test-login" },
            "head": { "ref": head, "sha": "0", "repo": { "full_name": "lea/demo" } },
            "base": { "ref": base, "repo": { "full_name": "lea/demo" } } })
    };
    let list = Mutex::new(open.into_iter().map(|(n, h, b)| (n, h.to_string(), b.to_string())).collect::<Vec<_>>());
    let stack: Mutex<Vec<u64>> = Mutex::new(Vec::new());
    move |method, path, body, _, _| {
        let body: Value = json_of(body);
        let mut list = list.lock().unwrap();
        let mut stack = stack.lock().unwrap();
        let text = |key: &str| body[key].as_str().unwrap_or_default().to_string();
        let numbers = || body["pull_requests"].as_array().unwrap().iter().filter_map(Value::as_u64);
        let answer = match (method, path) {
            ("GET", p) if p.starts_with("/repos/lea/demo/pulls?") => json!(list.iter().map(pr).collect::<Vec<_>>()),
            ("POST", "/repos/lea/demo/pulls") => {
                let new = (list.len() as u64 + 1, text("head"), text("base"));
                list.push(new.clone());
                pr(&new)
            }
            ("PATCH", p) if p.starts_with("/repos/lea/demo/pulls/") => {
                let n: u64 = p.rsplit('/').next().unwrap().parse().unwrap();
                let found = list.iter_mut().find(|(x, _, _)| *x == n).unwrap();
                found.2 = text("base");
                pr(found)
            }
            ("GET", p) if p.starts_with("/repos/lea/demo/stacks?pull_request=") => {
                let n: u64 = p.rsplit('=').next().unwrap().parse().unwrap();
                let all: Vec<_> = stack.iter().map(|n| json!({ "number": n, "state": "open" })).collect();
                if stack.contains(&n) { json!([{ "number": 5, "open": true, "pull_requests": all }]) } else { json!([]) }
            }
            ("POST", "/repos/lea/demo/stacks" | "/repos/lea/demo/stacks/5/add") => {
                stack.extend(numbers());
                json!({ "number": 5 })
            }
            _ => return ("404 Not Found", json!({ "message": "Not Found" }), None),
        };
        ("200 OK", answer, None)
    }
}

fn texts(plan: &requests::StackRequests) -> Vec<requests::NewText> {
    let new = plan.requests.iter().filter(|r| r.number.is_none());
    new.map(|r| requests::NewText { branch: r.branch.clone(), title: r.title.clone(), body: r.body.clone() }).collect()
}

#[test]
fn stacked_pull_requests_merge_into_the_branch_below() {
    let r = TestRepo::new("stack-prs").with_origin();
    let c = ctx(&r);
    stack(&r, &c, "one", "main", &[("one.txt", "1\n", "One a"), ("two.txt", "1\n", "One b")]);
    stack(&r, &c, "two", "one", &[("two.txt", "2\n", "Two")]);
    r.git(&["push", "-q", "-u", "origin", "two"]);
    on_forge(&r, &c, "https://github.com/lea/demo.git", "github.com");
    let _api = forge_api();
    // `two` has a request already, into main.
    let (base, seen) = forge_stub(pulls(vec![(1, "two", "main")]));
    // SAFETY: the tests that read or write this variable take turns.
    unsafe { std::env::set_var("GIT_MANAGER_GITHUB_API", &base) };
    let asked = |what: &str| seen.lock().unwrap().iter().filter(|s| s.starts_with(what)).cloned().collect::<Vec<_>>();

    let plan = requests::look(&c, "two", &[]).unwrap();
    let shown: Vec<_> = plan.requests.iter().map(|x| (x.branch.as_str(), x.base.as_str(), x.number, x.base_now.as_deref(), x.push)).collect();
    assert_eq!(shown, [("one", "main", None, None, true), ("two", "one", Some(1), Some("main"), false)]);
    assert_eq!((plan.problem.as_deref(), plan.requests[0].body.as_str()), (None, "- One b\n- One a"));
    assert!(requests::open(&c, "two", &[], &[], false, true).unwrap_err().contains("title"));

    let done = requests::open(&c, "two", &[], &texts(&plan), false, true).unwrap();
    assert_eq!(done.problems, Vec::<String>::new());
    assert_eq!(at_origin(&r, "one"), r.git(&["rev-parse", "one"]), "pushed before its request");
    assert!(asked("POST /repos/lea/demo/pulls ")[0].contains("\"base\":\"main\""));
    assert!(asked("PATCH /repos/lea/demo/pulls/1")[0].contains("\"base\":\"one\""));
    assert!(asked("POST /repos/lea/demo/stacks ")[0].contains("[2,1]"), "bottom to top");

    // A third branch goes on top of the stack that is there; doing it twice changes nothing.
    stack(&r, &c, "three", "two", &[("three.txt", "3\n", "Three")]);
    let plan = requests::look(&c, "three", &[]).unwrap();
    requests::open(&c, "three", &[], &texts(&plan), true, true).unwrap();
    assert!(asked("POST /repos/lea/demo/stacks/5/add")[0].contains("[3]"));
    let writes = asked("POST").len() + asked("PATCH").len();
    let plan = requests::look(&c, "three", &[]).unwrap();
    assert!(plan.requests.iter().all(|x| x.number.is_some() && x.base_now.is_none() && !x.push));
    requests::open(&c, "three", &[], &[], false, true).unwrap();
    assert_eq!(asked("POST").len() + asked("PATCH").len(), writes);

    // main gets the lowest one: a sync lets the request above it merge into main.
    let st = forge::ForgeStatus {
        prs: forge::connect(&c).and_then(|(fr, client)| forge::open_requests(&client, &fr)).unwrap(),
        ..Default::default()
    };
    forge::cache::save(&c, &st);
    someone_pushes(&r, "main", "one.txt", "1\n", "One, first half");
    someone_pushes(&r, "main", "two.txt", "1\n", "One, second half");
    let p = sync::preview(&c, "three", &[]).unwrap();
    let two = p.branches.iter().find(|b| b.branch == "two").unwrap();
    assert_eq!((two.plan, two.request, two.request_base.as_deref()), (Plan::Rebased, Some(1), Some("main")));
    assert_eq!(p.branches.iter().find(|b| b.branch == "three").unwrap().request_base, None);
    let done = sync::run(&c, "three", &[], &p.basis, &["one".into()], true).unwrap();
    assert_eq!(done.problems, Vec::<String>::new());
    assert!(asked("PATCH /repos/lea/demo/pulls/1").last().unwrap().contains("\"base\":\"main\""));

    // A branch the remote has other commits of is synced first.
    someone_pushes(&r, "two", "late.txt", "l\n", "Late");
    r.git(&["fetch", "-q"]);
    let plan = requests::look(&c, "three", &[]).unwrap();
    assert!(plan.problem.as_deref().unwrap().contains("Sync the stack first"));
}

#[test]
fn stacked_merge_requests_on_gitlab_need_no_link() {
    let r = TestRepo::new("stack-mrs").with_origin();
    let c = ctx(&r);
    stack(&r, &c, "one", "main", &[("one.txt", "1\n", "One")]);
    stack(&r, &c, "two", "one", &[("two.txt", "2\n", "Two")]);
    on_forge(&r, &c, "https://gitlab.com/lea/demo.git", "gitlab.com");
    let _api = forge_api();
    let mr = |n: u64, head: &str, base: &str| {
        json!({ "iid": n, "title": head, "web_url": "u", "source_branch": head, "target_branch": base, "sha": "0",
            "draft": false, "author": { "username": "test-login" }, "source_project_id": 1, "target_project_id": 1 })
    };
    let (base, seen) = forge_stub(move |method, path, body, _, _| {
        let body: Value = json_of(body);
        match method {
            "GET" if path.contains("/merge_requests?") => ("200 OK", json!([mr(4, "two", "main")]), None),
            "POST" => ("201 Created", mr(5, body["source_branch"].as_str().unwrap(), "main"), None),
            "PUT" => ("200 OK", mr(4, "two", "one"), None),
            _ => ("404 Not Found", json!({ "message": "404" }), None),
        }
    });
    // SAFETY: the tests that read or write this variable take turns.
    unsafe { std::env::set_var("GIT_MANAGER_GITLAB_API", &base) };
    let plan = requests::look(&c, "two", &[]).unwrap();
    let done = requests::open(&c, "two", &[], &texts(&plan), false, true).unwrap();
    assert_eq!((done.problems.len(), done.message.as_str()), (0, "Stacked requests: opened 1, changed the base of 1."));
    let seen = seen.lock().unwrap();
    assert!(seen.iter().any(|s| s.starts_with("PUT /projects/lea%2Fdemo/merge_requests/4") && s.contains("\"target_branch\":\"one\"")));
    assert!(seen.iter().all(|s| !s.contains("/stacks")));
}

fn check(c: &RepoCtx, commits: &[String], command: &str, at_once: usize) -> Result<Vec<CommitCheck>, String> {
    checks::check(c, commits, command, false, at_once, &|_| {})
}

/// Passes on a commit without `bad.txt`.
const NOT_BAD: &str = "git cat-file -e HEAD:good.txt";

#[test]
fn a_stack_is_checked_once_and_a_drip_feed_stops_at_a_failing_commit() {
    let r = TestRepo::new("check-stack").with_origin();
    let contexts = Contexts::default();
    let c = contexts.get(&r.dir);
    stack(&r, &c, "low", "main", &[("good.txt", "1\n", "Good"), ("b.txt", "1\n", "Also good")]);
    r.git(&["checkout", "-q", "-b", "high"]);
    r.git(&["rm", "-q", "good.txt"]);
    r.git(&["commit", "-q", "-m", "Bad"]);
    r.commit("good.txt", "2\n", "Good again");
    nesting::set_parent(&c, "high", Some("low")).unwrap();
    let listed = stacks::commits(&c, "high", &[]).unwrap();
    let names: Vec<_> = listed.iter().map(|x| (x.subject.as_str(), x.branch.as_str())).collect();
    assert_eq!(names, [("Good", "low"), ("Also good", "low"), ("Bad", "high"), ("Good again", "high")]);
    let all: Vec<String> = listed.into_iter().map(|x| x.hash).collect();

    let told = Mutex::new(Vec::new());
    let tell = |t: Told| told.lock().unwrap().push(t);
    let done = checks::check(&c, &all, NOT_BAD, false, 3, &tell).unwrap();
    assert_eq!(done.iter().map(|x| x.state).collect::<Vec<_>>(), ["passed", "passed", "failed", "passed"]);
    let started = told.lock().unwrap().iter().filter(|t| matches!(t, Told::Started { .. })).count();
    assert_eq!(started, 4);
    assert_eq!(r.git(&["status", "--porcelain"]), "", "the work tree is left alone");

    // Kept, and not for another command.
    assert!(check(&c, &all, NOT_BAD, 1).unwrap().iter().all(|x| x.cached));
    assert!(!check(&c, &all[..1], "git --version", 1).unwrap()[0].cached);
    let known = checks::known(&c);
    assert_eq!((known.len(), known[&all[2]].state), (4, "failed"));
    let more = r.commit("c.txt", "1\n", "Not checked");
    assert_eq!(stacks::checked(&c, &[]).unwrap().untested, [more]);
    r.git(&["reset", "-q", "--hard", "HEAD~1"]);
    // A command that is not there says nothing about the commits.
    assert!(check(&c, &all, "no-such-command-m51", 2).is_err());
    assert_eq!(checks::known(&c).len(), 4);

    let queue = Queue::new(Db::app(&r.root.join("config")), contexts).without_scheduler();
    let src = queue::drip_source(&c, "high").unwrap();
    assert_eq!((src.commits.len(), src.failing.len(), src.failing[0].subject.as_str()), (4, 1, "Bad"));
    let dues = [1, 2, 3, 4];
    assert!(queue.add_drip(&c, "high", &dues, false).unwrap_err().contains("\"Bad\" failed its check"));
    // A commit that fails after the pushes were queued stops them there.
    let again = |command: &str| checks::check(&c, &all, command, true, 1, &|_| {}).unwrap();
    again("git --version");
    let queued = queue.add_drip(&c, "high", &dues, false).unwrap();
    again(NOT_BAD);
    let ran = queue.run_due(10);
    assert_eq!(ran.iter().map(|o| o.ok).collect::<Vec<_>>(), [true, true, false], "{ran:?}");
    assert!(ran[2].message.contains("\"Bad\" failed its check"));
    assert_eq!(at_origin(&r, "high"), all[1]);
    queue.cancel(&queued[2].id, true).unwrap();
    let dues = [1, 2];
    // Allowed, it goes out.
    queue.add_drip(&c, "high", &dues, true).unwrap();
    assert!(queue.run_due(10).iter().all(|o| o.ok));
    assert_eq!(at_origin(&r, "high"), all[3]);
    runs::delete_folder(&c).unwrap();
}

#[test]
fn a_lock_file_makes_a_commit_untested_with_another_version() {
    let r = TestRepo::new("check-locks");
    let c = ctx(&r);
    let one = r.commit("Cargo.toml", "[package]\nname = \"x\"\n", "With cargo");
    let first = check(&c, std::slice::from_ref(&one), "git --version", 1).unwrap();
    assert!(!first[0].cached);
    assert!(check(&c, std::slice::from_ref(&one), "git --version", 1).unwrap()[0].cached);
    // As if it had run with another cargo.
    c.cache().change(|tx| Ok(tx.execute("UPDATE commit_check SET tools = replace(tools, 'cargo=', 'cargo=0')", [])?)).unwrap();
    assert!(checks::known(&c).is_empty());
    assert!(!check(&c, &[one], "git --version", 1).unwrap()[0].cached);
    runs::delete_folder(&c).unwrap();
}

#[test]
fn the_first_failing_commit_is_found() {
    let r = TestRepo::new("bisect");
    let c = ctx(&r);
    let good = r.commit("good.txt", "1\n", "Good");
    let mut hashes = Vec::new();
    for n in 0..12 {
        if n == 7 {
            r.git(&["rm", "-q", "good.txt"]);
        }
        hashes.push(r.commit(&format!("f{n}.txt"), "x\n", &format!("Step {n}")));
    }
    r.write("a.txt", "work in progress\n");
    let marks = bisect::Marks { good: vec![good.clone()], bad: "HEAD".into(), skipped: vec![] };
    let end = bisect::run(&c, &marks, NOT_BAD, &|_| {}).unwrap();
    let found = end.found.unwrap();
    assert_eq!((found.hash.as_str(), found.subject.as_str()), (hashes[7].as_str(), "Step 7"));
    assert!(checks::known(&c).len() < 8, "not every commit was tried");
    assert_eq!(r.git(&["status", "--porcelain"]).trim(), "M a.txt", "the work tree is left alone");
    assert!(!r.dir.join(".git/BISECT_LOG").exists());

    // By hand, with one commit that cannot be judged; git's own bisect names the same commit.
    let mut at = bisect::step(&c, &marks).unwrap();
    assert_eq!(at.left, 12);
    let mut tries = 0;
    while let Some(next) = at.next.take() {
        let mut m = bisect::Marks { good: at.good, bad: at.bad, skipped: at.skipped };
        let n = hashes.iter().position(|h| *h == next.hash).unwrap();
        if n == 5 {
            m.skipped.push(next.hash);
        } else if n < 7 {
            m.good.push(next.hash);
        } else {
            m.bad = next.hash;
        }
        at = bisect::step(&c, &m).unwrap();
        tries += 1;
    }
    assert!(tries <= 6, "{tries}");
    assert_eq!(at.found.unwrap().hash, hashes[7]);

    // Skipped ones around the first bad commit leave it open.
    let open = bisect::Marks { good: vec![hashes[5].clone()], bad: hashes[8].clone(), skipped: hashes[6..8].to_vec() };
    let open = bisect::step(&c, &open).unwrap();
    assert_eq!((open.found, open.suspects.len()), (None, 3));

    let swapped = bisect::Marks { good: vec!["HEAD".into()], bad: good.clone(), skipped: vec![] };
    assert!(bisect::step(&c, &swapped).unwrap_err().contains("before the bad one"));
    let wrong = bisect::Marks { good: vec![hashes[9].clone()], ..marks };
    assert!(bisect::run(&c, &wrong, NOT_BAD, &|_| {}).unwrap_err().contains("fails on the good commit"));

    let dir = bisect::files(&c, &hashes[2]).unwrap();
    assert!(std::path::Path::new(&dir).join("f2.txt").exists() && !std::path::Path::new(&dir).join("f3.txt").exists());
    runs::delete_folder(&c).unwrap();
}
