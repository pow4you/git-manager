//! Integration tests against throwaway repositories in the temp dir.
//! A local bare repository plays the remote, so nothing leaves the machine.

use std::path::{Path, PathBuf};
use std::process::Command;
use std::sync::atomic::{AtomicU32, Ordering};

use crate::{branches, cleanup, github, graph, merge, profiles, resplit, undo};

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
    sh(
        &root,
        &[
            "init",
            "-q",
            "--bare",
            "-b",
            "main",
            origin.to_str().unwrap(),
        ],
    );
    sh(
        &root,
        &[
            "clone",
            "-q",
            origin.to_str().unwrap(),
            work.to_str().unwrap(),
        ],
    );
    sh(&work, &["checkout", "-q", "-b", "main"]);
    commit(&work, "a.txt", "initial");
    sh(&work, &["push", "-q", "-u", "origin", "main"]);
    sh(&work, &["remote", "set-head", "origin", "main"]);

    for name in ["feature/search", "feature/footer"] {
        sh(&work, &["checkout", "-q", "-b", name, "main"]);
        commit(&work, &format!("{}.txt", name.replace('/', "-")), name);
        sh(&work, &["push", "-q", "origin", name]);
        sh(&work, &["checkout", "-q", "main"]);
        sh(
            &work,
            &[
                "merge",
                "-q",
                "--no-ff",
                "-m",
                &format!("Merge {name}"),
                name,
            ],
        );
    }
    sh(&work, &["push", "-q", "origin", "main"]);

    sh(&work, &["checkout", "-q", "-b", "wip", "main"]);
    commit(&work, "wip.txt", "unmerged work");

    sh(&work, &["checkout", "-q", "-b", "snyk-upgrade-1", "main~1"]);
    std::fs::write(work.join("dep.txt"), "old").unwrap();
    sh(&work, &["add", "dep.txt"]);
    let old = [
        ("GIT_COMMITTER_DATE", "2024-01-01T00:00:00"),
        ("GIT_AUTHOR_DATE", "2024-01-01T00:00:00"),
    ];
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
    assert_eq!(
        get("origin/snyk-upgrade-1").remote.as_deref(),
        Some("origin")
    );
    assert_eq!(get("origin/snyk-upgrade-1").branch, "snyk-upgrade-1");
    assert!(
        info.branches
            .iter()
            .all(|b| b.name != "origin/HEAD" && b.name != "origin")
    );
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
    let main_row = g
        .rows
        .iter()
        .find(|r| r.refs.iter().any(|l| l.name == "main"))
        .unwrap();
    assert!(main_row.refs.iter().any(|l| l.kind == "head"));
    assert!(
        main_row
            .refs
            .iter()
            .any(|l| l.name == "origin/main" && l.kind == "remote")
    );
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
        .map(|f| {
            (
                f.path.clone(),
                crate::changes::file_diff(&repo, &f.path, f.untracked).unwrap(),
            )
        })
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
    std::fs::write(
        work.join("f.txt"),
        "1\n2\n3\n4\n5\n6\n7\n8\n9\n10\n11\n12\n13\n14\n15\n",
    )
    .unwrap();
    std::fs::write(work.join("gone.txt"), "x\ny\nz\n").unwrap();
    sh(&work, &["add", "."]);
    sh(&work, &["commit", "-q", "-m", "base"]);
    Fixture { root, work }
}

fn cached(f: &Fixture, path: &str) -> String {
    sh(&f.work, &["show", &format!(":{path}")])
}

fn select_changes(
    hunk: &changes::Hunk,
    idx: usize,
    pred: impl Fn(&changes::DiffLine) -> bool,
) -> changes::Selection {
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
    std::fs::write(
        f.work.join("f.txt"),
        "1\nTWO\n3\n4\n5\n6\n7\n8\n9\n10\n11\n12\n13\n14\n15\n",
    )
    .unwrap();
    sh(&f.work, &["add", "f.txt"]);
    std::fs::write(
        f.work.join("f.txt"),
        "1\nTWO\n3\n4\n5\n6\n7\n8\n9\n10\n11\n12\n13\n14\nFIFTEEN\n",
    )
    .unwrap();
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
    std::fs::write(
        f.work.join("f.txt"),
        "1\nTWO\n3\n4\n5\n6\n7\n8\n9\n10\n11\n12\n13\nFOURTEEN\n15\n",
    )
    .unwrap();
    let d = changes::file_diff(&f.work, "f.txt", false).unwrap();
    assert_eq!(d.unstaged.hunks.len(), 2);
    assert!(d.line_staging);

    // Stage only the "+FOURTEEN" line of hunk 2 (keep "-14" unstaged): index gets both 14 and FOURTEEN.
    let sel = select_changes(&d.unstaged.hunks[1], 1, |l| l.text == "FOURTEEN");
    changes::apply_lines(&f.work, "f.txt", false, "unstaged", &[sel]).unwrap();
    assert!(cached(&f, "f.txt").contains("13\n14\nFOURTEEN\n15"));

    // Stage all of hunk 1 and the rest of hunk 2 in one call.
    let d = changes::file_diff(&f.work, "f.txt", false).unwrap();
    let sels: Vec<_> = d
        .unstaged
        .hunks
        .iter()
        .enumerate()
        .map(|(i, h)| select_changes(h, i, |_| true))
        .collect();
    changes::apply_lines(&f.work, "f.txt", false, "unstaged", &sels).unwrap();
    assert_eq!(
        cached(&f, "f.txt"),
        std::fs::read_to_string(f.work.join("f.txt"))
            .unwrap()
            .trim_end()
    );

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
    assert_eq!(
        st.iter().find(|s| s.path == "new.ts").unwrap().staged,
        "partial"
    );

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
    std::fs::write(
        f.work.join("f.txt"),
        "1\nTWO\n3\n4\n5\n6\n7\n8\n9\n10\n11\n12\n13\n14\n15\n",
    )
    .unwrap();
    let d = changes::file_diff(&f.work, "f.txt", false).unwrap();
    let sel = select_changes(&d.unstaged.hunks[0], 0, |_| true);
    std::fs::write(
        f.work.join("f.txt"),
        "ONE\nTWO\n3\n4\n5\n6\n7\n8\n9\n10\n11\n12\n13\n14\n15\n",
    )
    .unwrap();
    let err = changes::apply_lines(&f.work, "f.txt", false, "unstaged", &[sel]).unwrap_err();
    assert!(err.contains("changed since"), "{err}");
    assert_eq!(
        cached(&f, "f.txt"),
        "1\n2\n3\n4\n5\n6\n7\n8\n9\n10\n11\n12\n13\n14\n15"
    );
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
    assert!(
        changes::status(&f.work)
            .unwrap()
            .iter()
            .any(|s| s.path == "a.txt" && s.untracked)
    );
    assert!(changes::commit(&f.work, "  ").is_err());
    let hash = changes::commit(&f.work, "Remove gone.txt\n\nNo longer needed.").unwrap();
    assert_eq!(sh(&f.work, &["rev-parse", "HEAD"]), hash);
    assert_eq!(
        sh(&f.work, &["log", "-1", "--format=%s%n%b"]),
        "Remove gone.txt\nNo longer needed."
    );
}

// ---- M3: reshape, split, undo ----

use crate::reshape::{self, Step};

/// main: base. mixed: c1 search (uses helper), c2 helper + footer fix, c3 underline.
fn mixed_repo() -> (Fixture, [String; 3]) {
    let f = plain_repo();
    std::fs::write(f.work.join("footer.txt"), "footer\n").unwrap();
    std::fs::write(f.work.join("underline.txt"), "underline\n").unwrap();
    sh(&f.work, &["add", "."]);
    sh(&f.work, &["commit", "-q", "-m", "more base"]);
    sh(&f.work, &["checkout", "-q", "-b", "mixed"]);
    std::fs::write(f.work.join("search.ts"), "import { h } from './helper';\n").unwrap();
    sh(&f.work, &["add", "."]);
    sh(&f.work, &["commit", "-q", "-m", "Search box using helper"]);
    std::fs::write(f.work.join("helper.ts"), "export const h = 1;\n").unwrap();
    std::fs::write(f.work.join("footer.txt"), "footer fixed\n").unwrap();
    sh(&f.work, &["add", "."]);
    sh(&f.work, &["commit", "-q", "-m", "Helper plus footer fix"]);
    std::fs::write(f.work.join("underline.txt"), "underline tweaked\n").unwrap();
    sh(&f.work, &["add", "."]);
    sh(&f.work, &["commit", "-q", "-m", "Underline tweak"]);
    let h = |r: &str| sh(&f.work, &["rev-parse", r]);
    let hashes = [h("HEAD~2"), h("HEAD~1"), h("HEAD")];
    (f, hashes)
}

fn subjects(f: &Fixture) -> Vec<String> {
    sh(&f.work, &["log", "--reverse", "--format=%s", "main..HEAD"])
        .lines()
        .map(str::to_string)
        .collect()
}

fn st(hash: &str, action: &str, message: Option<&str>) -> Step {
    Step {
        hash: hash.into(),
        action: action.into(),
        message: message.map(str::to_string),
    }
}

#[test]
fn reshape_reorders_rewords_drops_and_undoes() {
    let (f, [c1, c2, c3]) = mixed_repo();
    let tip = sh(&f.work, &["rev-parse", "HEAD"]);
    let plan = reshape::load_plan(&f.work, None).unwrap();
    assert_eq!(plan.branch, "mixed");
    assert_eq!(
        plan.commits
            .iter()
            .map(|c| c.hash.clone())
            .collect::<Vec<_>>(),
        vec![c1.clone(), c2.clone(), c3.clone()]
    );

    let steps = [
        st(&c2, "reword", Some("Add helper and fix footer")),
        st(&c1, "pick", None),
        st(&c3, "drop", None),
    ];
    let s = reshape::apply(&f.work, "mixed", &plan.base, &steps, "Reshape mixed").unwrap();
    assert_eq!(s.kind, "none");
    assert_eq!(
        subjects(&f),
        vec!["Add helper and fix footer", "Search box using helper"]
    );
    assert_eq!(
        std::fs::read_to_string(f.work.join("underline.txt")).unwrap(),
        "underline\n"
    );
    assert_eq!(s.undo.as_deref(), Some("Reshape mixed"));

    crate::undo::undo_last(&f.work).unwrap();
    assert_eq!(sh(&f.work, &["rev-parse", "HEAD"]), tip);
    assert!(reshape::state(&f.work).unwrap().undo.is_none());
}

#[test]
fn reshape_squashes_with_combined_message() {
    let (f, [c1, c2, c3]) = mixed_repo();
    let plan = reshape::load_plan(&f.work, None).unwrap();
    let steps = [
        st(&c1, "pick", Some("Search with helper\n\nCombined.")),
        st(&c2, "squash", None),
        st(&c3, "pick", None),
    ];
    reshape::apply(&f.work, "mixed", &plan.base, &steps, "Squash").unwrap();
    assert_eq!(subjects(&f), vec!["Search with helper", "Underline tweak"]);
    assert_eq!(
        sh(&f.work, &["log", "-1", "--format=%b", "HEAD~1"]),
        "Combined."
    );
    let files = sh(&f.work, &["show", "--name-only", "--format=", "HEAD~1"]);
    assert!(
        files.contains("helper.ts") && files.contains("search.ts") && files.contains("footer.txt")
    );
}

#[test]
fn reshape_splits_a_commit_in_parts() {
    let (f, [c1, c2, c3]) = mixed_repo();
    let tip = sh(&f.work, &["rev-parse", "HEAD"]);
    let plan = reshape::load_plan(&f.work, None).unwrap();
    let steps = [
        st(&c1, "pick", None),
        st(&c2, "split", None),
        st(&c3, "pick", None),
    ];
    let s = reshape::apply(&f.work, "mixed", &plan.base, &steps, "Split").unwrap();
    assert_eq!(s.kind, "rebase");
    assert_eq!(s.branch.as_deref(), Some("mixed"));
    let split = s.split.expect("split stop");
    assert_eq!(split.subject, "Helper plus footer fix");
    assert_eq!((s.tracked_changes, s.untracked), (1, 1));

    // Continuing with changes left is refused.
    assert!(reshape::continue_op(&f.work).is_err());

    changes::stage_files(&f.work, &["helper.ts".into()]).unwrap();
    changes::commit(&f.work, "Add helper").unwrap();
    changes::stage_files(&f.work, &["footer.txt".into()]).unwrap();
    changes::commit(&f.work, "Fix footer").unwrap();
    let s = reshape::continue_op(&f.work).unwrap();
    assert_eq!(s.kind, "none");
    assert_eq!(
        subjects(&f),
        vec![
            "Search box using helper",
            "Add helper",
            "Fix footer",
            "Underline tweak"
        ]
    );
    assert_eq!(sh(&f.work, &["diff", &tip, "HEAD"]), "");
    assert_eq!(s.undo.as_deref(), Some("Split"));
}

#[test]
fn conflicting_reorder_can_be_aborted() {
    let f = plain_repo();
    sh(&f.work, &["checkout", "-q", "-b", "topic"]);
    std::fs::write(f.work.join("f.txt"), "one\n").unwrap();
    sh(&f.work, &["commit", "-q", "-am", "first edit"]);
    std::fs::write(f.work.join("f.txt"), "two\n").unwrap();
    sh(&f.work, &["commit", "-q", "-am", "second edit"]);
    let tip = sh(&f.work, &["rev-parse", "HEAD"]);
    let plan = reshape::load_plan(&f.work, None).unwrap();
    let [a, b] = [&plan.commits[0].hash, &plan.commits[1].hash];
    let s = reshape::apply(
        &f.work,
        "topic",
        &plan.base,
        &[st(b, "pick", None), st(a, "pick", None)],
        "Swap",
    )
    .unwrap();
    assert_eq!(s.kind, "rebase");
    assert_eq!(s.conflicted, vec!["f.txt"]);
    assert!(s.split.is_none());
    assert!(reshape::continue_op(&f.work).is_err());
    let s = reshape::abort_op(&f.work).unwrap();
    assert_eq!(s.kind, "none");
    assert!(s.undo.is_none());
    assert_eq!(sh(&f.work, &["rev-parse", "HEAD"]), tip);
}

