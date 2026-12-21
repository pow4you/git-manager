//! Opening a repository from `cache.db` (backend rework, step 6): what the last run saved is
//! there before git has answered, and what changed since arrives after it.

use std::path::Path;
use std::sync::Arc;
use std::sync::atomic::{AtomicBool, AtomicUsize, Ordering};
use std::sync::mpsc::Receiver;
use std::time::Duration;

use serde_json::{Value, json};

use crate::commands::testing::{App, TestRepo, invoke};
use crate::commands::{branches, changes, history, rewrite, sync};
use crate::core::git::GitCli;
use crate::core::repo_ctx::{GitRunner, RepoCtx};
use crate::services::AppServices;
use crate::services::branches::BRANCHES;
use crate::services::history::graph;
use crate::services::sync::STASHES;

/// The commands a window calls when it opens a repository, by domain.
const READS: [(&str, &str); 5] = [
    ("branches", "list_branches"),
    ("graph", "load_graph"),
    ("status", "working_status"),
    ("operation", "operation_state"),
    ("stashes", "stash_list"),
];

fn app(config: &Path) -> App {
    App::with(
        AppServices::with_config_dir(config),
        tauri::generate_handler![
            branches::list_branches,
            history::load_graph,
            changes::working_status,
            rewrite::operation_state,
            sync::stash_list,
        ],
    )
}

/// Every read's answer, in the order of [`READS`].
fn ask(app: &App, repo: &str, since: Option<u64>) -> Vec<Value> {
    READS
        .iter()
        .map(|(_, cmd)| {
            let args = json!({ "repo": repo, "since": since, "stashes": true });
            invoke(app, cmd, args).unwrap()
        })
        .collect()
}

/// The versions told about, in the order of [`READS`].
fn told(events: &Receiver<Value>) -> Vec<u64> {
    let mut versions = vec![0; READS.len()];
    for _ in READS {
        let e = events.recv_timeout(Duration::from_secs(30)).unwrap();
        let at = READS.iter().position(|(d, _)| e["domain"] == *d).unwrap();
        versions[at] = e["version"].as_u64().unwrap();
    }
    versions
}

fn values(answers: &[Value]) -> Vec<&Value> {
    answers.iter().map(|a| &a["value"]).collect()
}

#[test]
fn a_repository_opens_with_what_the_last_run_saved() {
    let r = TestRepo::new("opening").with_origin();
    let (repo, config) = (r.path(), r.root.join("config"));
    r.write("a.txt", "stashed\n");
    r.git(&["stash", "push", "-q", "-m", "later"]);
    r.write("new.txt", "new\n");

    let first = app(&config);
    let shown = ask(&first, &repo, Some(0));
    assert!(shown.iter().all(|a| a["stale"] == false), "nothing saved");
    drop(first);

    // The next start: the same at once, and git says nothing changed.
    let second = app(&config);
    let events = second.listen("state-changed");
    let saved = ask(&second, &repo, Some(0));
    assert!(saved.iter().all(|a| a["stale"] == true));
    // The work tree row's time is when it was laid out.
    let without_time = |answers: &[Value]| {
        let mut v = answers.to_vec();
        v[1]["value"]["rows"][0]["time"] = json!(0);
        v.iter().map(|a| a["value"].clone()).collect::<Vec<_>>()
    };
    assert_eq!(without_time(&saved), without_time(&shown));
    let versions = told(&events);
    let held: Vec<_> = saved.iter().map(|a| a["version"].as_u64()).collect();
    assert_eq!(held, versions.iter().map(|v| Some(*v)).collect::<Vec<_>>());
    drop(second);

    // Changed while the app was closed: the old state first, then every part has a new version.
    r.git(&["stash", "drop", "-q"]);
    r.git(&["add", "new.txt"]);
    r.git(&["commit", "-q", "-m", "while closed"]);
    let third = app(&config);
    let events = third.listen("state-changed");
    let old = ask(&third, &repo, Some(0));
    assert_eq!(without_time(&old), without_time(&saved));
    let versions = told(&events);
    for ((domain, cmd), (version, old)) in READS.iter().zip(versions.iter().zip(&old)) {
        let args = json!({ "repo": repo, "since": version, "stashes": true });
        let new = invoke(&third, cmd, args).unwrap();
        assert_eq!(new["stale"], false, "{domain}");
        assert_eq!(new["version"].as_u64(), Some(*version), "{domain}");
        assert_ne!(new["value"], old["value"], "{domain}");
    }
    // And that is what git says.
    let now = ask(&third, &repo, None);
    assert_eq!(now[1]["value"]["rows"][0]["subject"], "while closed");
    assert_eq!(now[2]["value"], json!([]));
    assert_eq!(now[4]["value"], json!([]));
}

