//! Integration tests against throwaway repositories in the temp dir.
//! A local bare repository plays the remote, so nothing leaves the machine.

use std::path::{Path, PathBuf};
use std::process::Command;
use std::sync::atomic::{AtomicU32, Ordering};

use crate::{branches, cleanup, graph};

static COUNTER: AtomicU32 = AtomicU32::new(0);

struct Fixture {
    root: PathBuf,
    work: PathBuf,
}

impl Drop for Fixture {
    fn drop(&mut self) {
        let _ = std::fs::remove_dir_all(&self.root);
    }
}

fn sh(dir: &Path, args: &[&str]) -> String {
    sh_env(dir, args, &[])
}

fn sh_env(dir: &Path, args: &[&str], env: &[(&str, &str)]) -> String {
    let out = Command::new("git")
        .current_dir(dir)
        .args(args)
        .envs(env.iter().copied())
        .env("GIT_AUTHOR_NAME", "Test")
        .env("GIT_AUTHOR_EMAIL", "test@example.invalid")
        .env("GIT_COMMITTER_NAME", "Test")
        .env("GIT_COMMITTER_EMAIL", "test@example.invalid")
        .output()
        .expect("git runs");
    assert!(
        out.status.success(),
        "git {:?} failed: {}",
        args,
        String::from_utf8_lossy(&out.stderr)
    );
    String::from_utf8_lossy(&out.stdout).trim().to_string()
}

fn commit(dir: &Path, file: &str, msg: &str) {
    std::fs::write(dir.join(file), msg).unwrap();
    sh(dir, &["add", file]);
    sh(dir, &["commit", "-q", "-m", msg]);
}

/// main with two merged feature branches (merge commits), one unmerged local branch,
/// one stale unmerged remote branch, one merged remote branch.
fn fixture() -> Fixture {
    let n = COUNTER.fetch_add(1, Ordering::SeqCst);
    let root = std::env::temp_dir().join(format!("git-manager-test-{}-{n}", std::process::id()));
    let _ = std::fs::remove_dir_all(&root);
    std::fs::create_dir_all(&root).unwrap();
    let origin = root.join("origin.git");
    let work = root.join("work");
    sh(&root, &["init", "-q", "--bare", "-b", "main", origin.to_str().unwrap()]);
    sh(&root, &["clone", "-q", origin.to_str().unwrap(), work.to_str().unwrap()]);
    sh(&work, &["checkout", "-q", "-b", "main"]);
    commit(&work, "a.txt", "initial");
    sh(&work, &["push", "-q", "-u", "origin", "main"]);
    sh(&work, &["remote", "set-head", "origin", "main"]);

    for name in ["feature/search", "feature/footer"] {
        sh(&work, &["checkout", "-q", "-b", name, "main"]);
        commit(&work, &format!("{}.txt", name.replace('/', "-")), name);
        sh(&work, &["push", "-q", "origin", name]);
        sh(&work, &["checkout", "-q", "main"]);
        sh(&work, &["merge", "-q", "--no-ff", "-m", &format!("Merge {name}"), name]);
    }
    sh(&work, &["push", "-q", "origin", "main"]);

    sh(&work, &["checkout", "-q", "-b", "wip", "main"]);
    commit(&work, "wip.txt", "unmerged work");

    sh(&work, &["checkout", "-q", "-b", "snyk-upgrade-1", "main~1"]);
    std::fs::write(work.join("dep.txt"), "old").unwrap();
    sh(&work, &["add", "dep.txt"]);
    let old = [("GIT_COMMITTER_DATE", "2024-01-01T00:00:00"), ("GIT_AUTHOR_DATE", "2024-01-01T00:00:00")];
    sh_env(&work, &["commit", "-q", "-m", "upgrade dep"], &old);
    sh(&work, &["push", "-q", "origin", "snyk-upgrade-1"]);
    sh(&work, &["checkout", "-q", "main"]);
    sh(&work, &["branch", "-q", "-D", "snyk-upgrade-1"]);

    Fixture { root, work }
}

fn now() -> i64 {
    std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .unwrap()
        .as_secs() as i64
}

#[test]
fn branches_report_merged_and_default() {
    let f = fixture();
    let info = branches::list(&f.work).unwrap();
    assert_eq!(info.default_branch.as_deref(), Some("main"));
    assert_eq!(info.default_remote_branch.as_deref(), Some("origin/main"));
    assert_eq!(info.head.as_deref(), Some("main"));
    let get = |name: &str| info.branches.iter().find(|b| b.name == name).unwrap();
    assert!(get("feature/search").merged);
    assert!(get("origin/feature/footer").merged);
    assert!(!get("wip").merged);
    assert!(!get("origin/snyk-upgrade-1").merged);
    assert_eq!(get("origin/snyk-upgrade-1").remote.as_deref(), Some("origin"));
    assert_eq!(get("origin/snyk-upgrade-1").branch, "snyk-upgrade-1");
    assert!(info.branches.iter().all(|b| b.name != "origin/HEAD" && b.name != "origin"));
}