#[test]
fn reshape_refuses_unsafe_situations() {
    let (f, [c1, c2, c3]) = mixed_repo();
    // On main without a base.
    sh(&f.work, &["checkout", "-q", "main"]);
    sh(
        &f.work,
        &["remote", "add", "origin", "https://example.invalid/x.git"],
    );
    assert!(
        reshape::load_plan(&f.work, None)
            .unwrap_err()
            .contains("You are on main")
    );
    sh(&f.work, &["checkout", "-q", "mixed"]);
    // Dirty work tree.
    let plan = reshape::load_plan(&f.work, None).unwrap();
    std::fs::write(f.work.join("footer.txt"), "dirty\n").unwrap();
    let steps = [
        st(&c2, "pick", None),
        st(&c1, "pick", None),
        st(&c3, "pick", None),
    ];
    assert!(
        reshape::apply(&f.work, "mixed", &plan.base, &steps, "x")
            .unwrap_err()
            .contains("uncommitted")
    );
    sh(&f.work, &["checkout", "--", "footer.txt"]);
    // Steps that don't match the branch.
    assert!(
        reshape::apply(&f.work, "mixed", &plan.base, &steps[..2], "x")
            .unwrap_err()
            .contains("changed")
    );
    // Reshape from here: base is the parent of the selected commit.
    let from_c2 = reshape::load_plan(&f.work, Some(&format!("{c2}^"))).unwrap();
    assert_eq!(from_c2.commits.len(), 2);
    // Merges in range.
    sh(&f.work, &["checkout", "-q", "-b", "side", "main"]);
    commit(&f.work, "side.txt", "side");
    sh(&f.work, &["checkout", "-q", "mixed"]);
    sh(
        &f.work,
        &["merge", "-q", "--no-ff", "-m", "merge side", "side"],
    );
    assert!(
        reshape::load_plan(&f.work, None)
            .unwrap_err()
            .contains("merge commits")
    );
}

#[test]
fn abort_during_split_restores_the_branch() {
    let (f, [c1, c2, c3]) = mixed_repo();
    let tip = sh(&f.work, &["rev-parse", "HEAD"]);
    let plan = reshape::load_plan(&f.work, None).unwrap();
    let steps = [
        st(&c1, "pick", None),
        st(&c2, "split", None),
        st(&c3, "pick", None),
    ];
    reshape::apply(&f.work, "mixed", &plan.base, &steps, "Split").unwrap();
    changes::stage_files(&f.work, &["helper.ts".into()]).unwrap();
    changes::commit(&f.work, "Add helper").unwrap();
    let s = reshape::abort_op(&f.work).unwrap();
    assert_eq!(s.kind, "none");
    assert!(s.undo.is_none());
    assert_eq!(sh(&f.work, &["rev-parse", "HEAD"]), tip);
    assert_eq!(sh(&f.work, &["status", "--porcelain"]), "");
}

// ---- M4: resplit, merge, undo across refs ----

fn rev_of(f: &Fixture, r: &str) -> String {
    sh(&f.work, &["rev-parse", r])
}

fn group(name: &str, commits: &[&String]) -> resplit::Group {
    resplit::Group {
        name: name.into(),
        commits: commits.iter().map(|c| c.to_string()).collect(),
    }
}

#[test]
fn resplit_moves_commits_onto_new_branches_and_undoes() {
    let (f, [c1, c2, c3]) = mixed_repo();
    let mixed_tip = rev_of(&f, "mixed");
    sh(&f.work, &["checkout", "-q", "main"]);
    let main_tip = rev_of(&f, "main");
    let source = resplit::load(&f.work, "mixed", Some("main")).unwrap();
    assert_eq!(source.base, main_tip);
    assert_eq!(source.commits.len(), 3);
    assert!(!source.checked_out);

    // Commits given out of order are applied in the source order.
    let groups = [
        group("search", &[&c1]),
        group("footer", &[&c2]),
        group("underline", &[&c3]),
        group("empty", &[]),
    ];
    let preview = resplit::preview(&f.work, "mixed", "main", &groups).unwrap();
    assert_eq!(preview.len(), 3);
    assert!(
        preview
            .iter()
            .all(|p| p.problem.is_none() && p.conflict.is_none())
    );

    let msg = resplit::create(
        &f.work,
        "mixed",
        "main",
        &main_tip,
        &groups,
        &resplit::Finish {
            delete_source: true,
            merge_into: None,
            move_off: false,
            into_children: false,
        },
    )
    .unwrap();
    assert_eq!(msg, "Created search, footer, underline and deleted mixed.");
    // The first commit already sits on main and is reused as it is.
    assert_eq!(rev_of(&f, "search"), c1);
    assert_eq!(rev_of(&f, "footer^"), main_tip);
    assert_eq!(rev_of(&f, "underline^"), main_tip);
    assert_eq!(
        sh(&f.work, &["log", "-1", "--format=%an|%s", "footer"]),
        "Test|Helper plus footer fix"
    );
    assert_eq!(sh(&f.work, &["show", "footer:footer.txt"]), "footer fixed");
    assert_eq!(sh(&f.work, &["show", "underline:footer.txt"]), "footer");
    assert!(reshape::rev(&f.work, "refs/heads/mixed").is_none());
    assert_eq!(sh(&f.work, &["status", "--porcelain"]), "");
    assert_eq!(rev_of(&f, "HEAD"), main_tip);

    assert_eq!(
        undo::last_label(&f.work).as_deref(),
        Some("Resplit mixed into search, footer, underline")
    );
    undo::undo_last(&f.work).unwrap();
    assert_eq!(rev_of(&f, "mixed"), mixed_tip);
    for b in ["search", "footer", "underline"] {
        assert!(reshape::rev(&f.work, &format!("refs/heads/{b}")).is_none());
    }
    assert!(undo::last_label(&f.work).is_none());
}

#[test]
fn resplit_keeps_dependent_commits_in_order_on_one_branch() {
    let (f, [c1, c2, c3]) = mixed_repo();
    let main_tip = rev_of(&f, "main");
    let groups = [group("search", &[&c2, &c1]), group("underline", &[&c3])];
    resplit::create(
        &f.work,
        "mixed",
        "main",
        &main_tip,
        &groups,
        &resplit::Finish {
            delete_source: false,
            merge_into: None,
            move_off: false,
            into_children: false,
        },
    )
    .unwrap();
    assert_eq!(
        sh(
            &f.work,
            &["log", "--reverse", "--format=%s", "main..search"]
        ),
        "Search box using helper\nHelper plus footer fix"
    );
    // The source branch stays, and the work tree is untouched.
    assert_eq!(rev_of(&f, "HEAD"), c3);
    assert_eq!(sh(&f.work, &["status", "--porcelain"]), "");
}

#[test]
fn resplit_reports_conflicts_and_bad_names() {
    let f = plain_repo();
    let main_tip = rev_of(&f, "main");
    sh(&f.work, &["checkout", "-q", "-b", "topic"]);
    std::fs::write(f.work.join("f.txt"), "1\na\n3\n").unwrap();
    sh(&f.work, &["commit", "-q", "-am", "first edit"]);
    std::fs::write(f.work.join("f.txt"), "1\nb\n3\n").unwrap();
    sh(&f.work, &["commit", "-q", "-am", "second edit"]);
    let a = rev_of(&f, "HEAD~1");
    let b = rev_of(&f, "HEAD");

    let groups = [group("second", &[&b]), group("main", &[&a])];
    let p = resplit::preview(&f.work, "topic", "main", &groups).unwrap();
    let conflict = p[0].conflict.as_ref().unwrap();
    assert_eq!(conflict.hash, b);
    assert_eq!(conflict.files, vec!["f.txt"]);
    assert!(p[1].problem.as_ref().unwrap().contains("already exists"));
    let err = resplit::create(
        &f.work,
        "topic",
        "main",
        &main_tip,
        &groups,
        &resplit::Finish {
            delete_source: false,
            merge_into: None,
            move_off: false,
            into_children: false,
        },
    )
    .unwrap_err();
    assert!(
        err.contains("conflicts") && err.contains("already exists"),
        "{err}"
    );

    let p = resplit::preview(
        &f.work,
        "topic",
        "main",
        &[
            group("bad..name", &[&a]),
            group("dup", &[]),
            group("x", &[&b]),
        ],
    )
    .unwrap();
    assert!(p[0].problem.as_ref().unwrap().contains("not a valid"));
    // Commits used twice, deleting a checked-out source, leaving commits behind.
    assert!(
        resplit::preview(
            &f.work,
            "topic",
            "main",
            &[group("x", &[&a]), group("y", &[&a])]
        )
        .unwrap_err()
        .contains("twice")
    );
    let both = [group("both", &[&a, &b])];
    assert!(
        resplit::create(
            &f.work,
            "topic",
            "main",
            &main_tip,
            &both,
            &resplit::Finish {
                delete_source: true,
                merge_into: None,
                move_off: false,
                into_children: false
            }
        )
        .unwrap_err()
        .contains("checked out")
    );
    sh(&f.work, &["checkout", "-q", "main"]);
    assert!(
        resplit::create(
            &f.work,
            "topic",
            "main",
            &main_tip,
            &[group("one", &[&a])],
            &resplit::Finish {
                delete_source: true,
                merge_into: None,
                move_off: false,
                into_children: false
            }
        )
        .unwrap_err()
        .contains("would drop them")
    );
    assert!(
        resplit::create(
            &f.work,
            "topic",
            "main",
            "0000",
            &both,
            &resplit::Finish {
                delete_source: false,
                merge_into: None,
                move_off: false,
                into_children: false
            }
        )
        .unwrap_err()
        .contains("moved")
    );
    assert!(reshape::rev(&f.work, "refs/heads/both").is_none());
}

#[test]
fn merge_into_a_branch_that_is_not_checked_out() {
    let (f, [_, _, c3]) = mixed_repo();
    let main_tip = rev_of(&f, "main");
    let p = merge::preview(&f.work, "mixed", "main").unwrap();
    assert_eq!(p.commits, 3);
    assert!(p.conflicts.is_empty() && !p.target_checked_out && !p.already_merged);
    assert_eq!(p.message, "Merge branch 'mixed'");

    let s = merge::merge(&f.work, "mixed", "main", "").unwrap();
    assert_eq!(s.kind, "none");
    assert_eq!(
        sh(&f.work, &["log", "-1", "--format=%P|%s", "main"]),
        format!("{main_tip} {c3}|Merge branch 'mixed'")
    );
    assert_eq!(rev_of(&f, "main^{tree}"), rev_of(&f, "mixed^{tree}"));
    assert_eq!(rev_of(&f, "HEAD"), c3);
    assert!(
        merge::preview(&f.work, "mixed", "main")
            .unwrap()
            .already_merged
    );
    assert!(
        merge::merge(&f.work, "mixed", "main", "")
            .unwrap_err()
            .contains("already")
    );

    assert_eq!(s.undo.as_deref(), Some("Merge mixed into main"));
    undo::undo_last(&f.work).unwrap();
    assert_eq!(rev_of(&f, "main"), main_tip);
}

#[test]
fn merge_into_the_checked_out_branch_with_a_message() {
    let (f, [_, _, c3]) = mixed_repo();
    merge::switch(&f.work, "main").unwrap();
    let main_tip = rev_of(&f, "main");
    let p = merge::preview(&f.work, "mixed", "main").unwrap();
    assert!(p.target_checked_out);
    let s = merge::merge(&f.work, "mixed", "main", "Merge the mixed work").unwrap();
    assert_eq!(s.kind, "none");
    assert_eq!(s.undo.as_deref(), Some("Merge mixed into main"));
    assert_eq!(
        sh(&f.work, &["log", "-1", "--format=%P|%s", "HEAD"]),
        format!("{main_tip} {c3}|Merge the mixed work")
    );
    assert!(f.work.join("helper.ts").exists());
    undo::undo_last(&f.work).unwrap();
    assert_eq!(rev_of(&f, "HEAD"), main_tip);
    assert!(!f.work.join("helper.ts").exists());
}

#[test]
fn conflicting_merge_stops_and_continues_after_resolving() {
    let f = plain_repo();
    sh(&f.work, &["checkout", "-q", "-b", "topic"]);
    std::fs::write(f.work.join("f.txt"), "topic\n").unwrap();
    sh(&f.work, &["commit", "-q", "-am", "topic edit"]);
    sh(&f.work, &["checkout", "-q", "main"]);
    std::fs::write(f.work.join("f.txt"), "main\n").unwrap();
    sh(&f.work, &["commit", "-q", "-am", "main edit"]);
    let main_tip = rev_of(&f, "main");
    sh(&f.work, &["checkout", "-q", "topic"]);

    let p = merge::preview(&f.work, "topic", "main").unwrap();
    assert_eq!(p.conflicts, vec!["f.txt"]);
    let err = merge::merge(&f.work, "topic", "main", "").unwrap_err();
    assert!(err.contains("Switch to main"), "{err}");
    assert_eq!(rev_of(&f, "main"), main_tip);

    merge::switch(&f.work, "main").unwrap();
    let s = merge::merge(&f.work, "topic", "main", "").unwrap();
    assert_eq!(s.kind, "merge");
    assert_eq!(s.conflicted, vec!["f.txt"]);
    assert!(reshape::continue_op(&f.work).is_err());
    std::fs::write(f.work.join("f.txt"), "both\n").unwrap();
    changes::stage_files(&f.work, &["f.txt".into()]).unwrap();
    let s = reshape::continue_op(&f.work).unwrap();
    assert_eq!(s.kind, "none");
    assert_eq!(s.undo.as_deref(), Some("Merge topic into main"));
    assert_eq!(
        sh(&f.work, &["log", "-1", "--format=%s", "HEAD"]),
        "Merge branch 'topic'"
    );
    undo::undo_last(&f.work).unwrap();
    assert_eq!(rev_of(&f, "HEAD"), main_tip);
}

#[test]
fn undo_refuses_after_later_work_and_reads_old_entries() {
    let (f, [c1, _, _]) = mixed_repo();
    let main_tip = rev_of(&f, "main");
    resplit::create(
        &f.work,
        "mixed",
        "main",
        &main_tip,
        &[group("search", &[&c1])],
        &resplit::Finish {
            delete_source: false,
            merge_into: None,
            move_off: false,
            into_children: false,
        },
    )
    .unwrap();
    merge::switch(&f.work, "search").unwrap();
    commit(&f.work, "later.txt", "later work");
    assert!(undo::last_label(&f.work).is_none());
    assert!(
        undo::undo_last(&f.work)
            .unwrap_err()
            .contains("search has changed")
    );

    // An undo.json written by M3 (single-branch entries) still works.
    let dir = reshape::state_dir(&f.work).unwrap();
    let head = rev_of(&f, "HEAD");
    let legacy = format!(
        r#"[{{"label":"Reshape search","branch":"search","before":"{c1}","after":"{head}","time":1,"backupRef":"refs/git-manager/undo/legacy"}}]"#
    );
    std::fs::write(dir.join("undo.json"), legacy).unwrap();
    assert_eq!(undo::last_label(&f.work).as_deref(), Some("Reshape search"));
    undo::undo_last(&f.work).unwrap();
    assert_eq!(rev_of(&f, "HEAD"), c1);
}

// ---- M5: profiles, push, GitHub ----

fn profile(label: &str, login: &str) -> profiles::Profile {
    profiles::Profile {
        id: String::new(),
        label: label.into(),
        name: format!("{label} Name"),
        email: format!("{}@example.invalid", label.to_lowercase()),
        login: login.into(),
    }
}