#[test]
fn after_an_action_the_window_never_gets_the_saved_answer() {
    let r = TestRepo::new("opening-actions");
    let app = app(&r.root.join("config"));
    let repo = r.path();
    ask(&app, &repo, Some(0));
    for i in 0..3 {
        r.commit("a.txt", &format!("{i}\n"), &format!("commit {i}"));
        r.git(&["branch", &format!("b{i}")]);
        r.write("a.txt", "changed\n");
        let now = ask(&app, &repo, None);
        assert_eq!(now[0]["value"]["headHash"], r.git(&["rev-parse", "HEAD"]));
        let branches = now[0]["value"]["branches"].as_array().unwrap().len();
        assert_eq!(branches, 2 + i);
        assert_eq!(now[1]["value"]["rows"][0]["hash"], graph::WORK_TREE);
        assert_eq!(now[1]["value"]["rows"][1]["subject"], format!("commit {i}"));
        assert_eq!(now[2]["value"][0]["path"], "a.txt");
        assert!(now.iter().all(|a| a["stale"] == false));
        r.git(&["checkout", "-q", "a.txt"]);
        let clean = ask(&app, &repo, None);
        assert_ne!(values(&clean)[1]["rows"][0]["hash"], graph::WORK_TREE);
    }
}

/// The real git, counted, or none at all.
#[derive(Default)]
struct Counted {
    git: GitCli,
    calls: AtomicUsize,
    /// Every call waits here for ever.
    stuck: AtomicBool,
}

impl Counted {
    fn count(&self) {
        self.calls.fetch_add(1, Ordering::Relaxed);
        while self.stuck.load(Ordering::Relaxed) {
            std::thread::sleep(Duration::from_millis(5));
        }
    }
}

impl GitRunner for Counted {
    fn run_raw(&self, repo: &Path, args: &[&str]) -> Result<Vec<u8>, String> {
        self.count();
        self.git.run_raw(repo, args)
    }

    fn run_env(&self, repo: &Path, args: &[&str], env: &[(&str, &str)]) -> Result<String, String> {
        self.count();
        self.git.run_env(repo, args, env)
    }

    fn run_with_input(&self, repo: &Path, args: &[&str], input: &[u8]) -> Result<String, String> {
        self.count();
        self.git.run_with_input(repo, args, input)
    }

    fn run_with_input_raw(
        &self,
        repo: &Path,
        args: &[&str],
        input: &[u8],
    ) -> Result<Vec<u8>, String> {
        self.count();
        self.git.run_with_input_raw(repo, args, input)
    }

    fn run_with_input_env(
        &self,
        repo: &Path,
        args: &[&str],
        input: &[u8],
        env: &[(&str, &str)],
    ) -> Result<String, String> {
        self.count();
        self.git.run_with_input_env(repo, args, input, env)
    }

    fn run_status(&self, repo: &Path, args: &[&str]) -> Result<(i32, String), String> {
        self.count();
        self.git.run_status(repo, args)
    }

    fn run_progress_cancel(
        &self,
        repo: &Path,
        args: &[&str],
        on_line: &mut dyn FnMut(&str),
        cancel: &AtomicBool,
    ) -> Result<(), String> {
        self.count();
        self.git.run_progress_cancel(repo, args, on_line, cancel)
    }
}

#[test]
fn saved_answers_need_no_git() {
    let r = TestRepo::new("opening-no-git").with_origin();
    let git = Arc::new(Counted::default());
    let ctx = RepoCtx::with_runner(&r.dir, git.clone());
    let page = |since| {
        let want = graph::PAGE;
        let request = graph::Request {
            want,
            ..Default::default()
        };
        graph::answer(&ctx, &request, &Default::default(), since).unwrap()
    };
    let first = page(None);
    BRANCHES.answer(&ctx, None).unwrap();
    STASHES.answer(&ctx, None).unwrap();

    // No ref moved: the branches and stashes are known, and the graph asks for the work tree.
    let before = git.calls.load(Ordering::Relaxed);
    BRANCHES.answer(&ctx, None).unwrap();
    STASHES.answer(&ctx, None).unwrap();
    assert_eq!(git.calls.load(Ordering::Relaxed), before);
    assert_eq!(page(None).value.key, first.value.key);
    assert_eq!(git.calls.load(Ordering::Relaxed), before + 1);

    // Git does not answer at all: the saved graph is there, stale.
    git.stuck.store(true, Ordering::Relaxed);
    let saved = page(Some(0));
    git.stuck.store(false, Ordering::Relaxed);
    assert!(saved.stale);
    assert_eq!(saved.value.key, first.value.key);
    assert_eq!(saved.value.rows.len(), 1);
}

#[test]
fn work_on_a_detached_head_is_kept_also_when_no_ref_moved() {
    let r = TestRepo::new("opening-detached");
    let ctx = RepoCtx::open(&r.dir);
    r.git(&["switch", "-q", "--detach"]);
    r.commit("a.txt", "two\n", "on no branch");
    for _ in 0..3 {
        // Another action runs, so nothing is kept yet.
        std::thread::scope(|s| {
            let lane = ctx.write_lane();
            let read = s.spawn(|| BRANCHES.now(&ctx).unwrap().value.detached_work);
            assert_eq!(read.join().unwrap(), 1);
            drop(lane);
        });
        r.git(&["for-each-ref", "refs/git-manager"]);
    }
    assert_eq!(r.git(&["for-each-ref", "refs/git-manager"]), "");
    BRANCHES.now(&ctx).unwrap();
    assert_ne!(r.git(&["for-each-ref", "refs/git-manager"]), "");
}
