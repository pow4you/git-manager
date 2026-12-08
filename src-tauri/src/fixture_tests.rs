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
    let status = crate::changes::status(&repo).unwrap();
    let diffs: std::collections::HashMap<String, crate::changes::FileDiff> = status
        .iter()
        .map(|f| (f.path.clone(), crate::changes::file_diff(&repo, &f.path, f.untracked).unwrap()))
        .collect();
    let json = serde_json::json!({
        "status": status,
        "diffs": diffs,
        "repo": repo.to_string_lossy().replace('\\', "/"),
        "branches": info,
        "graph": g,
        "details": details,
        "candidates": candidates,
    });
    std::fs::write(out, serde_json::to_string_pretty(&json).unwrap()).unwrap();
}

// ---- M2: status, line staging, commit ----

use crate::changes;

fn plain_repo() -> Fixture {
    let n = COUNTER.fetch_add(1, Ordering::SeqCst);
    let root = std::env::temp_dir().join(format!("git-manager-test-{}-{n}", std::process::id()));
    let _ = std::fs::remove_dir_all(&root);
    let work = root.join("work");
    std::fs::create_dir_all(&work).unwrap();
    sh(&work, &["init", "-q", "-b", "main"]);
    sh(&work, &["config", "core.autocrlf", "false"]);
    std::fs::write(work.join("f.txt"), "1\n2\n3\n4\n5\n6\n7\n8\n9\n10\n11\n12\n13\n14\n15\n").unwrap();
    std::fs::write(work.join("gone.txt"), "x\ny\nz\n").unwrap();
    sh(&work, &["add", "."]);
    sh(&work, &["commit", "-q", "-m", "base"]);
    Fixture { root, work }
}

fn cached(f: &Fixture, path: &str) -> String {
    sh(&f.work, &["show", &format!(":{path}")])
}

fn select_changes(hunk: &changes::Hunk, idx: usize, pred: impl Fn(&changes::DiffLine) -> bool) -> changes::Selection {
    changes::Selection {
        hunk: idx,
        id: hunk.id.clone(),
        lines: hunk
            .lines
            .iter()
            .enumerate()
            .filter(|(_, l)| l.kind != ' ' && pred(l))
            .map(|(i, _)| i)
            .collect(),
    }
}

#[test]
fn status_reports_partial_untracked_and_deleted() {
    let f = plain_repo();
    std::fs::write(f.work.join("f.txt"), "1\nTWO\n3\n4\n5\n6\n7\n8\n9\n10\n11\n12\n13\n14\n15\n").unwrap();
    sh(&f.work, &["add", "f.txt"]);
    std::fs::write(f.work.join("f.txt"), "1\nTWO\n3\n4\n5\n6\n7\n8\n9\n10\n11\n12\n13\n14\nFIFTEEN\n").unwrap();
    std::fs::write(f.work.join("new file.txt"), "hello\n").unwrap();
    std::fs::remove_file(f.work.join("gone.txt")).unwrap();
    let st = changes::status(&f.work).unwrap();
    let get = |p: &str| st.iter().find(|s| s.path == p).unwrap();
    assert_eq!(get("f.txt").staged, "partial");
    assert!(get("new file.txt").untracked);
    assert_eq!(get("gone.txt").worktree, "D");
    assert_eq!(get("gone.txt").staged, "none");
}

#[test]
fn stage_and_unstage_single_lines_across_hunks() {
    let f = plain_repo();
    // Two hunks: line 2 and line 14 changed.
    std::fs::write(f.work.join("f.txt"), "1\nTWO\n3\n4\n5\n6\n7\n8\n9\n10\n11\n12\n13\nFOURTEEN\n15\n").unwrap();
    let d = changes::file_diff(&f.work, "f.txt", false).unwrap();
    assert_eq!(d.unstaged.hunks.len(), 2);
    assert!(d.line_staging);

    // Stage only the "+FOURTEEN" line of hunk 2 (keep "-14" unstaged): index gets both 14 and FOURTEEN.
    let sel = select_changes(&d.unstaged.hunks[1], 1, |l| l.text == "FOURTEEN");
    changes::apply_lines(&f.work, "f.txt", false, "unstaged", &[sel]).unwrap();
    assert!(cached(&f, "f.txt").contains("13\n14\nFOURTEEN\n15"));

    // Stage all of hunk 1 and the rest of hunk 2 in one call.
    let d = changes::file_diff(&f.work, "f.txt", false).unwrap();
    let sels: Vec<_> = d.unstaged.hunks.iter().enumerate().map(|(i, h)| select_changes(h, i, |_| true)).collect();
    changes::apply_lines(&f.work, "f.txt", false, "unstaged", &sels).unwrap();
    assert_eq!(cached(&f, "f.txt"), std::fs::read_to_string(f.work.join("f.txt")).unwrap().trim_end());

    // Unstage only the "-2" removal: the index keeps line 2 next to TWO.
    let d = changes::file_diff(&f.work, "f.txt", false).unwrap();
    assert!(d.unstaged.hunks.is_empty());
    let sel = select_changes(&d.staged.hunks[0], 0, |l| l.kind == '-');
    changes::apply_lines(&f.work, "f.txt", false, "staged", &[sel]).unwrap();
    assert!(cached(&f, "f.txt").starts_with("1\n2\nTWO\n3"));
}