#[test]
fn profiles_are_stored_and_applied_per_repo() {
    let f = plain_repo();
    let dir = f.root.join("config");
    let list = profiles::upsert(&dir, profile("Work", "work-login")).unwrap();
    let list2 = profiles::upsert(&dir, profile("Personal", "")).unwrap();
    assert_eq!(list.len(), 1);
    assert_eq!(
        list2.iter().map(|p| p.id.as_str()).collect::<Vec<_>>(),
        ["p1", "p2"]
    );
    assert!(profiles::upsert(&dir, profile("Bad", "not a login")).is_err());
    let mut bad = profile("Bad", "");
    bad.email = "nope".into();
    assert!(profiles::upsert(&dir, bad).unwrap_err().contains("email"));

    let work = list2[0].clone();
    profiles::apply(&f.work, &work).unwrap();
    let id = profiles::identity(&f.work, &list2);
    assert_eq!(id.profile.as_deref(), Some("p1"));
    assert_eq!(id.email.value.as_deref(), Some("work@example.invalid"));
    assert_eq!(id.email.scope.as_deref(), Some("local"));
    assert_eq!(id.login.value.as_deref(), Some("work-login"));

    // Switching to a profile without a login removes the pinned GitHub account.
    profiles::apply(&f.work, &list2[1]).unwrap();
    let id = profiles::identity(&f.work, &list2);
    assert_eq!(id.profile.as_deref(), Some("p2"));
    assert!(id.login.value.is_none());

    let mut renamed = work.clone();
    renamed.label = "Job".into();
    let list3 = profiles::upsert(&dir, renamed).unwrap();
    assert_eq!(list3[0].label, "Job");
    let list4 = profiles::delete(&dir, "p1").unwrap();
    assert_eq!(list4.len(), 1);
    assert_eq!(profiles::load(&dir).unwrap(), list4);
}

#[test]
fn push_sets_upstream_and_never_forces() {
    let f = fixture();
    sh(&f.work, &["checkout", "-q", "-b", "fresh"]);
    commit(&f.work, "fresh.txt", "fresh work");
    let msg = github::push(&f.work, "fresh").unwrap();
    assert_eq!(msg, "Pushed fresh to origin.");
    assert_eq!(rev_of(&f, "origin/fresh"), rev_of(&f, "fresh"));
    assert_eq!(sh(&f.work, &["config", "branch.fresh.remote"]), "origin");

    // A rewritten branch is refused instead of overwriting the remote.
    sh(&f.work, &["commit", "-q", "--amend", "-m", "rewritten"]);
    assert!(github::push(&f.work, "fresh").is_err());
    assert_ne!(rev_of(&f, "origin/fresh"), rev_of(&f, "fresh"));
}

/// A tiny HTTP server that plays the GitHub API. Returns its base URL and the requests seen.
fn github_stub(sha: String) -> (String, std::sync::Arc<std::sync::Mutex<Vec<String>>>) {
    use std::io::{BufRead, BufReader, Read, Write};
    let listener = std::net::TcpListener::bind("127.0.0.1:0").unwrap();
    let base = format!("http://{}", listener.local_addr().unwrap());
    let seen = std::sync::Arc::new(std::sync::Mutex::new(Vec::new()));
    let log = seen.clone();
    std::thread::spawn(move || {
        for stream in listener.incoming() {
            let Ok(mut stream) = stream else { continue };
            let mut reader = BufReader::new(stream.try_clone().unwrap());
            let mut first = String::new();
            reader.read_line(&mut first).unwrap();
            let (mut len, mut auth) = (0usize, String::new());
            loop {
                let mut line = String::new();
                reader.read_line(&mut line).unwrap();
                let line = line.trim_end();
                if line.is_empty() {
                    break;
                }
                let lower = line.to_lowercase();
                if let Some(v) = lower.strip_prefix("content-length:") {
                    len = v.trim().parse().unwrap();
                }
                if lower.starts_with("authorization:") {
                    auth = line["authorization:".len()..].trim().to_string();
                }
            }
            let mut body = vec![0; len];
            reader.read_exact(&mut body).unwrap();
            let body = String::from_utf8_lossy(&body).to_string();
            let mut parts = first.split_whitespace();
            let (method, path) = (parts.next().unwrap_or(""), parts.next().unwrap_or(""));
            log.lock()
                .unwrap()
                .push(format!("{method} {path} {auth} {body}"));
            let pr = |n: u64, title: &str| {
                serde_json::json!({
                    "number": n, "title": title, "draft": false,
                    "html_url": format!("https://github.com/lea/demo/pull/{n}"),
                    "user": { "login": "test-login" },
                    "head": { "ref": "search", "sha": sha, "repo": { "full_name": "lea/demo" } },
                    "base": { "ref": "main" }
                })
            };
            let (status, json) = if auth != "Bearer tok123" {
                (
                    "401 Unauthorized",
                    serde_json::json!({ "message": "Bad credentials" }),
                )
            } else if method == "POST" && path == "/repos/lea/demo/pulls" {
                let req: serde_json::Value = serde_json::from_str(&body).unwrap();
                ("201 Created", pr(8, req["title"].as_str().unwrap()))
            } else if path.starts_with("/repos/lea/demo/pulls") {
                ("200 OK", serde_json::json!([pr(7, "Search box")]))
            } else if path.ends_with("/check-runs?per_page=100") {
                let failing = path.contains(&sha);
                (
                    "200 OK",
                    serde_json::json!({ "check_runs": [{
                        "status": "completed",
                        "conclusion": if failing { "failure" } else { "success" },
                        "html_url": "https://github.com/lea/demo/actions/runs/1"
                    }]}),
                )
            } else if path.ends_with("/status") {
                ("200 OK", serde_json::json!({ "statuses": [] }))
            } else {
                (
                    "404 Not Found",
                    serde_json::json!({ "message": "Not Found" }),
                )
            };
            let text = json.to_string();
            let _ = write!(
                stream,
                "HTTP/1.1 {status}\r\nContent-Type: application/json\r\nContent-Length: {}\r\nConnection: close\r\n\r\n{text}",
                text.len()
            );
        }
    });
    (base, seen)
}

#[test]
fn github_status_and_create_pr_use_the_pinned_account() {
    let (f, [c1, _, c3]) = mixed_repo();
    let main_tip = rev_of(&f, "main");
    // Pretend origin is on GitHub and already has main and search.
    sh(
        &f.work,
        &["remote", "add", "origin", "https://github.com/lea/demo.git"],
    );
    sh(
        &f.work,
        &["update-ref", "refs/remotes/origin/main", &main_tip],
    );
    sh(
        &f.work,
        &[
            "symbolic-ref",
            "refs/remotes/origin/HEAD",
            "refs/remotes/origin/main",
        ],
    );
    sh(&f.work, &["branch", "search", &c1]);
    sh(&f.work, &["update-ref", "refs/remotes/origin/search", &c1]);
    // Credentials come from a test helper instead of the machine's credential manager.
    sh(&f.work, &["config", "credential.helper", ""]);
    sh(
        &f.work,
        &[
            "config",
            "--add",
            "credential.helper",
            "!f() { echo username=test-login; echo password=tok123; }; f",
        ],
    );

    // Without a GitHub login the rest of the app works; PRs are just not loaded.
    let st = github::status(&f.work);
    assert_eq!(
        st.repo.as_ref().map(|r| r.web_url.as_str()),
        Some("https://github.com/lea/demo")
    );
    assert!(st.error.as_deref().unwrap().contains("Choose a profile"));

    let (base, seen) = github_stub(c1.clone());
    // SAFETY: only this test reads or writes this variable.
    unsafe { std::env::set_var("GIT_MANAGER_GITHUB_API", &base) };
    profiles::apply(&f.work, &profile("Work", "test-login")).unwrap();
    let st = github::status(&f.work);
    assert!(st.error.is_none(), "{:?}", st.error);
    assert_eq!(st.login.as_deref(), Some("test-login"));
    assert_eq!(st.prs.len(), 1);
    assert_eq!((st.prs[0].number, st.prs[0].head.as_str()), (7, "search"));
    let by_branch: std::collections::HashMap<_, _> = st
        .checks
        .iter()
        .map(|c| (c.branch.as_str(), c.checks.state.as_str()))
        .collect();
    assert_eq!(by_branch.get("main"), Some(&"success"));
    assert_eq!(by_branch.get("search"), Some(&"failure"));
    assert!(
        !by_branch.contains_key("mixed"),
        "mixed is not on the remote"
    );

    let d = github::pr_draft(&f.work, "mixed", "main").unwrap();
    assert_eq!((d.commits, d.unpushed, d.on_remote), (3, 3, false));
    assert_eq!(d.title, "Mixed");
    assert!(
        d.body
            .starts_with("- Search box using helper\n- Helper plus footer fix")
    );
    let d = github::pr_draft(&f.work, "search", "main").unwrap();
    assert_eq!((d.commits, d.unpushed, d.on_remote), (1, 0, true));
    assert_eq!(
        (d.title.as_str(), d.body.as_str()),
        ("Search box using helper", "")
    );

    // A branch that is not pushed is refused before anything is sent.
    let err = github::create_pr(&f.work, "mixed", "main", "Mixed", "", false).unwrap_err();
    assert!(err.contains("Push mixed first"), "{err}");
    let pr = github::create_pr(&f.work, "search", "main", "Search box", "Adds it", true).unwrap();
    assert_eq!(pr.number, 8);
    assert_eq!(pr.title, "Search box");
    let posted = seen
        .lock()
        .unwrap()
        .iter()
        .find(|r| r.starts_with("POST"))
        .cloned()
        .unwrap();
    assert!(
        posted.contains("\"head\":\"search\"") && posted.contains("\"draft\":true"),
        "{posted}"
    );
    assert_eq!(rev_of(&f, "HEAD"), c3);
}

// ---- M8: line counts and commit file diffs ----

#[test]
fn line_counts_for_commits_and_work_tree() {
    let f = plain_repo();
    // A commit with a modified, a renamed, a binary and an added file.
    std::fs::write(
        f.work.join("f.txt"),
        "1\n2\nTWO-B\n3\n4\n5\n6\n7\n8\n9\n10\n11\n12\n13\n14\n",
    )
    .unwrap();
    sh(&f.work, &["mv", "gone.txt", "kept.txt"]);
    std::fs::write(f.work.join("img.bin"), [0u8, 1, 2, 3]).unwrap();
    std::fs::create_dir_all(f.work.join("src/ui")).unwrap();
    std::fs::write(
        f.work.join("src/ui/a.ts"),
        "export const a = 1;\nexport const b = 2;\n",
    )
    .unwrap();
    sh(&f.work, &["add", "-A"]);
    sh(&f.work, &["commit", "-q", "-m", "mixed"]);
    let head = sh(&f.work, &["rev-parse", "HEAD"]);

    let d = graph::detail(&f.work, &head).unwrap();
    let by = |p: &str| d.files.iter().find(|x| x.path == p).unwrap();
    let lines = |p: &str| by(p).lines.unwrap();
    assert_eq!((lines("f.txt").added, lines("f.txt").deleted), (1, 1));
    assert_eq!(by("kept.txt").old_path.as_deref(), Some("gone.txt"));
    assert_eq!((lines("kept.txt").added, lines("kept.txt").deleted), (0, 0));
    assert!(lines("img.bin").binary);
    assert_eq!(lines("src/ui/a.ts").added, 2);

    let diff = changes::commit_file_diff(&f.work, &head, "f.txt", None).unwrap();
    assert!(diff.text && diff.first_parent.is_none());
    let changed: Vec<String> = diff
        .section
        .hunks
        .iter()
        .flat_map(|h| h.lines.iter())
        .filter(|l| l.kind != ' ')
        .map(|l| format!("{}{}", l.kind, l.text))
        .collect();
    assert_eq!(changed, ["+TWO-B", "-15"]);
    let renamed = changes::commit_file_diff(&f.work, &head, "kept.txt", Some("gone.txt")).unwrap();
    assert!(renamed.section.hunks.is_empty());
    let bin = changes::commit_file_diff(&f.work, &head, "img.bin", None).unwrap();
    assert!(bin.section.binary);

    // Root commit: everything is added.
    let root = sh(&f.work, &["rev-list", "--max-parents=0", "HEAD"]);
    let first = changes::commit_file_diff(&f.work, &root, "gone.txt", None).unwrap();
    assert_eq!(first.section.hunks[0].lines.len(), 3);
    assert_eq!(
        graph::detail(&f.work, &root).unwrap().files[0]
            .lines
            .unwrap()
            .added,
        15
    );

    // Work tree: staged plus unstaged, untracked counted from disk.
    std::fs::write(f.work.join("f.txt"), "only\n").unwrap();
    sh(&f.work, &["add", "f.txt"]);
    std::fs::write(f.work.join("f.txt"), "only\nmore\n").unwrap();
    std::fs::write(f.work.join("new.txt"), "a\nb\nc").unwrap();
    let st = changes::status(&f.work).unwrap();
    let get = |p: &str| st.iter().find(|x| x.path == p).unwrap().lines.unwrap();
    // Staged: 15 lines -> "only" (+1 -15); unstaged: +1.
    assert_eq!((get("f.txt").added, get("f.txt").deleted), (2, 15));
    assert_eq!(get("new.txt").added, 3);
}

#[test]
fn merge_commit_files_are_against_the_first_parent() {
    let f = fixture();
    let merge = sh(&f.work, &["rev-parse", "main"]);
    let d = graph::detail(&f.work, &merge).unwrap();
    assert_eq!(d.parents.len(), 2);
    let file = &d.files[0];
    assert_eq!(file.path, "feature-footer.txt");
    assert_eq!(file.lines.unwrap().added, 1);
    let diff = changes::commit_file_diff(&f.work, &merge, &file.path, None).unwrap();
    assert_eq!(diff.first_parent.as_deref(), Some(d.parents[0].as_str()));
    assert_eq!(diff.section.hunks[0].lines[0].text, "feature/footer");
}

// ---- M9: acting from the graph and the sidebar ----

use crate::commits;

fn tip(f: &Fixture, r: &str) -> String {
    sh(&f.work, &["rev-parse", r])
}

fn log_range(f: &Fixture, range: &str) -> Vec<String> {
    sh(&f.work, &["log", "--format=%s", range])
        .lines()
        .map(str::to_string)
        .collect()
}

/// main from the fixture, plus `topic` (checked out) with three commits on separate files and
/// `other` at main.
fn topic_fixture() -> Fixture {
    let f = fixture();
    sh(&f.work, &["branch", "other", "main"]);
    sh(&f.work, &["checkout", "-q", "-b", "topic", "main"]);
    for name in ["one", "two", "three"] {
        commit(&f.work, &format!("{name}.txt"), name);
    }
    f
}