#[test]
fn cleanup_lists_merged_preselected_and_stale_unselected() {
    let f = fixture();
    let c = cleanup::candidates(&f.work, 90, now()).unwrap();
    let names: Vec<(&str, &str, bool)> = c
        .candidates
        .iter()
        .map(|c| (c.name.as_str(), c.reason.as_str(), c.preselect))
        .collect();
    assert_eq!(
        names,
        vec![
            ("feature/footer", "merged", true),
            ("feature/search", "merged", true),
            ("origin/feature/footer", "merged", true),
            ("origin/feature/search", "merged", true),
            ("origin/snyk-upgrade-1", "stale", false),
        ]
    );
    assert_eq!(c.merged_into.as_deref(), Some("origin/main"));
}

#[test]
fn delete_and_restore_round_trip() {
    let f = fixture();
    let c = cleanup::candidates(&f.work, 90, now()).unwrap();
    let targets: Vec<cleanup::Target> = c.candidates.iter().map(|c| c.target.clone()).collect();
    let outcomes = cleanup::delete(&f.work, &targets);
    assert!(outcomes.iter().all(|o| o.ok), "{outcomes:?}");
    let remote_heads = sh(&f.work, &["ls-remote", "--heads", "origin"]);
    assert!(remote_heads.contains("refs/heads/main"));
    assert!(!remote_heads.contains("feature/") && !remote_heads.contains("snyk"));
    assert!(sh(&f.work, &["branch", "--list", "feature/*"]).is_empty());

    for t in &targets {
        cleanup::restore(&f.work, t).unwrap();
    }
    let remote_heads = sh(&f.work, &["ls-remote", "--heads", "origin"]);
    assert!(remote_heads.contains("feature/search") && remote_heads.contains("snyk-upgrade-1"));
    assert!(sh(&f.work, &["branch", "--list", "feature/*"]).contains("feature/footer"));
}

#[test]
fn delete_refuses_unmerged_and_moved_branches() {
    let f = fixture();
    let wip = sh(&f.work, &["rev-parse", "wip"]);
    let unmerged = cleanup::Target {
        kind: "local".into(),
        remote: None,
        branch: "wip".into(),
        hash: wip,
    };
    let stale_hash = sh(&f.work, &["rev-parse", "main"]); // not the real tip of feature/search
    let moved = cleanup::Target {
        kind: "local".into(),
        remote: None,
        branch: "feature/search".into(),
        hash: stale_hash.clone(),
    };
    let moved_remote = cleanup::Target {
        kind: "remote".into(),
        remote: Some("origin".into()),
        branch: "feature/search".into(),
        hash: stale_hash,
    };
    let outcomes = cleanup::delete(&f.work, &[unmerged, moved, moved_remote]);
    assert!(outcomes.iter().all(|o| !o.ok), "{outcomes:?}");
    assert!(sh(&f.work, &["branch", "--list", "wip"]).contains("wip"));
    assert!(sh(&f.work, &["ls-remote", "--heads", "origin"]).contains("feature/search"));
}

#[test]
fn graph_lays_out_fixture_history() {
    let f = fixture();
    let g = graph::load(&f.work, 5000).unwrap();
    // initial, 2 feature commits, 2 merges, wip, snyk upgrade
    assert_eq!(g.rows.len(), 7);
    assert!(!g.truncated);
    assert!(g.max_cols >= 2);
    let merges = g.rows.iter().filter(|r| r.parents.len() == 2).count();
    assert_eq!(merges, 2);
    let main_row = g.rows.iter().find(|r| r.refs.iter().any(|l| l.name == "main")).unwrap();
    assert!(main_row.refs.iter().any(|l| l.kind == "head"));
    assert!(main_row.refs.iter().any(|l| l.name == "origin/main" && l.kind == "remote"));
    let last = g.rows.last().unwrap();
    assert_eq!(last.subject, "initial");
    assert!(last.bottom.is_empty());

    let truncated = graph::load(&f.work, 3).unwrap();
    assert_eq!(truncated.rows.len(), 3);
    assert!(truncated.truncated);

    let detail = graph::detail(&f.work, &main_row.hash).unwrap();
    assert_eq!(detail.parents.len(), 2);
    assert_eq!(detail.files.len(), 1);
    assert_eq!(detail.files[0].path, "feature-footer.txt");
}

/// Writes real backend output for a repo to JSON so the UI can run in a plain browser
/// (see `src/dev/mock-ipc.ts`). Run with:
/// `DUMP_REPO=<path> DUMP_OUT=<file> cargo test dump_ui_fixture -- --ignored`
#[test]
#[ignore]
fn dump_ui_fixture() {
    let repo = PathBuf::from(std::env::var("DUMP_REPO").expect("DUMP_REPO"));
    let out = std::env::var("DUMP_OUT").expect("DUMP_OUT");
    let info = branches::list(&repo).unwrap();
    let g = graph::load(&repo, 5000).unwrap();
    let details: std::collections::HashMap<String, graph::CommitDetail> = g
        .rows
        .iter()
        .map(|r| (r.hash.clone(), graph::detail(&repo, &r.hash).unwrap()))
        .collect();
    let candidates = cleanup::candidates(&repo, 90, now()).unwrap();
    let json = serde_json::json!({
        "repo": repo.to_string_lossy().replace('\\', "/"),
        "branches": info,
        "graph": g,
        "details": details,
        "candidates": candidates,
    });
    std::fs::write(out, serde_json::to_string_pretty(&json).unwrap()).unwrap();
}