#[test]
fn partially_stage_untracked_file() {
    let f = plain_repo();
    std::fs::write(f.work.join("new.ts"), "a\nb\nc\n").unwrap();
    let d = changes::file_diff(&f.work, "new.ts", true).unwrap();
    let h = &d.unstaged.hunks[0];
    assert_eq!(h.header, "@@ -0,0 +1,3 @@");
    let sel = select_changes(h, 0, |l| l.text != "b");
    changes::apply_lines(&f.work, "new.ts", true, "unstaged", &[sel]).unwrap();
    assert_eq!(cached(&f, "new.ts"), "a\nc");
    let st = changes::status(&f.work).unwrap();
    assert_eq!(st.iter().find(|s| s.path == "new.ts").unwrap().staged, "partial");

    // Unstaging everything again leaves an empty new file in the index, not an error.
    let d = changes::file_diff(&f.work, "new.ts", false).unwrap();
    let sel = select_changes(&d.staged.hunks[0], 0, |_| true);
    changes::apply_lines(&f.work, "new.ts", false, "staged", &[sel]).unwrap();
}

#[test]
fn partially_stage_a_deletion() {
    let f = plain_repo();
    std::fs::remove_file(f.work.join("gone.txt")).unwrap();
    let d = changes::file_diff(&f.work, "gone.txt", false).unwrap();
    let sel = select_changes(&d.unstaged.hunks[0], 0, |l| l.text == "y");
    changes::apply_lines(&f.work, "gone.txt", false, "unstaged", &[sel]).unwrap();
    assert_eq!(cached(&f, "gone.txt"), "x\nz");
}

#[test]
fn line_staging_with_crlf_files() {
    let f = plain_repo();
    std::fs::write(f.work.join("w.txt"), "a\r\nb\r\nc\r\n").unwrap();
    sh(&f.work, &["add", "w.txt"]);
    sh(&f.work, &["commit", "-q", "-m", "crlf"]);
    std::fs::write(f.work.join("w.txt"), "a\r\nB\r\nc\r\nd\r\n").unwrap();
    let d = changes::file_diff(&f.work, "w.txt", false).unwrap();
    let sel = select_changes(&d.unstaged.hunks[0], 0, |l| l.text == "d\r");
    changes::apply_lines(&f.work, "w.txt", false, "unstaged", &[sel]).unwrap();
    // `sh` trims the CRLF after the last line.
    assert_eq!(cached(&f, "w.txt"), "a\r\nb\r\nc\r\nd");
}

#[test]
fn stale_selection_is_refused() {
    let f = plain_repo();
    std::fs::write(f.work.join("f.txt"), "1\nTWO\n3\n4\n5\n6\n7\n8\n9\n10\n11\n12\n13\n14\n15\n").unwrap();
    let d = changes::file_diff(&f.work, "f.txt", false).unwrap();
    let sel = select_changes(&d.unstaged.hunks[0], 0, |_| true);
    std::fs::write(f.work.join("f.txt"), "ONE\nTWO\n3\n4\n5\n6\n7\n8\n9\n10\n11\n12\n13\n14\n15\n").unwrap();
    let err = changes::apply_lines(&f.work, "f.txt", false, "unstaged", &[sel]).unwrap_err();
    assert!(err.contains("changed since"), "{err}");
    assert_eq!(cached(&f, "f.txt"), "1\n2\n3\n4\n5\n6\n7\n8\n9\n10\n11\n12\n13\n14\n15");
}

#[test]
fn stage_files_and_commit() {
    let f = plain_repo();
    std::fs::write(f.work.join("a.txt"), "a\n").unwrap();
    std::fs::remove_file(f.work.join("gone.txt")).unwrap();
    changes::stage_files(&f.work, &["a.txt".into(), "gone.txt".into()]).unwrap();
    let st = changes::status(&f.work).unwrap();
    assert!(st.iter().all(|s| s.staged == "all"), "{st:?}");
    changes::unstage_files(&f.work, &["a.txt".into()]).unwrap();
    assert!(changes::status(&f.work).unwrap().iter().any(|s| s.path == "a.txt" && s.untracked));
    assert!(changes::commit(&f.work, "  ").is_err());
    let hash = changes::commit(&f.work, "Remove gone.txt\n\nNo longer needed.").unwrap();
    assert_eq!(sh(&f.work, &["rev-parse", "HEAD"]), hash);
    assert_eq!(sh(&f.work, &["log", "-1", "--format=%s%n%b"]), "Remove gone.txt\nNo longer needed.");
}