#[test]
fn branch_names_are_checked() {
    let f = topic_fixture();
    let problem = |n: &str| commits::branch_name_problem(&f.work, n, None);
    assert!(problem("fresh/name").is_none());
    assert!(problem("").is_some());
    assert!(problem("has space").is_some());
    assert!(problem("a..b").is_some());
    assert!(problem("-x").is_some());
    assert!(problem("topic").unwrap().contains("already exists"));
    assert!(problem("TOPIC").unwrap().contains("case"));
    assert!(problem("topic/sub").unwrap().contains("folder"));
    assert!(problem("feature").unwrap().contains("folder"));
    assert!(commits::branch_name_problem(&f.work, "topic", Some("topic")).is_none());
}

#[test]
fn create_rename_and_delete_branches_with_undo() {
    let f = topic_fixture();
    let main = tip(&f, "main");
    commits::create_branch(&f.work, "made", "main", false).unwrap();
    assert_eq!(tip(&f, "made"), main);
    assert_eq!(sh(&f.work, &["branch", "--show-current"]), "topic");
    undo::undo_last(&f.work).unwrap();
    assert!(crate::reshape::rev(&f.work, "refs/heads/made").is_none());

    // Switching carries uncommitted changes along.
    std::fs::write(f.work.join("one.txt"), "changed").unwrap();
    commits::create_branch(&f.work, "carry", "topic", true).unwrap();
    assert_eq!(sh(&f.work, &["branch", "--show-current"]), "carry");
    assert_eq!(
        std::fs::read_to_string(f.work.join("one.txt")).unwrap(),
        "changed"
    );
    sh(&f.work, &["checkout", "-q", "--", "one.txt"]);
    sh(&f.work, &["switch", "-q", "topic"]);

    commits::rename_branch(&f.work, "other", "renamed").unwrap();
    assert!(crate::reshape::rev(&f.work, "refs/heads/other").is_none());
    undo::undo_last(&f.work).unwrap();
    assert_eq!(tip(&f, "other"), main);

    commits::delete_branch(&f.work, "wip").unwrap_or_else(|e| panic!("{e}"));
    assert!(commits::delete_branch(&f.work, "topic").is_err());
    let wip_gone = crate::reshape::rev(&f.work, "refs/heads/wip");
    assert!(wip_gone.is_none());
    undo::undo_last(&f.work).unwrap();
    assert_eq!(log_range(&f, "main..wip"), ["unmerged work"]);
}

#[test]
fn move_a_commit_to_another_branch_and_undo() {
    let f = topic_fixture();
    let before_topic = tip(&f, "topic");
    let before_other = tip(&f, "other");
    let two = tip(&f, "topic~1");

    let ctx = commits::commit_context(&f.work, &two).unwrap();
    assert!(ctx.on_head && !ctx.on_default && !ctx.merge);
    assert!(
        commits::commit_context(&f.work, &tip(&f, "main"))
            .unwrap()
            .on_default
    );
    assert!(commits::move_commit(&f.work, &tip(&f, "main"), "other").is_err());

    commits::move_commit(&f.work, &two, "other").unwrap();
    assert_eq!(log_range(&f, "main..topic"), ["three", "one"]);
    assert_eq!(log_range(&f, "main..other"), ["two"]);
    assert!(!f.work.join("two.txt").exists());
    assert_eq!(sh(&f.work, &["status", "--porcelain"]), "");

    undo::undo_last(&f.work).unwrap();
    assert_eq!(tip(&f, "topic"), before_topic);
    assert_eq!(tip(&f, "other"), before_other);
    assert!(f.work.join("two.txt").exists());
}

#[test]
fn copy_a_commit_in_memory_or_by_cherry_pick() {
    let f = topic_fixture();
    let one = tip(&f, "topic~2");
    // Onto a branch that is not checked out: in memory.
    let s = commits::copy_commit(&f.work, &one, "other").unwrap();
    assert_eq!(s.kind, "none");
    assert_eq!(log_range(&f, "main..other"), ["one"]);
    assert!(commits::copy_commit(&f.work, &one, "topic").is_err());
    undo::undo_last(&f.work).unwrap();
    assert_eq!(tip(&f, "other"), tip(&f, "main"));

    // Onto the checked-out branch: git cherry-pick, then undoable.
    sh(&f.work, &["switch", "-q", "other"]);
    commits::copy_commit(&f.work, &one, "other").unwrap();
    assert_eq!(log_range(&f, "main..other"), ["one"]);
    assert!(crate::reshape::state(&f.work).unwrap().undo.is_some());
}

#[test]
fn revert_reset_and_check_out_a_commit() {
    let f = topic_fixture();
    let before = tip(&f, "topic");
    let two = tip(&f, "topic~1");

    commits::revert_commit(&f.work, &two).unwrap();
    assert_eq!(log_range(&f, "topic~1..topic"), ["Revert \"two\""]);
    assert!(!f.work.join("two.txt").exists());

    // Reset back to `one`: two commits plus the revert come back as uncommitted changes.
    let one = tip(&f, "topic~3");
    let msg = commits::reset_to(&f.work, &one).unwrap();
    assert!(msg.contains("3 commits"), "{msg}");
    assert_eq!(tip(&f, "topic"), one);
    assert!(f.work.join("three.txt").exists());
    assert!(!sh(&f.work, &["status", "--porcelain"]).is_empty());
    undo::undo_last(&f.work).unwrap();
    assert_eq!(sh(&f.work, &["status", "--porcelain"]), "");
    assert_ne!(tip(&f, "topic"), before);
    assert_eq!(tip(&f, "topic~1"), before);

    commits::checkout_commit(&f.work, &two).unwrap();
    assert_eq!(sh(&f.work, &["branch", "--show-current"]), "");
    assert_eq!(tip(&f, "HEAD"), two);
}

#[test]
fn uncommitted_changes_are_the_top_graph_row() {
    let f = topic_fixture();
    assert!(graph::load(&f.work, 100).unwrap().rows[0].hash != graph::WORK_TREE);
    std::fs::write(f.work.join("new.txt"), "x").unwrap();
    let g = graph::load(&f.work, 100).unwrap();
    let top = &g.rows[0];
    assert_eq!(top.hash, graph::WORK_TREE);
    assert_eq!(top.parents, [tip(&f, "HEAD")]);
    let head_row = g.rows.iter().find(|r| r.hash == top.parents[0]).unwrap();
    assert_eq!(head_row.col, top.col);
}

// ---- M10: pull, update from main, stash ----

use crate::sync;

/// A second clone of the fixture's remote, to make commits the first clone has to pull.
fn other_clone(f: &Fixture) -> PathBuf {
    let dir = f.root.join("other");
    sh(
        &f.root,
        &[
            "clone",
            "-q",
            f.root.join("origin.git").to_str().unwrap(),
            dir.to_str().unwrap(),
        ],
    );
    dir
}

#[test]
fn pull_fast_forwards_or_merges_or_rebases() {
    let f = fixture();
    let other = other_clone(&f);
    commit(&other, "remote.txt", "remote work");
    sh(&other, &["push", "-q", "origin", "main"]);

    let d = sync::pull_check(&f.work).unwrap();
    assert_eq!((d.other.as_str(), d.ahead, d.behind), ("origin/main", 0, 1));
    let before = tip(&f, "main");
    assert!(sync::pull(&f.work, "ff").unwrap().contains("1 commit"));
    assert_eq!(tip(&f, "main"), tip(&f, "origin/main"));
    undo::undo_last(&f.work).unwrap();
    assert_eq!(tip(&f, "main"), before);
    sync::pull(&f.work, "ff").unwrap();

    // Diverged: refuses without a choice, then merges or rebases.
    commit(&other, "remote2.txt", "remote two");
    sh(&other, &["push", "-q", "origin", "main"]);
    commit(&f.work, "local.txt", "local work");
    let d = sync::pull_check(&f.work).unwrap();
    assert_eq!((d.ahead, d.behind), (1, 1));
    assert!(d.conflicts.is_empty());
    assert!(sync::pull(&f.work, "ff").is_err());
    let before = tip(&f, "main");
    sync::pull(&f.work, "merge").unwrap();
    assert_eq!(
        sh(&f.work, &["rev-list", "--count", "--merges", "-1", "main"]),
        "1"
    );
    undo::undo_last(&f.work).unwrap();
    assert_eq!(tip(&f, "main"), before);
    sync::pull(&f.work, "rebase").unwrap();
    assert_eq!(log_range(&f, "origin/main..main"), ["local work"]);
}

#[test]
fn update_a_branch_from_main_and_see_conflicts_first() {
    let f = topic_fixture();
    sh(&f.work, &["switch", "-q", "main"]);
    commit(&f.work, "one.txt", "main changed one");
    commit(&f.work, "main-only.txt", "main only");
    sh(&f.work, &["switch", "-q", "topic"]);

    let d = sync::update_check(&f.work, "main").unwrap();
    assert_eq!((d.ahead, d.behind), (3, 2));
    assert_eq!(d.conflicts, ["one.txt"]);

    // Without the conflicting file it merges cleanly.
    sh(&f.work, &["switch", "-q", "main"]);
    sh(&f.work, &["reset", "-q", "--hard", "main~2"]);
    commit(&f.work, "main-only.txt", "main only");
    sh(&f.work, &["switch", "-q", "topic"]);
    assert!(
        sync::update_check(&f.work, "main")
            .unwrap()
            .conflicts
            .is_empty()
    );
    sync::update_from(&f.work, "main", "merge").unwrap();
    assert!(f.work.join("main-only.txt").exists());
    assert_eq!(log_range(&f, "-1"), ["Merge main into topic"]);
    undo::undo_last(&f.work).unwrap();
    sync::update_from(&f.work, "main", "rebase").unwrap();
    assert_eq!(log_range(&f, "main..topic"), ["three", "two", "one"]);
    assert!(
        sync::update_from(&f.work, "main", "rebase")
            .unwrap()
            .contains("already")
    );
}

#[test]
fn stash_save_apply_pop_drop_and_restore() {
    let f = topic_fixture();
    assert!(sync::stash_save(&f.work, "nothing", false).is_err());
    std::fs::write(f.work.join("one.txt"), "edited").unwrap();
    std::fs::write(f.work.join("loose.txt"), "untracked").unwrap();
    let s = sync::stash_save(&f.work, "half done", true).unwrap();
    assert_eq!(s.message, "half done");
    assert_eq!(s.branch.as_deref(), Some("topic"));
    assert!(!f.work.join("loose.txt").exists());
    assert_eq!(sh(&f.work, &["status", "--porcelain"]), "");

    sync::stash_apply(&f.work, &s.hash, false).unwrap();
    assert_eq!(
        std::fs::read_to_string(f.work.join("one.txt")).unwrap(),
        "edited"
    );
    assert_eq!(sync::stash_list(&f.work).unwrap().len(), 1);
    sh(&f.work, &["checkout", "-q", "--", "one.txt"]);
    std::fs::remove_file(f.work.join("loose.txt")).unwrap();

    let dropped = sync::stash_drop(&f.work, &s.hash).unwrap();
    assert!(sync::stash_list(&f.work).unwrap().is_empty());
    sync::stash_restore(
        &f.work,
        &dropped.hash,
        &dropped.message,
        dropped.branch.as_deref(),
    )
    .unwrap();
    let back = sync::stash_list(&f.work).unwrap();
    assert_eq!(
        (back[0].message.as_str(), back[0].branch.as_deref()),
        ("half done", Some("topic"))
    );

    sync::stash_apply(&f.work, &back[0].hash, true).unwrap();
    assert!(sync::stash_list(&f.work).unwrap().is_empty());
    assert!(f.work.join("loose.txt").exists());
}

// ---- M11: new repository, clone, publish ----

use crate::hub;

#[test]
fn create_a_new_repository_with_a_first_commit() {
    let f = fixture();
    let made = hub::create_repo(&hub::NewRepo {
        parent: &f.root,
        name: "fresh",
        gitignore: Some("target/\n"),
        readme: true,
        identity: Some(("Demo", "demo@example.invalid", "demo-login")),
    })
    .unwrap();
    assert_eq!(sh(&made, &["branch", "--show-current"]), "main");
    assert_eq!(log_range_in(&made, "-1"), ["Initial commit"]);
    assert_eq!(sh(&made, &["ls-files"]), ".gitignore\nREADME.md");
    assert_eq!(sh(&made, &["config", "user.email"]), "demo@example.invalid");
    assert_eq!(
        sh(&made, &["config", crate::profiles::CREDENTIAL_KEY]),
        "demo-login"
    );
    // Taken folder names are refused; an empty repo still gets its first commit.
    let err = hub::create_repo(&hub::NewRepo {
        parent: &f.root,
        name: "fresh",
        gitignore: None,
        readme: false,
        identity: None,
    })
    .unwrap_err();
    assert!(err.contains("not empty"), "{err}");
    let empty = hub::create_repo(&hub::NewRepo {
        parent: &f.root,
        name: "empty",
        gitignore: None,
        readme: false,
        identity: Some(("Demo", "demo@example.invalid", "")),
    })
    .unwrap();
    assert_eq!(sh(&empty, &["rev-list", "--count", "HEAD"]), "1");
}

fn log_range_in(dir: &Path, range: &str) -> Vec<String> {
    sh(dir, &["log", "--format=%s", range])
        .lines()
        .map(str::to_string)
        .collect()
}

#[test]
fn clone_reports_progress_and_publish_pushes_to_the_new_remote() {
    let f = fixture();
    let url = format!(
        "file:///{}",
        f.root
            .join("origin.git")
            .to_string_lossy()
            .replace('\\', "/")
            .trim_start_matches('/')
    );
    let mut seen = Vec::new();
    let cloned = hub::clone(&f.root, &url, "", None, &mut |p| seen.push(p)).unwrap();
    assert!(cloned.ends_with("origin"));
    assert_eq!(sh(&cloned, &["rev-parse", "HEAD"]), tip(&f, "origin/main"));
    assert!(
        seen.iter().any(|p| p.phase == "Receiving objects"),
        "{seen:?}"
    );
    assert!(hub::clone(&f.root, &url, "origin", None, &mut |_| {}).is_err());

    // Publishing: the remote part, against a new local bare repository.
    let made = hub::create_repo(&hub::NewRepo {
        parent: &f.root,
        name: "to-publish",
        gitignore: None,
        readme: true,
        identity: Some(("Demo", "demo@example.invalid", "")),
    })
    .unwrap();
    let bare = f.root.join("published.git");
    sh(&f.root, &["init", "-q", "--bare", bare.to_str().unwrap()]);
    hub::connect_and_push(&made, "demo-login", bare.to_str().unwrap(), "main").unwrap();
    assert_eq!(
        sh(&made, &["rev-parse", "--abbrev-ref", "main@{upstream}"]),
        "origin/main"
    );
    assert_eq!(
        sh(&made, &["config", crate::profiles::CREDENTIAL_KEY]),
        "demo-login"
    );
    assert_eq!(
        sh(&bare, &["rev-parse", "main"]),
        sh(&made, &["rev-parse", "main"])
    );
}

// ---- M12: resplit then merge ----

#[test]
fn resplit_then_merge_each_branch_into_main() {
    // main checked out: the merges land in the work tree, all undone in one step.
    let (f, [c1, c2, c3]) = mixed_repo();
    sh(&f.work, &["checkout", "-q", "main"]);
    let main_tip = rev_of(&f, "main");
    let groups = [
        group("search", &[&c1]),
        group("footer", &[&c2]),
        group("underline", &[&c3]),
    ];
    let msg = resplit::create(
        &f.work,
        "mixed",
        "main",
        &main_tip,
        &groups,
        &resplit::Finish {
            delete_source: false,
            merge_into: Some("main"),
            move_off: false,
            into_children: false,
        },
    )
    .unwrap();
    assert_eq!(
        msg,
        "Created search, footer, underline. Merged them into main."
    );
    assert_eq!(
        sh(&f.work, &["log", "--merges", "--format=%s", "main"]),
        "Merge branch 'underline'\nMerge branch 'footer'\nMerge branch 'search'"
    );
    assert_eq!(sh(&f.work, &["status", "--porcelain"]), "");
    assert_eq!(
        std::fs::read_to_string(f.work.join("footer.txt")).unwrap(),
        "footer fixed\n"
    );
    assert_eq!(
        undo::last_label(&f.work).as_deref(),
        Some("Resplit mixed into search, footer, underline and merge into main")
    );
    undo::undo_last(&f.work).unwrap();
    assert_eq!(rev_of(&f, "main"), main_tip);
    assert!(reshape::rev(&f.work, "refs/heads/search").is_none());
    assert_eq!(
        std::fs::read_to_string(f.work.join("footer.txt")).unwrap(),
        "footer\n"
    );

    // main moved on with a conflicting change and is not checked out: the merges stop there.
    let old = rev_of(&f, "main");
    sh(&f.work, &["checkout", "-q", "main"]);
    std::fs::write(f.work.join("underline.txt"), "underline on main\n").unwrap();
    sh(&f.work, &["commit", "-q", "-am", "main changes underline"]);
    sh(&f.work, &["checkout", "-q", "mixed"]);
    let main_now = rev_of(&f, "main");
    let groups = [
        group("search", &[&c1]),
        group("underline", &[&c3]),
        group("footer", &[&c2]),
    ];
    let msg = resplit::create(
        &f.work,
        "mixed",
        &old,
        &old,
        &groups,
        &resplit::Finish {
            delete_source: false,
            merge_into: Some("main"),
            move_off: false,
            into_children: false,
        },
    )
    .unwrap();
    assert!(
        msg.contains(
            "Merged search into main. Merging underline into main conflicts in underline.txt"
        ),
        "{msg}"
    );
    assert_eq!(rev_of(&f, "main^1"), main_now);
    assert_eq!(rev_of(&f, "main^2"), rev_of(&f, "search"));
    assert!(reshape::rev(&f.work, "refs/heads/footer").is_some());
    assert_eq!(rev_of(&f, "HEAD"), rev_of(&f, "mixed"));
    undo::undo_last(&f.work).unwrap();
    assert_eq!(rev_of(&f, "main"), main_now);
    assert!(reshape::rev(&f.work, "refs/heads/underline").is_none());

    // The branch being resplit cannot be the target.
    let err = resplit::create(
        &f.work,
        "mixed",
        &old,
        &old,
        &groups,
        &resplit::Finish {
            delete_source: false,
            merge_into: Some("mixed"),
            move_off: false,
            into_children: false,
        },
    )
    .unwrap_err();
    assert!(err.contains("being resplit"), "{err}");
}

// ---- M13: message suggestions, automatic split, branch suggestions ----

use crate::{autosplit, suggest};

fn write(f: &Fixture, path: &str, text: &str) {
    let p = f.work.join(path);
    std::fs::create_dir_all(p.parent().unwrap()).unwrap();
    std::fs::write(p, text).unwrap();
}

fn identity(f: &Fixture) {
    sh(&f.work, &["config", "user.name", "Test"]);
    sh(&f.work, &["config", "user.email", "test@example.invalid"]);
}

const SEARCH_V1: &str = "export function search(q: string) {\n  return q;\n}\n";
const SEARCH_V2: &str = "export function search(q: string) {\n  return q.trim();\n}\n\nexport function highlightMatch(s: string) {\n  return `<b>${s}</b>`;\n}\n";

#[test]
fn suggests_a_message_from_staged_symbols() {
    let f = plain_repo();
    write(&f, "src/search.ts", SEARCH_V1);
    sh(&f.work, &["add", "."]);
    sh(&f.work, &["commit", "-q", "-m", "search"]);
    write(&f, "src/search.ts", SEARCH_V2);
    assert!(
        suggest::suggest_staged(&f.work).is_err(),
        "nothing staged yet"
    );
    sh(&f.work, &["add", "src/search.ts"]);
    let s = suggest::suggest_staged(&f.work).unwrap();
    assert_eq!(
        s.summary,
        "Add highlightMatch and update search in search.ts"
    );
    assert_eq!(s.description, "");
    write(
        &f,
        "src/box.ts",
        "import { highlightMatch } from './search';\nexport const box = highlightMatch('x');\n",
    );
    sh(&f.work, &["add", "src/box.ts"]);
    sh(&f.work, &["mv", "gone.txt", "kept.txt"]);
    let s = suggest::suggest_staged(&f.work).unwrap();
    assert_eq!(s.summary, "Update kept, box and 1 more (3 files)");
    assert_eq!(
        s.description,
        "- kept.txt: renamed from gone.txt\n- src/box.ts: new file with box\n- src/search.ts: added highlightMatch; changed search"
    );
}

#[test]
fn splits_by_evidence_and_commits_single_lines() {
    let f = plain_repo();
    identity(&f);
    write(&f, "src/search.ts", SEARCH_V1);
    write(&f, "web/footer.css", ".footer {\n  color: red;\n}\n");
    write(&f, "README.md", "# Demo\n");
    sh(&f.work, &["add", "."]);
    sh(&f.work, &["commit", "-q", "-m", "base 2"]);
    let base = rev_of(&f, "HEAD");
    write(&f, "src/search.ts", SEARCH_V2);
    write(
        &f,
        "src/box.ts",
        "import { highlightMatch } from './search';\nexport const box = highlightMatch('x');\n",
    );
    write(&f, "web/footer.css", ".footer {\n  color: blue;\n}\n");
    write(&f, "README.md", "# Demo\n\nSearch highlights matches.\n");
    write(
        &f,
        "f.txt",
        "1\nTWO\n3\n4\n5\n6\n7\n8\n9\n10\n11\n12\n13\nFOURTEEN\n15\n",
    );
    std::fs::remove_file(f.work.join("gone.txt")).unwrap();
    // Something staged beforehand does not matter.
    sh(&f.work, &["add", "web/footer.css"]);
    let before_diff = sh(&f.work, &["diff", "HEAD", "--stat"]);

    let p = autosplit::propose(&f.work).unwrap();
    let unit = |id: &String| p.units.iter().find(|u| &u.id == id).unwrap();
    let groups: Vec<Vec<(String, String)>> = p
        .groups
        .iter()
        .map(|g| {
            g.units
                .iter()
                .map(|id| (unit(id).path.clone(), unit(id).symbol.clone()))
                .collect()
        })
        .collect();
    let pair = |a: &str, b: &str| (a.to_string(), b.to_string());
    assert_eq!(
        groups,
        [
            vec![
                pair("src/box.ts", "new file"),
                pair("src/search.ts", "search"),
                pair("src/search.ts", "highlightMatch")
            ],
            vec![pair("web/footer.css", ".footer")],
            vec![pair("README.md", "top level")],
        ]
    );
    let summaries: Vec<&str> = p.groups.iter().map(|g| g.summary.as_str()).collect();
    assert_eq!(
        summaries,
        [
            "Add highlightMatch and use it in box",
            "Update .footer in footer.css",
            "Update README.md"
        ]
    );
    // Blocks without evidence are left uncommitted, with the reason.
    let grouped: Vec<&String> = p.groups.iter().flat_map(|g| &g.units).collect();
    let mut unsure: Vec<(&str, &str)> = p
        .units
        .iter()
        .filter(|u| !grouped.contains(&&u.id))
        .map(|u| (u.path.as_str(), u.symbol.as_str()))
        .collect();
    unsure.sort();
    assert_eq!(
        unsure,
        [("f.txt", "top level"), ("gone.txt", "deleted file"),]
    );
    let reason = |path: &str, symbol: &str| {
        p.units
            .iter()
            .find(|u| u.path == path && u.symbol == symbol)
            .unwrap()
            .reason
            .clone()
    };
    assert_eq!(
        reason("src/box.ts", "new file"),
        "Uses highlightMatch from search.ts."
    );
    assert_eq!(
        reason("src/search.ts", "highlightMatch"),
        "Adds highlightMatch, used in box.ts."
    );
    assert_eq!(
        reason("web/footer.css", ".footer"),
        "Only change in its folder."
    );
    let box_unit = p.units.iter().find(|u| u.path == "src/box.ts").unwrap();
    // The blank line before the new function goes with it.
    let hm = p
        .units
        .iter()
        .find(|u| u.symbol == "highlightMatch")
        .unwrap();
    let names: Vec<&str> = box_unit.uses.iter().map(|u| u.name.as_str()).collect();
    assert_eq!(names, ["highlightMatch"]);
    assert_eq!(box_unit.uses[0].by, std::slice::from_ref(&hm.id));
    assert_eq!(hm.lines.len(), 4);
    assert!(hm.lines.iter().all(|l| !l.id.is_empty()));

    // Commit line 2 of f.txt with the search change; leave line 14 and gone.txt out.
    let ftxt = p.units.iter().find(|u| u.path == "f.txt").unwrap();
    assert_eq!(ftxt.lines.len(), 4);
    let line2: Vec<String> = ftxt
        .lines
        .iter()
        .filter(|l| l.old_no == Some(2) || l.new_no == Some(2))
        .map(|l| l.id.clone())
        .collect();
    assert_eq!(line2.len(), 2);
    let search = p.units.iter().find(|u| u.symbol == "search").unwrap();
    // search has no link of its own; it joins the only commit touching its file.
    assert_eq!(
        search.reason,
        "No link found; every other change in this file is in this commit."
    );
    // Move it out by hand, as on the board, to commit it later with a line of f.txt.
    let mut commit_groups: Vec<autosplit::CommitGroup> = p
        .groups
        .iter()
        .map(|g| autosplit::CommitGroup {
            message: g.summary.clone(),
            units: g
                .units
                .iter()
                .filter(|u| **u != search.id)
                .cloned()
                .collect(),
            ..Default::default()
        })
        .collect();
    let mut extra = line2.clone();
    extra.push(search.id.clone());
    commit_groups.push(autosplit::CommitGroup {
        message: "Trim queries".into(),
        units: extra,
        ..Default::default()
    });
    // Message suggestions take single lines too.
    assert_eq!(
        autosplit::message_for_units(&f.work, &line2)
            .unwrap()
            .summary,
        "Update f.txt"
    );
    let msg = autosplit::commit_all(&f.work, &commit_groups, true).unwrap();
    assert_eq!(msg, "Created 4 commits. 2 changes left uncommitted.");
    assert_eq!(
        sh(
            &f.work,
            &["log", "--reverse", "--format=%s", &format!("{base}..HEAD")]
        ),
        "Add highlightMatch and use it in box\nUpdate .footer in footer.css\nUpdate README.md\nTrim queries"
    );
    // The first commit has the new function but not the trimmed search.
    let first = sh(&f.work, &["show", "HEAD~3:src/search.ts"]);
    assert_eq!(
        first,
        "export function search(q: string) {
  return q;
}

export function highlightMatch(s: string) {
  return `<b>${s}</b>`;
}"
    );
    assert_eq!(
        sh(&f.work, &["show", "HEAD:src/search.ts"]),
        SEARCH_V2.trim_end()
    );
    let committed_f = sh(&f.work, &["show", "HEAD:f.txt"]);
    assert_eq!(committed_f.lines().nth(1), Some("TWO"));
    assert_eq!(committed_f.lines().nth(13), Some("14"));
    assert!(sh(&f.work, &["ls-tree", "--name-only", "HEAD"]).contains("gone.txt"));
    let status = sh(&f.work, &["status", "--porcelain"]);
    assert!(
        status.contains("M f.txt") && status.contains("D gone.txt"),
        "{status}"
    );
    // Left-out lines stay as unstaged changes; nothing is left in the index.
    assert_eq!(sh(&f.work, &["diff", "--cached", "--name-only"]), "");
    assert_eq!(
        std::fs::read_to_string(f.work.join("f.txt"))
            .unwrap()
            .lines()
            .nth(13),
        Some("FOURTEEN")
    );

    // A stale proposal is refused.
    assert!(
        autosplit::commit_all(&f.work, &commit_groups, true)
            .unwrap_err()
            .contains("changed since")
    );

    undo::undo_last(&f.work).unwrap();
    assert_eq!(rev_of(&f, "HEAD"), base);
    assert_eq!(sh(&f.work, &["diff", "HEAD", "--stat"]), before_diff);
}

#[test]
fn split_evidence_renames_moves_formatting_comments_and_lock_files() {
    let f = plain_repo();
    identity(&f);
    let files: &[(&str, &str)] = &[
        (
            "src/api.ts",
            "export function fetchRepo(id: string) {\n  return id;\n}\n",
        ),
        (
            "src/app.ts",
            "import { fetchRepo } from './api';\nexport function start() {\n  return fetchRepo('a');\n}\n",
        ),
        (
            "src/list.ts",
            "import { fetchRepo } from './api';\nexport function list() {\n  return [fetchRepo('b')];\n}\n",
        ),
        (
            "src/util.ts",
            "export function pad(s: string) {\n  return s.padStart(2, '0');\n}\n\nexport function other() {\n  return 1;\n}\n",
        ),
        (
            "src/fmt.ts",
            "export function f(a:number,b:number) {\n  return a+b;\n}\n",
        ),
        ("src/notes.ts", "export const x = 1;\n"),
        (
            "src/old.ts",
            "export function slugify(s: string) {\n  const lower = s.toLowerCase();\n  const dashed = lower.replace(/ +/g, '-');\n  return dashed.trim();\n}\n",
        ),
        (
            "package.json",
            "{\n  \"name\": \"demo\",\n  \"dependencies\": {\n    \"vue\": \"^3.5.12\"\n  }\n}\n",
        ),
        ("pnpm-lock.yaml", "lockfileVersion: '9.0'\nvue: 3.5.12\n"),
    ];
    for (p, t) in files {
        write(&f, p, t);
    }
    sh(&f.work, &["add", "."]);
    sh(&f.work, &["commit", "-q", "-m", "evidence base"]);
    for (p, t) in files {
        write(&f, p, &t.replace("fetchRepo", "loadRepo"));
    }
    write(
        &f,
        "src/util.ts",
        "export function pad(s: string) {\n  return s.padStart(2, '0');\n}\n\nexport function other() {\n  return slugify(loadRepo('x'));\n}\n",
    );
    write(
        &f,
        "src/fmt.ts",
        "export function f(a: number, b: number) {\n  return a + b;\n}\n",
    );
    write(&f, "src/notes.ts", "// explains x\nexport const x = 1;\n");
    std::fs::remove_file(f.work.join("src/old.ts")).unwrap();
    write(&f, "src/text.ts", files[6].1);
    write(&f, "package.json", &files[7].1.replace("3.5.12", "3.5.13"));
    write(
        &f,
        "pnpm-lock.yaml",
        &files[8].1.replace("3.5.12", "3.5.13"),
    );

    let p = autosplit::propose(&f.work).unwrap();
    let unit = |id: &String| p.units.iter().find(|u| &u.id == id).unwrap();
    let got: Vec<(String, Vec<String>)> = p
        .groups
        .iter()
        .map(|g| {
            let mut members: Vec<String> = g
                .units
                .iter()
                .map(|id| format!("{} {}", unit(id).path, unit(id).symbol))
                .collect();
            members.sort();
            (g.summary.clone(), members)
        })
        .collect();
    let s = |v: &[&str]| v.iter().map(|x| x.to_string()).collect::<Vec<_>>();
    assert_eq!(
        got,
        [
            (
                "Update vue to 3.5.13".to_string(),
                s(&["package.json dependencies", "pnpm-lock.yaml whole file"])
            ),
            (
                "Rename fetchRepo to loadRepo (3 files)".to_string(),
                s(&[
                    "src/api.ts loadRepo",
                    "src/app.ts imports",
                    "src/app.ts start",
                    "src/list.ts imports",
                    "src/list.ts list"
                ])
            ),
            (
                "Move slugify to text.ts".to_string(),
                s(&["src/old.ts deleted file", "src/text.ts new file"])
            ),
            // It uses both of the commits above, so it comes after them.
            (
                "Update other in util.ts".to_string(),
                s(&["src/util.ts other"])
            ),
            ("Format fmt.ts".to_string(), s(&["src/fmt.ts f"])),
            (
                "Update comments in notes.ts".to_string(),
                s(&["src/notes.ts top level"])
            ),
        ]
    );
    let other = p.units.iter().find(|u| u.symbol == "other").unwrap();
    assert_eq!(
        other.reason,
        "Uses loadRepo (api.ts) and slugify (text.ts), which are committed before it."
    );
    let api = p.units.iter().find(|u| u.path == "src/api.ts").unwrap();
    assert_eq!(api.label, "fetchRepo renamed to loadRepo");
    let reasons: Vec<&str> = ["src/text.ts", "src/fmt.ts", "pnpm-lock.yaml"]
        .iter()
        .map(|path| {
            p.units
                .iter()
                .find(|u| u.path == *path)
                .unwrap()
                .reason
                .as_str()
        })
        .collect();
    assert_eq!(
        reasons,
        [
            "Moved from old.ts.",
            "Formatting only.",
            "Manifest and lock file change together."
        ]
    );
}

#[test]
fn private_names_in_other_files_link_nothing() {
    let f = plain_repo();
    sh(&f.work, &["checkout", "-q", "-b", "work"]);
    let script = "import { rmSync } from 'node:fs';
function load(page) {
  rmSync(page);
}
load('x');
";
    let view = "import { load } from './data';
export function show() {
  return load();
}
";
    // The splitter: the view does not use the script's private load.
    write(&f, "scripts/shots.mjs", script);
    write(&f, "src/view.ts", view);
    let p = autosplit::propose(&f.work).unwrap();
    let view_unit = p.units.iter().find(|u| u.path == "src/view.ts").unwrap();
    assert!(view_unit.uses.is_empty(), "{:?}", view_unit.uses);
    // The branch suggestion: the two commits do not build on each other.
    sh(&f.work, &["add", "scripts"]);
    sh(&f.work, &["commit", "-q", "-m", "Add a screenshot script"]);
    let a = rev_of(&f, "HEAD");
    sh(&f.work, &["add", "src"]);
    sh(&f.work, &["commit", "-q", "-m", "Show the loaded data"]);
    let b = rev_of(&f, "HEAD");
    let got = autosplit::suggest_branches(&f.work, &[a, b]).unwrap();
    assert_eq!(got.len(), 2, "{got:?}");
}

#[test]
fn suggests_branches_from_dependencies() {
    let f = plain_repo();
    sh(&f.work, &["checkout", "-q", "-b", "work"]);
    let step = |files: &[(&str, &str)], msg: &str| {
        for (p, t) in files {
            write(&f, p, t);
        }
        sh(&f.work, &["add", "."]);
        sh(&f.work, &["commit", "-q", "-m", msg]);
        rev_of(&f, "HEAD")
    };
    let a = step(
        &[(
            "src/util.ts",
            "export function formatDate(d: Date) {\n  return d.toISOString();\n}\n",
        )],
        "Add formatDate helper",
    );
    let b = step(&[("notes.txt", "unrelated\n")], "Write notes");
    let c = step(
        &[(
            "src/app.ts",
            "import { formatDate } from './util';\nconsole.log(formatDate(new Date()));\n",
        )],
        "Show the date in the app",
    );
    let d = step(
        &[(
            "src/util.ts",
            "export function formatDate(d: Date) {\n  return d.toLocaleDateString();\n}\n",
        )],
        "Use local dates",
    );
    let e = step(
        &[(
            "f.txt",
            "1\n2\n3\n4\n5\n6\n7\n8\n9\n10\n11\n12\n13\n14\nfifteen\n",
        )],
        "Tweak the last line",
    );
    let got = autosplit::suggest_branches(
        &f.work,
        &[a.clone(), b.clone(), c.clone(), d.clone(), e.clone()],
    )
    .unwrap();
    let names: Vec<(&str, usize)> = got
        .iter()
        .map(|g| (g.name.as_str(), g.commits.len()))
        .collect();
    assert_eq!(
        names,
        [
            ("feat/format-date-helper", 3),
            ("feat/write-notes", 1),
            ("feat/tweak-last-line", 1)
        ]
    );
    assert_eq!(got[0].commits, [a, c, d]);
}

#[test]
fn split_commits_partial_hunks_of_crlf_files() {
    let f = plain_repo();
    identity(&f);
    sh(&f.work, &["config", "core.autocrlf", "true"]);
    write(
        &f,
        "a.ts",
        "export function one() {\r\n  return 1;\r\n}\r\n\r\nexport function two() {\r\n  return 2;\r\n}\r\n",
    );
    sh(&f.work, &["add", "."]);
    sh(&f.work, &["commit", "-q", "-m", "crlf base"]);
    write(
        &f,
        "a.ts",
        "export function one() {\r\n  return 11;\r\n}\r\n\r\nexport function two() {\r\n  return 22;\r\n}\r\n",
    );
    let p = autosplit::propose(&f.work).unwrap();
    let units: Vec<&autosplit::Unit> = p.units.iter().filter(|u| u.path == "a.ts").collect();
    assert_eq!(
        units.iter().map(|u| u.label.as_str()).collect::<Vec<_>>(),
        ["one", "two"]
    );
    let groups = [
        autosplit::CommitGroup {
            message: "one".into(),
            units: vec![units[0].id.clone()],
            ..Default::default()
        },
        autosplit::CommitGroup {
            message: "two".into(),
            units: vec![units[1].id.clone()],
            ..Default::default()
        },
    ];
    autosplit::commit_all(&f.work, &groups, true).unwrap();
    assert_eq!(
        sh(&f.work, &["show", "HEAD~1:a.ts"])
            .matches("return")
            .collect::<Vec<_>>()
            .len(),
        2
    );
    assert!(
        sh(&f.work, &["show", "HEAD~1:a.ts"])
            .contains("return 11;\n}\n\nexport function two() {\n  return 2;")
    );
    assert_eq!(sh(&f.work, &["status", "--porcelain"]), "");
}

// ---- M14: queue, drip-feed pushes, spread dates ----

use crate::{queue, redate};

/// The fixture with a checked-out branch `timed` holding three commits no remote has.
fn timed_repo() -> (Fixture, PathBuf, [String; 3]) {
    let f = fixture();
    identity(&f);
    sh(&f.work, &["checkout", "-q", "-b", "timed"]);
    let mut hashes = Vec::new();
    for i in 1..=3 {
        write(&f, &format!("t{i}.txt"), &format!("{i}\n"));
        sh(&f.work, &["add", "."]);
        sh(&f.work, &["commit", "-q", "-m", &format!("Timed {i}")]);
        hashes.push(rev_of(&f, "HEAD"));
    }
    let dir = f.root.join("config");
    (f, dir, hashes.try_into().unwrap())
}

fn origin_rev(f: &Fixture, r: &str) -> Option<String> {
    let out = Command::new("git")
        .current_dir(f.root.join("origin.git"))
        .args(["rev-parse", "-q", "--verify", r])
        .output()
        .unwrap();
    out.status
        .success()
        .then(|| String::from_utf8_lossy(&out.stdout).trim().to_string())
}

#[test]
fn drip_feed_pushes_one_commit_at_a_time_and_stops_when_the_branch_moves() {
    let (f, dir, [c1, c2, _c3]) = timed_repo();
    let src = queue::drip_source(&f.work, "timed").unwrap();
    assert_eq!(src.remote, "origin");
    assert_eq!(src.commits.len(), 3);
    let t = now();
    let items = queue::add_drip(&dir, &f.work, "timed", &[t - 10, t + 1000, t + 2000]).unwrap();
    assert_eq!(
        items[1].label,
        format!("Push 2 of 3 of timed to origin: {} Timed 2", &c2[..7])
    );

    let out = queue::run_due(&dir, t);
    assert_eq!(out.len(), 1, "{out:?}");
    assert!(out[0].ok, "{out:?}");
    assert_eq!(origin_rev(&f, "timed").as_deref(), Some(c1.as_str()));
    assert!(
        queue::run_due(&dir, t + 10).is_empty(),
        "the next step is not due yet"
    );

    queue::run_due(&dir, t + 1000);
    assert_eq!(origin_rev(&f, "timed").as_deref(), Some(c2.as_str()));

    // A new local commit: the last step refuses and stays queued with the reason.
    write(&f, "t4.txt", "4\n");
    sh(&f.work, &["add", "."]);
    sh(&f.work, &["commit", "-q", "-m", "Timed 4"]);
    let out = queue::run_due(&dir, t + 2000);
    assert!(!out[0].ok);
    assert!(
        out[0]
            .message
            .contains("timed has changed since this was scheduled"),
        "{}",
        out[0].message
    );
    assert_eq!(origin_rev(&f, "timed").as_deref(), Some(c2.as_str()));
    let list = queue::list(&dir).unwrap();
    let failed = list
        .iter()
        .find(|i| i.state == queue::State::Failed)
        .unwrap();
    assert_eq!(failed.step, Some(3));

    // Cancel it; a whole-branch push sends the rest and sets the upstream.
    queue::cancel(&dir, &failed.id, true).unwrap();
    queue::add_push(&dir, &f.work, "timed", t).unwrap();
    let out = queue::run_due(&dir, now());
    assert!(out[0].ok, "{out:?}");
    assert_eq!(origin_rev(&f, "timed"), Some(rev_of(&f, "timed")));
    assert_eq!(sh(&f.work, &["config", "branch.timed.remote"]), "origin");
    assert!(
        queue::add_push(&dir, &f.work, "timed", t)
            .unwrap_err()
            .contains("already has every commit")
    );
    assert!(!queue::has_pending(&dir));
}

#[test]
fn scheduled_commit_uses_what_was_staged_and_refuses_a_moved_branch() {
    let (f, dir, [_, _, c3]) = timed_repo();
    assert!(
        queue::add_commit(&dir, &f.work, "Later", now())
            .unwrap_err()
            .contains("Nothing is staged")
    );
    write(&f, "t1.txt", "staged\n");
    sh(&f.work, &["add", "t1.txt"]);
    let item = queue::add_commit(&dir, &f.work, "Commit later\n\nWith a body.", now() - 5).unwrap();
    assert_eq!(item.label, "Commit on timed: Commit later");
    // Edits made after scheduling are not part of it.
    write(&f, "t1.txt", "changed afterwards\n");
    let out = queue::run_due(&dir, now());
    assert!(out[0].ok, "{out:?}");
    assert_eq!(sh(&f.work, &["show", "HEAD:t1.txt"]), "staged");
    assert_eq!(rev_of(&f, "HEAD~1"), c3);
    assert_eq!(
        sh(&f.work, &["log", "-1", "--format=%B"]),
        "Commit later\n\nWith a body."
    );
    assert_eq!(sh(&f.work, &["status", "--porcelain"]), "M t1.txt");
    assert_eq!(sh(&f.work, &["for-each-ref", "refs/git-manager/queue"]), "");

    sh(&f.work, &["add", "t1.txt"]);
    queue::add_commit(&dir, &f.work, "Second", now() - 5).unwrap();
    sh(&f.work, &["commit", "-q", "-m", "Made by hand"]);
    let out = queue::run_due(&dir, now());
    assert!(!out[0].ok);
    assert!(
        out[0].message.contains("timed has moved"),
        "{}",
        out[0].message
    );
    let failed = queue::list(&dir)
        .unwrap()
        .into_iter()
        .find(|i| i.state == queue::State::Failed)
        .unwrap();
    queue::cancel(&dir, &failed.id, false).unwrap();
    assert_eq!(sh(&f.work, &["for-each-ref", "refs/git-manager/queue"]), "");
}

#[test]
fn spreads_dates_of_unpushed_commits_and_undoes() {
    let (f, _dir, hashes) = timed_repo();
    let trees = || sh(&f.work, &["log", "--format=%T %s", "-3", "timed"]);
    let before_trees = trees();
    let src = redate::load(&f.work, "timed").unwrap();
    assert_eq!(
        src.commits
            .iter()
            .map(|c| c.hash.clone())
            .collect::<Vec<_>>(),
        hashes
    );
    assert!(src.checked_out);
    let base = src.base_time.unwrap();
    let dates: Vec<redate::NewDate> = hashes
        .iter()
        .enumerate()
        .map(|(i, h)| redate::NewDate {
            hash: h.clone(),
            time: base + 10 * (i as i64 + 1),
            offset: 60,
        })
        .collect();
    let msg = redate::apply(&f.work, "timed", &dates).unwrap();
    assert_eq!(msg, "Spread the dates of 3 commits on timed.");
    assert_eq!(trees(), before_trees);
    let got = sh(
        &f.work,
        &["log", "--reverse", "--format=%at %ct %ai", "-3", "timed"],
    );
    let want: Vec<String> = (1..=3).map(|i| format!("{0} {0}", base + 10 * i)).collect();
    for (line, w) in got.lines().zip(&want) {
        assert!(
            line.starts_with(w.as_str()) && line.ends_with("+0100"),
            "{line}"
        );
    }
    assert_eq!(sh(&f.work, &["status", "--porcelain"]), "");
    undo::undo_last(&f.work).unwrap();
    assert_eq!(rev_of(&f, "timed"), hashes[2]);

    // Only the last two, out of order: refused.
    let mut late = vec![dates[1].clone(), dates[2].clone()];
    late[1].time = late[0].time - 1;
    assert!(
        redate::apply(&f.work, "timed", &late)
            .unwrap_err()
            .contains("order")
    );
    // Pushed commits are refused.
    sh(&f.work, &["push", "-q", "origin", "timed"]);
    assert!(redate::load(&f.work, "timed").unwrap().commits.is_empty());
    assert!(
        redate::apply(&f.work, "timed", &dates)
            .unwrap_err()
            .contains("pushed")
    );
}

// ---- M16: default branch, naming, commit to new branch, moving commits off a branch ----

use crate::branching;

#[test]
fn default_branch_detection_order() {
    let f = fixture();
    let info = branches::list(&f.work).unwrap();
    assert_eq!(
        (info.default_branch.as_deref(), info.default_source.as_str()),
        (Some("main"), "origin/HEAD")
    );
    // A branch chosen in Settings wins and pairs with its own upstream (wip has none).
    branching::install_for(
        &f.work,
        branching::RepoBranching {
            default_branch: "wip".into(),
            ..Default::default()
        },
    );
    let info = branches::list(&f.work).unwrap();
    assert_eq!(
        (info.default_branch.as_deref(), info.default_source.as_str()),
        (Some("wip"), "setting")
    );
    assert_eq!(info.default_remote_branch, None);
    branching::install_for(&f.work, Default::default());
    // Without origin/HEAD: GitHub's default, then init.defaultBranch, then the usual names. A
    // local empty init.defaultBranch hides whatever the machine has configured.
    sh(&f.work, &["remote", "set-head", "origin", "-d"]);
    sh(&f.work, &["config", "init.defaultBranch", ""]);
    branching::remember_github_default(&f.work, "wip");
    let info = branches::list(&f.work).unwrap();
    assert_eq!(
        (info.default_branch.as_deref(), info.default_source.as_str()),
        (Some("wip"), "github")
    );
    branching::remember_github_default(&f.work, "gone-on-github");
    sh(&f.work, &["config", "init.defaultBranch", "feature/footer"]);
    let info = branches::list(&f.work).unwrap();
    assert_eq!(
        (info.default_branch.as_deref(), info.default_source.as_str()),
        (Some("feature/footer"), "init.defaultBranch")
    );
    sh(&f.work, &["config", "init.defaultBranch", ""]);
    let info = branches::list(&f.work).unwrap();
    assert_eq!(
        (info.default_branch.as_deref(), info.default_source.as_str()),
        (Some("main"), "name")
    );
    assert_eq!(info.default_remote_branch.as_deref(), Some("origin/main"));
}

#[test]
fn commits_to_a_new_branch_and_leaves_the_current_one() {
    let f = plain_repo();
    identity(&f);
    let base = rev_of(&f, "HEAD");
    assert!(
        changes::commit_to_new_branch(&f.work, "feat/two", "Change two")
            .unwrap_err()
            .contains("Nothing is staged")
    );
    write(
        &f,
        "f.txt",
        "1
TWO
3
4
5
6
7
8
9
10
11
12
13
14
15
",
    );
    write(
        &f,
        "other.txt",
        "not staged
",
    );
    sh(&f.work, &["add", "f.txt"]);
    assert!(changes::commit_to_new_branch(&f.work, "main", "x").is_err());
    let hash = changes::commit_to_new_branch(&f.work, "feat/two", "Change two").unwrap();
    assert_eq!(sh(&f.work, &["branch", "--show-current"]), "feat/two");
    assert_eq!(rev_of(&f, "main"), base);
    assert_eq!(rev_of(&f, "feat/two"), hash);
    assert_eq!(rev_of(&f, "feat/two~1"), base);
    // What was not staged stays uncommitted.
    assert_eq!(sh(&f.work, &["status", "--porcelain"]), "?? other.txt");
    assert_eq!(branching::unique(&f.work, "feat/two"), "feat/two-2");
}

#[test]
fn moves_commits_off_the_checked_out_branch_and_undoes() {
    let f = plain_repo();
    identity(&f);
    let base = rev_of(&f, "HEAD");
    commit(&f.work, "a.txt", "Add the search box");
    commit(&f.work, "b.txt", "Fix the footer");
    let tip = rev_of(&f, "HEAD");
    write(
        &f, "f.txt", "changed
",
    );

    let source = resplit::load(&f.work, "main", Some(&base)).unwrap();
    assert_eq!(source.names, ["feat/search-box", "fix/footer"]);
    let groups = [
        group("feat/search-box", &[&source.commits[0].hash]),
        group("fix/footer", &[&source.commits[1].hash]),
    ];
    // An uncommitted change in a file the commits touch blocks the move, and nothing happens.
    write(
        &f, "b.txt", "edited
",
    );
    let err = resplit::create(
        &f.work,
        "main",
        &base,
        &base,
        &groups,
        &resplit::Finish {
            delete_source: false,
            merge_into: None,
            move_off: true,
            into_children: false,
        },
    )
    .unwrap_err();
    assert!(err.contains("b.txt"), "{err}");
    assert_eq!(rev_of(&f, "main"), tip);
    sh(&f.work, &["checkout", "--", "b.txt"]);
    // Leaving a commit out would drop it.
    assert!(
        resplit::create(
            &f.work,
            "main",
            &base,
            &base,
            &groups[..1],
            &resplit::Finish {
                delete_source: false,
                merge_into: None,
                move_off: true,
                into_children: false
            }
        )
        .unwrap_err()
        .contains("drop")
    );

    let msg = resplit::create(
        &f.work,
        "main",
        &base,
        &base,
        &groups,
        &resplit::Finish {
            delete_source: false,
            merge_into: None,
            move_off: true,
            into_children: false,
        },
    )
    .unwrap();
    assert!(msg.contains("moved the commits off main"), "{msg}");
    assert_eq!(rev_of(&f, "main"), base);
    assert_eq!(rev_of(&f, "feat/search-box~1"), base);
    assert_eq!(rev_of(&f, "fix/footer~1"), base);
    assert!(!f.work.join("a.txt").exists() && !f.work.join("b.txt").exists());
    // The unrelated uncommitted change is still there.
    assert_eq!(sh(&f.work, &["status", "--porcelain"]), "M f.txt");

    undo::undo_last(&f.work).unwrap();
    assert_eq!(rev_of(&f, "main"), tip);
    assert!(sh(&f.work, &["branch", "--list", "fix/footer"]).is_empty());
    assert!(f.work.join("b.txt").exists());
    assert_eq!(sh(&f.work, &["status", "--porcelain"]), "M f.txt");
}

#[test]
fn moves_commits_off_a_branch_that_is_not_checked_out() {
    let f = plain_repo();
    identity(&f);
    let base = rev_of(&f, "HEAD");
    sh(&f.work, &["checkout", "-q", "-b", "testing"]);
    commit(&f.work, "a.txt", "Add the search box");
    let tip = rev_of(&f, "HEAD");
    sh(&f.work, &["checkout", "-q", "main"]);
    let source = resplit::load(&f.work, "testing", Some(&base)).unwrap();
    let groups = [group("feat/search-box", &[&source.commits[0].hash])];
    resplit::create(
        &f.work,
        "testing",
        &base,
        &base,
        &groups,
        &resplit::Finish {
            delete_source: false,
            merge_into: None,
            move_off: true,
            into_children: false,
        },
    )
    .unwrap();
    assert_eq!(rev_of(&f, "testing"), base);
    assert_eq!(rev_of(&f, "feat/search-box"), tip);
}

/// Uncommitted changes for the split-to-branches tests: a helper and a user of it, which
/// belong on one branch, and an unrelated note. One group each, in that order: helper, note,
/// user.
fn split_onto_branches_fixture() -> (Fixture, Vec<autosplit::CommitGroup>) {
    let f = plain_repo();
    identity(&f);
    write(
        &f,
        "src/util.ts",
        "export function formatDate(d: Date) {\n  return d.toISOString();\n}\n",
    );
    write(
        &f,
        "src/app.ts",
        "import { formatDate } from './util';\nconsole.log(formatDate(new Date()));\n",
    );
    write(&f, "notes.txt", "unrelated\n");
    let p = autosplit::propose(&f.work).unwrap();
    let units = |path: &str| -> Vec<String> {
        p.units
            .iter()
            .filter(|u| u.path == path)
            .map(|u| u.id.clone())
            .collect()
    };
    let group = |message: &str, path: &str| autosplit::CommitGroup {
        message: message.into(),
        units: units(path),
        ..Default::default()
    };
    let groups = vec![
        group("Add formatDate helper", "src/util.ts"),
        group("Write notes", "notes.txt"),
        group("Show the date in the app", "src/app.ts"),
    ];
    (f, groups)
}

fn head_time(f: &Fixture) -> i64 {
    sh(&f.work, &["show", "-s", "--format=%ct", "HEAD"])
        .parse()
        .unwrap()
}

#[test]
fn split_commits_go_to_suggested_branches_and_merge_back() {
    let (f, mut groups) = split_onto_branches_fixture();
    let base = rev_of(&f, "HEAD");
    let names = autosplit::suggest_split_branches(&f.work, &groups).unwrap();
    assert!(names.iter().all(|n| !n.is_empty()), "{names:?}");
    assert_eq!(names[0], names[2], "{names:?}");
    assert_ne!(names[0], names[1], "{names:?}");
    // The drafts behind the suggestion leave no trace.
    assert_eq!(rev_of(&f, "HEAD"), base);
    assert_eq!(sh(&f.work, &["diff", "--cached", "--name-only"]), "");

    let t0 = head_time(&f);
    for (i, g) in groups.iter_mut().enumerate() {
        g.branch = names[i].clone();
        g.time = Some(t0 - 10 * 3600 + 3600 * (i as i64 + 1));
        g.offset = 60;
    }
    let msg = autosplit::commit_all(&f.work, &groups, true).unwrap();
    assert_eq!(
        msg,
        format!(
            "Created 3 commits on {}, {}, and merged into main.",
            names[0], names[1]
        )
    );
    let (a, b) = (&names[0], &names[1]);
    assert_eq!(
        sh(
            &f.work,
            &["log", "--reverse", "--format=%s", &format!("{base}..{a}")]
        ),
        "Add formatDate helper\nShow the date in the app"
    );
    assert_eq!(
        sh(&f.work, &["log", "--format=%s", &format!("{base}..{b}")]),
        "Write notes"
    );
    assert_eq!(
        sh(
            &f.work,
            &[
                "log",
                "--first-parent",
                "--format=%s",
                &format!("{base}..main")
            ]
        ),
        format!("Merge branch '{b}'\nMerge branch '{a}'")
    );
    // The staggered dates hold for author and committer, also on the copied commit.
    let third = t0 - 7 * 3600;
    assert_eq!(
        sh(&f.work, &["log", "-1", "--format=%at %ct %ai", a]),
        format!(
            "{third} {third} {}",
            sh(&f.work, &["log", "-1", "--format=%ai", a])
        )
    );
    assert!(sh(&f.work, &["log", "-1", "--format=%ai", a]).ends_with("+0100"));
    assert_eq!(
        sh(&f.work, &["log", "-1", "--format=%ct", b]),
        (t0 - 8 * 3600).to_string()
    );
    assert_eq!(sh(&f.work, &["status", "--porcelain"]), "");

    // One Undo: the changes are uncommitted again and the branches are gone.
    undo::undo_last(&f.work).unwrap();
    assert_eq!(rev_of(&f, "HEAD"), base);
    assert_eq!(sh(&f.work, &["branch", "--list", a, b]), "");
    assert_eq!(
        std::fs::read_to_string(f.work.join("notes.txt")).unwrap(),
        "unrelated\n"
    );
}

#[test]
fn split_commits_move_to_new_branches_without_merging_back() {
    let (f, mut groups) = split_onto_branches_fixture();
    let base = rev_of(&f, "HEAD");
    groups[1].branch = "notes".into();
    let msg = autosplit::commit_all(&f.work, &groups, false).unwrap();
    assert_eq!(
        msg,
        "Created 3 commits: 2 on main, 1 on notes. The changes on notes left the work tree; switch to it to see them."
    );
    assert_eq!(
        sh(
            &f.work,
            &["log", "--reverse", "--format=%s", &format!("{base}..main")]
        ),
        "Add formatDate helper\nShow the date in the app"
    );
    assert_eq!(
        sh(&f.work, &["log", "--format=%s", &format!("{base}..notes")]),
        "Write notes"
    );
    assert!(!f.work.join("notes.txt").exists());
    assert_eq!(sh(&f.work, &["status", "--porcelain"]), "");

    // The first Undo takes back the move: every commit on main, the note back in the files.
    undo::undo_last(&f.work).unwrap();
    assert_eq!(
        sh(&f.work, &["rev-list", "--count", &format!("{base}..main")]),
        "3"
    );
    assert!(f.work.join("notes.txt").exists());
    assert_eq!(sh(&f.work, &["branch", "--list", "notes"]), "");
    // The second takes back the commits.
    undo::undo_last(&f.work).unwrap();
    assert_eq!(rev_of(&f, "HEAD"), base);
    assert!(f.work.join("notes.txt").exists());
}

#[test]
fn split_onto_branches_refuses_before_changing_anything() {
    let (f, mut groups) = split_onto_branches_fixture();
    let base = rev_of(&f, "HEAD");
    sh(&f.work, &["branch", "taken"]);
    groups[1].branch = "taken".into();
    assert_eq!(
        autosplit::commit_all(&f.work, &groups, true).unwrap_err(),
        "A branch named taken already exists."
    );
    assert_eq!(rev_of(&f, "HEAD"), base);
    assert_eq!(sh(&f.work, &["diff", "--cached", "--name-only"]), "");

    let t0 = head_time(&f);
    for (g, t) in groups.iter_mut().zip([200, 100, 300]) {
        g.branch = String::new();
        g.time = Some(t0 + t);
    }
    assert_eq!(
        autosplit::commit_all(&f.work, &groups, true).unwrap_err(),
        "The dates must follow the order of the commits."
    );

    // Lines of f.txt that stay uncommitted keep its other lines from leaving for a branch.
    let mut text: Vec<String> = (1..=15).map(|n| n.to_string()).collect();
    text[1] = "TWO".into();
    text[13] = "FOURTEEN".into();
    write(&f, "f.txt", &format!("{}\n", text.join("\n")));
    let p = autosplit::propose(&f.work).unwrap();
    let line2: Vec<String> = p
        .units
        .iter()
        .filter(|u| u.path == "f.txt")
        .flat_map(|u| &u.lines)
        .filter(|l| l.old_no == Some(2) || l.new_no == Some(2))
        .map(|l| l.id.clone())
        .collect();
    assert_eq!(line2.len(), 2);
    let groups = [autosplit::CommitGroup {
        message: "Capitalize two".into(),
        units: line2,
        branch: "caps".into(),
        ..Default::default()
    }];
    assert_eq!(
        autosplit::commit_all(&f.work, &groups, false).unwrap_err(),
        "f.txt has lines left uncommitted, so the changes going to new branches cannot be taken out of it. Commit those lines too, or merge the new branches back."
    );
    assert_eq!(rev_of(&f, "HEAD"), base);
    // Merged back, the work tree keeps everything, so that is fine.
    let msg = autosplit::commit_all(&f.work, &groups, true).unwrap();
    assert!(
        msg.starts_with("Created 1 commit on caps, and merged into main."),
        "{msg}"
    );
    assert_eq!(
        std::fs::read_to_string(f.work.join("f.txt"))
            .unwrap()
            .lines()
            .nth(13),
        Some("FOURTEEN")
    );
    let status = sh(&f.work, &["status", "--porcelain"]);
    // Line 14 is still an unstaged change.
    assert!(status.lines().any(|l| l == "M f.txt"), "{status}");
    assert_eq!(sh(&f.work, &["diff", "--cached", "--name-only"]), "");
}

#[test]
fn suggested_branches_join_commits_in_the_wrong_order() {
    let f = plain_repo();
    sh(&f.work, &["checkout", "-q", "-b", "work"]);
    let step = |path: &str, text: &str, msg: &str| {
        write(&f, path, text);
        sh(&f.work, &["add", "."]);
        sh(&f.work, &["commit", "-q", "-m", msg]);
        rev_of(&f, "HEAD")
    };
    // The user comes first, the helper it calls after it.
    let user = step(
        "src/app.ts",
        "import { formatDate } from './util';\nconsole.log(formatDate(new Date()));\n",
        "Update src (2 files)",
    );
    let notes = step("notes.txt", "unrelated\n", "Write notes");
    let helper = step(
        "src/util.ts",
        "export function formatDate(d: Date) {\n  return d.toISOString();\n}\n",
        "Add formatDate helper",
    );
    let got = autosplit::suggest_branches(&f.work, &[user.clone(), notes, helper.clone()]).unwrap();
    assert_eq!(got.len(), 2, "{got:?}");
    assert_eq!(got[0].commits, [user, helper]);
    // Named after the telling subject, not "Update src (2 files)".
    assert_eq!(got[0].name, "feat/format-date-helper");
}

#[test]
fn branch_names_skip_file_counts_and_repeated_words() {
    assert_eq!(
        crate::branching::name_words("Update src-tauri/src (4 files)", 4),
        "src-tauri"
    );
    assert_eq!(
        crate::branching::name_words("Update vue to 3.5.13", 4),
        "vue-3-5-13"
    );
}

#[test]
fn a_vue_component_is_split_as_one_commit() {
    let f = plain_repo();
    identity(&f);
    let base = "<script setup lang=\"ts\">\nconst a = 1;\n</script>\n\n<template>\n  <p>{{ a }}</p>\n</template>\n";
    write(&f, "src/Comp.vue", base);
    sh(&f.work, &["add", "."]);
    sh(&f.work, &["commit", "-q", "-m", "component"]);
    write(
        &f,
        "src/Comp.vue",
        "<script setup lang=\"ts\">\nconst a = 2;\nconst shown = true;\n</script>\n\n<template>\n  <p v-if=\"shown\">{{ a }}</p>\n</template>\n",
    );
    let p = autosplit::propose(&f.work).unwrap();
    let comp: Vec<&String> = p
        .units
        .iter()
        .filter(|u| u.path == "src/Comp.vue")
        .map(|u| &u.id)
        .collect();
    assert!(comp.len() > 1, "{comp:?}");
    assert_eq!(p.groups.len(), 1, "{:?}", p.groups);
    assert!(comp.iter().all(|id| p.groups[0].units.contains(id)));
}

/// main, then an epic with a feature that adds a helper.
fn epic_repo() -> Fixture {
    let f = plain_repo();
    identity(&f);
    write(&f, "src/util.ts", "export const one = 1;\n");
    write(&f, "src/page.ts", "export const page = 1;\n");
    sh(&f.work, &["add", "."]);
    sh(&f.work, &["commit", "-q", "-m", "app"]);
    sh(&f.work, &["checkout", "-q", "-b", "M15"]);
    sh(&f.work, &["checkout", "-q", "-b", "dates"]);
    write(
        &f,
        "src/util.ts",
        "export const one = 1;\n\nexport function formatDate(d: Date) {\n  return d.toISOString();\n}\n",
    );
    sh(&f.work, &["commit", "-q", "-am", "Add formatDate helper"]);
    sh(&f.work, &["checkout", "-q", "M15"]);
    crate::nesting::set_parent(&f.work, "dates", Some("M15")).unwrap();
    f
}

#[test]
fn parents_are_stored_per_branch_and_follow_renames() {
    let f = epic_repo();
    sh(&f.work, &["branch", "sub", "dates"]);
    crate::nesting::set_parent(&f.work, "sub", Some("dates")).unwrap();
    // Any depth, but no loops.
    let err = crate::nesting::set_parent(&f.work, "M15", Some("sub")).unwrap_err();
    assert!(err.contains("would make a loop"), "{err}");
    sh(&f.work, &["branch", "-m", "dates", "feat/dates"]);
    let info = branches::list(&f.work).unwrap();
    assert_eq!(
        info.parents.get("feat/dates").map(String::as_str),
        Some("M15")
    );
    // The child's own record moved with it; the grandchild still names the old name, which is gone.
    assert!(!info.parents.contains_key("sub"));
    crate::nesting::set_parent(&f.work, "sub", Some("feat/dates")).unwrap();
    let info = branches::list(&f.work).unwrap();
    assert_eq!(
        info.parents.get("sub").map(String::as_str),
        Some("feat/dates")
    );
    // The auto brancher picks branches everywhere unless turned off for a branch.
    assert!(info.branch_off.contains(&"main".to_string()));
    crate::nesting::set_branch_off(&f.work, "M15", Some(false)).unwrap();
    let info = branches::list(&f.work).unwrap();
    assert!(!info.branch_off.contains(&"M15".to_string()));
    assert!(info.branch_off.contains(&"main".to_string()));
    crate::nesting::set_parent(&f.work, "sub", None).unwrap();
    assert!(!branches::list(&f.work).unwrap().parents.contains_key("sub"));
}

#[test]
fn a_child_merged_into_its_parent_counts_as_merged() {
    let f = epic_repo();
    let merged = |f: &Fixture| {
        branches::list(&f.work)
            .unwrap()
            .branches
            .into_iter()
            .find(|b| b.branch == "dates")
            .unwrap()
            .merged
    };
    assert!(!merged(&f));
    sh(
        &f.work,
        &["merge", "-q", "--no-ff", "-m", "Merge dates", "dates"],
    );
    assert!(merged(&f));
}

fn target(f: &Fixture, message: &str) -> Option<crate::nesting::CommitTarget> {
    crate::nesting::commit_target(&f.work, message).unwrap()
}

fn on_branch(f: &Fixture) -> String {
    sh(&f.work, &["branch", "--show-current"])
}

#[test]
fn on_an_epic_a_commit_goes_to_the_child_it_builds_on_or_a_new_one() {
    let f = epic_repo();
    // Uses the helper the child adds: onto the child.
    write(
        &f,
        "src/page.ts",
        "import { formatDate } from './util';\nexport const page = formatDate(new Date());\n",
    );
    sh(&f.work, &["add", "."]);
    let t = target(&f, "Show the date on the page").unwrap();
    assert_eq!((t.branch.as_str(), t.existing), ("dates", true));
    let before = rev_of(&f, "M15");
    let hash =
        crate::nesting::commit_to_branch(&f.work, "dates", "Show the date on the page", None)
            .unwrap();
    assert_eq!(on_branch(&f), "dates");
    assert_eq!(rev_of(&f, "dates"), hash);
    assert_eq!(rev_of(&f, "M15"), before);
    assert_eq!(sh(&f.work, &["status", "--porcelain"]), "");
    assert!(
        std::fs::read_to_string(f.work.join("src/util.ts"))
            .unwrap()
            .contains("formatDate")
    );
    assert!(
        std::fs::read_to_string(f.work.join("src/page.ts"))
            .unwrap()
            .contains("formatDate(new Date())")
    );

    // Something unrelated on the epic: a new branch under it.
    sh(&f.work, &["checkout", "-q", "M15"]);
    write(&f, "notes.md", "notes\n");
    sh(&f.work, &["add", "notes.md"]);
    let t = target(&f, "Add release notes").unwrap();
    assert!(!t.existing);
    assert_eq!(
        (t.branch.as_str(), t.start.as_str(), t.parent.as_deref()),
        ("feat/release-notes", "M15", Some("M15"))
    );
    crate::nesting::commit_to_branch(
        &f.work,
        &t.branch,
        "Add release notes",
        Some((&t.start, t.parent.as_deref())),
    )
    .unwrap();
    assert_eq!(on_branch(&f), "feat/release-notes");
    let info = branches::list(&f.work).unwrap();
    assert_eq!(
        info.parents.get("feat/release-notes").map(String::as_str),
        Some("M15")
    );

    // More work on the same notes builds on the branch's own commit: it stays.
    write(&f, "notes.md", "more notes\n");
    sh(&f.work, &["add", "notes.md"]);
    assert!(target(&f, "More notes").is_none());
    // Unless turned off, an unrelated change on that feature starts a branch next to it.
    write(&f, "src/page.ts", "export const page = 2;\n");
    sh(&f.work, &["add", "src/page.ts"]);
    sh(&f.work, &["reset", "-q", "--", "notes.md"]);
    let t = target(&f, "Fix the page constant").unwrap();
    assert_eq!(
        (t.start.as_str(), t.parent.as_deref(), t.existing),
        ("M15", Some("M15"), false)
    );
    crate::nesting::set_branch_off(&f.work, "feat/release-notes", Some(false)).unwrap();
    assert!(target(&f, "Fix the page constant").is_none());
}

#[test]
fn an_unrelated_commit_on_a_feature_starts_a_branch_next_to_it() {
    let f = epic_repo();
    sh(&f.work, &["checkout", "-q", "dates"]);
    write(&f, "notes.md", "notes\n");
    sh(&f.work, &["add", "notes.md"]);
    let t = target(&f, "Add release notes").unwrap();
    assert_eq!(
        (t.start.as_str(), t.parent.as_deref()),
        ("M15", Some("M15"))
    );
    crate::nesting::commit_to_branch(
        &f.work,
        &t.branch,
        "Add release notes",
        Some((&t.start, t.parent.as_deref())),
    )
    .unwrap();
    assert_eq!(on_branch(&f), t.branch);
    // Cut from the epic, so the feature's helper is not on it.
    assert_eq!(rev_of(&f, &format!("{}~1", t.branch)), rev_of(&f, "M15"));
    assert!(
        !std::fs::read_to_string(f.work.join("src/util.ts"))
            .unwrap()
            .contains("formatDate")
    );
    assert_eq!(sh(&f.work, &["status", "--porcelain"]), "");
    let info = branches::list(&f.work).unwrap();
    assert_eq!(info.parents.get(&t.branch).map(String::as_str), Some("M15"));
}

#[test]
fn a_fresh_branch_keeps_its_first_commit_and_main_branches_off() {
    let f = epic_repo();
    sh(&f.work, &["checkout", "-q", "-b", "fresh", "main"]);
    write(&f, "notes.md", "notes\n");
    sh(&f.work, &["add", "notes.md"]);
    assert!(
        target(&f, "Add release notes").is_none(),
        "its first story stays"
    );
    sh(&f.work, &["checkout", "-q", "main"]);
    let t = target(&f, "Add release notes").unwrap();
    assert_eq!((t.start.as_str(), t.parent), ("main", None));
    crate::nesting::commit_to_branch(
        &f.work,
        &t.branch,
        "Add release notes",
        Some((&t.start, None)),
    )
    .unwrap();
    assert_eq!(on_branch(&f), t.branch);
    assert!(
        !branches::list(&f.work)
            .unwrap()
            .parents
            .contains_key(&t.branch)
    );
}

#[test]
fn commit_to_a_child_refuses_half_staged_files_and_keeps_everything() {
    let f = epic_repo();
    write(
        &f,
        "src/page.ts",
        "import { formatDate } from './util';\nexport const page = 2;\n",
    );
    sh(&f.work, &["add", "."]);
    write(
        &f,
        "src/page.ts",
        "import { formatDate } from './util';\nexport const page = 3;\n",
    );
    let err = crate::nesting::commit_to_branch(&f.work, "dates", "Page", None).unwrap_err();
    assert!(err.contains("unstaged changes"), "{err}");
    assert_eq!(on_branch(&f), "M15");
    assert!(
        std::fs::read_to_string(f.work.join("src/page.ts"))
            .unwrap()
            .contains("page = 3")
    );
}

#[test]
fn a_parents_commits_become_child_branches_with_the_same_files() {
    let f = plain_repo();
    identity(&f);
    sh(&f.work, &["checkout", "-q", "-b", "M15"]);
    commit(&f.work, "a.txt", "story a");
    commit(&f.work, "b.txt", "story b");
    let tree = rev_of(&f, "M15^{tree}");
    let source = resplit::load(&f.work, "M15", Some("main")).unwrap();
    let (a, b) = (
        source.commits[0].hash.clone(),
        source.commits[1].hash.clone(),
    );
    let msg = resplit::create(
        &f.work,
        "M15",
        "main",
        &source.base,
        &[group("story-a", &[&a]), group("story-b", &[&b])],
        &resplit::Finish {
            into_children: true,
            ..Default::default()
        },
    )
    .unwrap();
    assert_eq!(
        msg,
        "Created story-a, story-b under M15, which is now a merge of each, with the same files."
    );
    assert_eq!(rev_of(&f, "M15^{tree}"), tree);
    assert_eq!(sh(&f.work, &["status", "--porcelain"]), "");
    assert_eq!(
        sh(
            &f.work,
            &["log", "--first-parent", "--format=%s", "main..M15"]
        ),
        "Merge branch 'story-b' into M15\nMerge branch 'story-a' into M15"
    );
    let info = branches::list(&f.work).unwrap();
    assert_eq!(info.parents.get("story-a").map(String::as_str), Some("M15"));
    assert_eq!(info.parents.get("story-b").map(String::as_str), Some("M15"));
    assert!(
        info.branches
            .iter()
            .filter(|b| b.branch.starts_with("story-"))
            .all(|b| b.merged)
    );
}
