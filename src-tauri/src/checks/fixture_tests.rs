//! Integration tests against throwaway repositories in the temp dir.
//! A local bare repository plays the remote, so nothing leaves the machine.

use std::path::{Path, PathBuf};
use std::process::Command;
use std::sync::atomic::{AtomicU32, Ordering};

use crate::checks::test_git::{answer, forge_api, set_author, sh, sh_env};
use crate::core::repo_ctx::{Contexts, RepoCtx};
use crate::core::store::Db;
use crate::services::accounts::{self, Accounts};
use crate::services::{branches, forge, undo};
use crate::services::branches::cleanup;
use crate::services::branches::{names, nesting};
use crate::services::history::{find, graph};
use crate::services::repositories::cloning;
use crate::services::rewrite::{merge, resplit};
use crate::services::worktrees;

static COUNTER: AtomicU32 = AtomicU32::new(0);

struct Fixture {
    root: PathBuf,
    work: PathBuf,
    ctx: RepoCtx,
}

impl Fixture {
    /// The work tree's repository, as the services take it: the same one every time, as in the
    /// app.
    fn ctx(&self) -> RepoCtx {
        self.ctx.clone()
    }
}

impl Drop for Fixture {
    fn drop(&mut self) {
        let _ = std::fs::remove_dir_all(&self.root);
    }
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
    set_author(&work);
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

    let ctx = RepoCtx::open(&work);
    Fixture { root, work, ctx }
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
    let info = branches::list(&f.ctx()).unwrap();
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
fn branches_report_recent_checkouts_and_tags() {
    let f = fixture();
    sh(&f.work, &["branch", "-m", "wip", "wip-renamed"]);
    sh(&f.work, &["checkout", "-q", "wip-renamed"]);
    sh(&f.work, &["checkout", "-q", "main"]);
    sh(&f.work, &["tag", "v1.0", "main~1"]);
    sh(&f.work, &["tag", "-a", "v1.1", "-m", "release", "main"]);
    let info = branches::list(&f.ctx()).unwrap();
    // The deleted snyk branch and the old name of the renamed one are gone.
    assert_eq!(info.recent, ["main", "wip-renamed", "feature/footer", "feature/search"]);
    let main = sh(&f.work, &["rev-parse", "main"]);
    let tag = info.tags.iter().find(|t| t.name == "v1.1").unwrap();
    assert!(tag.annotated);
    assert_eq!(tag.hash, main);
    assert!(info.tags.iter().any(|t| t.name == "v1.0" && !t.annotated));
}

#[test]
fn search_commits_by_message_author_and_sha() {
    let f = fixture();
    let hits = find::search_commits(&f.ctx(), "FOOTER", 50);
    // Both are made in the same second, so their order is not defined.
    let mut subjects: Vec<&str> = hits.iter().map(|h| h.subject.as_str()).collect();
    subjects.sort();
    assert_eq!(subjects, ["Merge feature/footer", "feature/footer"]);
    assert!(find::search_commits(&f.ctx(), "test", 50).len() >= 5, "author matches");
    // The deleted local branch's commit is still on origin.
    assert_eq!(find::search_commits(&f.ctx(), "upgrade dep", 50).len(), 1);
    let wip = sh(&f.work, &["rev-parse", "wip"]);
    let hits = find::search_commits(&f.ctx(), &wip[..7], 50);
    assert_eq!(hits[0].hash, wip);
    assert!(find::search_commits(&f.ctx(), "  ", 50).is_empty());
    assert!(find::search_commits(&f.ctx(), "a.*b[", 50).is_empty(), "taken literally");
    let files = find::list_files(&f.ctx()).unwrap();
    assert!(files.contains(&"feature-search.txt".to_string()));
}

#[test]
fn graph_search_by_message_path_and_diff() {
    let f = fixture();
    let subjects = |q: &str, diffs: bool| -> Vec<String> {
        let mut s: Vec<String> = find::graph_search(&f.ctx(), q, diffs, 100, None)
            .hashes
            .iter()
            .map(|h| sh(&f.work, &["log", "-1", "--format=%s", h]))
            .collect();
        s.sort();
        s
    };
    assert_eq!(subjects("FOOTER", false), ["Merge feature/footer", "feature/footer"]);
    assert_eq!(subjects("path:wip.txt", false), ["unmerged work"]);
    assert_eq!(subjects("path:feature-search.txt search", false), ["feature/search"]);
    // "old" is only in dep.txt's contents, on the stale remote branch.
    assert!(subjects("old", false).is_empty());
    assert_eq!(subjects("old", true), ["upgrade dep"]);
    let wip = sh(&f.work, &["rev-parse", "wip"]);
    assert_eq!(find::graph_search(&f.ctx(), &wip[..8], false, 100, None).hashes, [wip]);
    let all = find::graph_search(&f.ctx(), "test", false, 2, None);
    assert_eq!((all.hashes.len(), all.truncated), (2, true));
    assert!(find::graph_search(&f.ctx(), " path: ", false, 100, None).hashes.is_empty());
}

#[test]
fn cleanup_lists_merged_preselected_and_stale_unselected() {
    let f = fixture();
    let c = cleanup::candidates(&f.ctx(), 90, now()).unwrap();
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
    let c = cleanup::candidates(&f.ctx(), 90, now()).unwrap();
    let targets: Vec<cleanup::Target> = c.candidates.iter().map(|c| c.target.clone()).collect();
    let outcomes = cleanup::delete(&f.ctx(), &targets);
    assert!(outcomes.iter().all(|o| o.ok), "{outcomes:?}");
    let remote_heads = sh(&f.work, &["ls-remote", "--heads", "origin"]);
    assert!(remote_heads.contains("refs/heads/main"));
    assert!(!remote_heads.contains("feature/") && !remote_heads.contains("snyk"));
    assert!(sh(&f.work, &["branch", "--list", "feature/*"]).is_empty());

    for t in &targets {
        cleanup::restore(&f.ctx(), t).unwrap();
    }
    let remote_heads = sh(&f.work, &["ls-remote", "--heads", "origin"]);
    assert!(remote_heads.contains("feature/search") && remote_heads.contains("snyk-upgrade-1"));
    assert!(sh(&f.work, &["branch", "--list", "feature/*"]).contains("feature/footer"));
}

/// What Clean up lists as merged it deletes, also when that is only in the parent branch.
#[test]
fn clean_up_deletes_branches_merged_into_their_parent() {
    let f = plain_repo();
    // `low` is in `epic`, `epic` is in `big`, and `big` has work that is not in main.
    sh(&f.work, &["checkout", "-q", "-b", "low", "main"]);
    commit(&f.work, "low.txt", "low");
    sh(&f.work, &["checkout", "-q", "-b", "epic"]);
    commit(&f.work, "epic.txt", "epic");
    sh(&f.work, &["checkout", "-q", "-b", "big"]);
    commit(&f.work, "big.txt", "big");
    sh(&f.work, &["checkout", "-q", "main"]);
    nesting::set_parent(&f.ctx(), "epic", Some("big")).unwrap();
    nesting::set_parent(&f.ctx(), "low", Some("epic")).unwrap();

    let listed = cleanup::candidates(&f.ctx(), 90, now()).unwrap().candidates;
    let shown: Vec<_> = listed.iter().map(|c| (c.name.as_str(), c.merged_parent.as_deref(), c.preselect)).collect();
    assert_eq!(shown, [("epic", Some("big"), true), ("low", Some("epic"), true)]);

    // `epic` goes first, and `low` still counts as merged.
    let targets: Vec<_> = listed.into_iter().map(|c| c.target).collect();
    let outcomes = cleanup::delete(&f.ctx(), &targets);
    assert!(outcomes.iter().all(|o| o.ok), "{outcomes:?}");
    assert_eq!(sh(&f.work, &["branch", "--format=%(refname:short)"]), "big\nmain");

    // In the default branch as well: that is what it is merged into.
    sh(&f.work, &["branch", "low", &targets[1].hash]);
    nesting::set_parent(&f.ctx(), "low", Some("big")).unwrap();
    sh(&f.work, &["merge", "-q", "--ff-only", "big"]);
    let low = branches::list(&f.ctx()).unwrap().branches.into_iter().find(|b| b.branch == "low").unwrap();
    assert!(low.merged && low.merged_parent.is_none());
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
    let outcomes = cleanup::delete(&f.ctx(), &[unmerged, moved, moved_remote]);
    assert!(outcomes.iter().all(|o| !o.ok), "{outcomes:?}");
    assert!(sh(&f.work, &["branch", "--list", "wip"]).contains("wip"));
    assert!(sh(&f.work, &["ls-remote", "--heads", "origin"]).contains("feature/search"));
}

#[test]
fn graph_lays_out_fixture_history() {
    let f = fixture();
    let g = graph::load(&f.ctx(), 5000).unwrap();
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

    let truncated = graph::load(&f.ctx(), 3).unwrap();
    assert_eq!(truncated.rows.len(), 3);
    assert!(truncated.truncated);

    let detail = graph::detail(&f.ctx(), &main_row.hash).unwrap();
    assert_eq!(detail.parents.len(), 2);
    assert_eq!(detail.files.len(), 1);
    assert_eq!(detail.files[0].path, "feature-footer.txt");
}

#[test]
fn graph_folds_merges_and_shows_stash_rows() {
    let f = fixture();
    let all = graph::load(&f.ctx(), 5000).unwrap();
    let merges: std::collections::HashSet<String> = all
        .rows
        .iter()
        .filter(|r| r.parents.len() == 2)
        .map(|r| r.hash.clone())
        .collect();
    let opts = graph::Options {
        folded: merges.clone(),
        ..Default::default()
    };
    let folded = graph::load_with(&f.ctx(), 5000, &opts).unwrap();
    let hidden: usize = folded.rows.iter().filter_map(|r| r.folded).sum();
    assert!(hidden > 0);
    assert_eq!(folded.rows.len() + hidden, all.rows.len());
    // Labels of folded commits move onto the merge, marked as folded.
    let moved = folded.rows.iter().flat_map(|r| &r.refs).filter(|l| l.folded).count();
    let before: usize = all.rows.iter().map(|r| r.refs.len()).sum();
    let after: usize = folded.rows.iter().map(|r| r.refs.len()).sum();
    assert_eq!(before, after);
    assert!(moved > 0 || hidden > 0);

    std::fs::write(f.work.join("new-idea.txt"), "idea\n").unwrap();
    sh(&f.work, &["stash", "push", "-u", "-m", "try an idea"]);
    let head = sh(&f.work, &["rev-parse", "HEAD"]).trim().to_string();
    let opts = graph::Options {
        stashes: true,
        ..Default::default()
    };
    let g = graph::load_with(&f.ctx(), 5000, &opts).unwrap();
    let s = g.rows.iter().position(|r| r.stash.is_some()).unwrap();
    let h = g.rows.iter().position(|r| r.hash == head).unwrap();
    assert!(s < h, "the stash row sits above its base");
    assert_eq!(g.rows[s].subject, "try an idea");
    assert_eq!(g.rows[s].parents, vec![head]);
    assert!(!g.rows[s].dotted_bottom.is_empty());
    let detail = graph::detail(&f.ctx(), &g.rows[s].hash).unwrap();
    assert!(detail.files.iter().any(|f| f.path == "new-idea.txt" && f.status == "A"));
    let diff =
        crate::services::changes::commit_file_diff(&f.ctx(), &g.rows[s].hash, "new-idea.txt", None).unwrap();
    assert!(!diff.section.hunks.is_empty());
}

#[test]
fn graph_pages_carry_on_where_the_last_page_ended() {
    let f = fixture();
    // A longer history, so pages of 3 rows leave some over.
    for i in 0..6 {
        std::fs::write(f.work.join(format!("page-{i}.txt")), "x").unwrap();
        sh(&f.work, &["add", "."]);
        sh(&f.work, &["commit", "-q", "-m", &format!("page {i}")]);
    }
    let opts = graph::Options::default();
    let all = graph::load_with(&f.ctx(), 5000, &opts).unwrap();
    graph::forget(&f.ctx());

    let ask = |have: Option<(String, usize)>, want: usize, until: Vec<String>| {
        graph::page(&f.ctx(), &graph::Request { have, want, until }, &opts).unwrap()
    };
    let mut rows = Vec::new();
    let first = ask(None, 3, vec![]);
    assert_eq!((first.from, first.rows.len()), (0, 3));
    assert!(first.truncated);
    rows.extend(first.rows);
    let mut key = first.key;
    loop {
        let next = ask(Some((key.clone(), rows.len())), rows.len() + 3, vec![]);
        assert_eq!(next.key, key, "nothing moved, so the rows held stay valid");
        assert_eq!(next.from, rows.len());
        rows.extend(next.rows);
        key = next.key;
        if !next.truncated {
            break;
        }
    }
    let hashes = |r: &[graph::Row]| r.iter().map(|r| (r.hash.clone(), r.col, r.top.clone(), r.bottom.clone())).collect::<Vec<_>>();
    assert_eq!(hashes(&rows), hashes(&all.rows), "paged rows match one long load");

    // A refresh that moved nothing sends no rows.
    let again = ask(Some((key.clone(), rows.len())), rows.len(), vec![]);
    assert_eq!((again.from, again.rows.len(), again.key.clone()), (rows.len(), 0, key.clone()));

    // Asking until a commit loads down to it, from a fresh start.
    let initial = all.rows.last().unwrap().hash.clone();
    graph::forget(&f.ctx());
    let to = ask(None, 2, vec![initial.clone()]);
    assert!(to.rows.iter().any(|r| r.hash == initial));

    // A new commit moves a ref: the rows held are replaced.
    std::fs::write(f.work.join("later.txt"), "x").unwrap();
    sh(&f.work, &["add", "."]);
    sh(&f.work, &["commit", "-q", "-m", "later"]);
    let moved = ask(Some((key.clone(), rows.len())), rows.len(), vec![]);
    assert_ne!(moved.key, key);
    assert_eq!(moved.from, 0);
    assert_eq!(moved.rows[0].subject, "later");
}

#[test]
fn graph_walks_tags_that_no_branch_contains() {
    let f = fixture();
    sh(&f.work, &["checkout", "-q", "--detach"]);
    std::fs::write(f.work.join("release.txt"), "x").unwrap();
    sh(&f.work, &["add", "."]);
    sh(&f.work, &["commit", "-q", "-m", "release only"]);
    sh(&f.work, &["tag", "-a", "-m", "v9", "v9"]);
    let tagged = sh(&f.work, &["rev-parse", "HEAD"]).trim().to_string();
    // A tag of a tag, on another commit no branch has.
    std::fs::write(f.work.join("nested.txt"), "x").unwrap();
    sh(&f.work, &["add", "."]);
    sh(&f.work, &["commit", "-q", "-m", "nested only"]);
    sh(&f.work, &["tag", "-a", "-m", "inner", "inner"]);
    sh(&f.work, &["tag", "-a", "-m", "outer", "outer", "inner"]);
    sh(&f.work, &["tag", "-d", "inner"]);
    let nested = sh(&f.work, &["rev-parse", "HEAD"]).trim().to_string();
    sh(&f.work, &["checkout", "-q", "main"]);
    let g = graph::load(&f.ctx(), 5000).unwrap();
    let row = g.rows.iter().find(|r| r.hash == tagged).expect("the tag's commit is a row");
    assert!(row.refs.iter().any(|l| l.name == "v9" && l.kind == "tag"));
    assert!(g.rows.iter().any(|r| r.hash == nested), "a tag of a tag is walked too");
}

#[test]
fn graph_marks_where_a_shallow_clone_stops() {
    let f = fixture();
    let url = format!("file://{}", f.work.display());
    let dir = f.root.join("shallow");
    sh(&f.root, &["clone", "-q", "--depth", "2", &url, dir.to_str().unwrap()]);
    let g = graph::load(&RepoCtx::open(&dir), 5000).unwrap();
    let edges: Vec<&graph::Row> = g.rows.iter().filter(|r| r.shallow).collect();
    assert!(!edges.is_empty(), "the oldest downloaded commit is marked");
    assert!(edges.iter().all(|r| r.parents.is_empty()));
    let full = graph::load(&f.ctx(), 5000).unwrap();
    assert!(full.rows.iter().all(|r| !r.shallow));
}

#[test]
fn a_partial_clone_shows_not_downloaded_until_asked() {
    // GIT_NO_LAZY_FETCH needs git 2.44; older git downloads as before.
    let version = sh(&std::env::temp_dir(), &["version"]);
    let minor: u32 = version
        .trim()
        .trim_start_matches("git version 2.")
        .split('.')
        .next()
        .and_then(|m| m.parse().ok())
        .unwrap_or(0);
    let f = fixture();
    sh(&f.work, &["config", "uploadpack.allowFilter", "true"]);
    let url = format!("file://{}", f.work.display());
    let dir = f.root.join("partial");
    sh(&f.root, &["clone", "-q", "--filter=blob:none", "--no-checkout", &url, dir.to_str().unwrap()]);
    let first = sh(&dir, &["rev-list", "--max-parents=0", "HEAD"]).trim().to_string();
    // The commit panel lists files without downloading them.
    let detail = graph::detail(&RepoCtx::open(&dir), &first).unwrap();
    assert_eq!(detail.files[0].path, "a.txt");
    let diff = crate::services::changes::commit_file_diff(&RepoCtx::open(&dir), &first, "a.txt", None);
    if minor >= 44 {
        let err = diff.err().expect("contents are not downloaded");
        assert!(crate::core::git::not_downloaded(&err), "{err}");
    }
    let diff = crate::services::changes::commit_file_diff(&RepoCtx::open(&dir).downloading(true), &first, "a.txt", None)
        .unwrap();
    assert!(!diff.section.hunks.is_empty());
}

/// A clone of the fixture without file contents (`--filter=blob:none`), nothing checked out.
fn without_contents(f: &Fixture) -> PathBuf {
    sh(&f.work, &["config", "uploadpack.allowFilter", "true"]);
    sh(&f.work, &["config", "uploadpack.allowAnySHA1InWant", "true"]);
    let url = format!("file://{}", f.work.display());
    let dir = f.root.join("no-contents");
    sh(&f.root, &["clone", "-q", "--filter=blob:none", "--no-checkout", &url, dir.to_str().unwrap()]);
    dir
}

#[test]
fn missing_contents_are_counted_then_fetched_in_one_go() {
    use crate::core::git;
    use crate::services::history::missing::{self, Of};
    let f = fixture();
    // Two files, one of them changed: three versions.
    std::fs::write(f.work.join("one.txt"), "1\n2\n").unwrap();
    commit(&f.work, "two.txt", "first");
    sh(&f.work, &["add", "."]);
    sh(&f.work, &["commit", "-q", "--allow-empty", "-m", "both"]);
    std::fs::write(f.work.join("one.txt"), "1\n2\n3\n").unwrap();
    std::fs::write(f.work.join("new.txt"), "new\n").unwrap();
    sh(&f.work, &["add", "."]);
    sh(&f.work, &["commit", "-q", "-m", "change"]);
    let head = sh(&f.work, &["rev-parse", "HEAD"]).trim().to_string();
    let dir = without_contents(&f);
    let ctx = RepoCtx::open(&dir);
    let of = || Of::Commits(std::slice::from_ref(&head));

    let err = missing::ensure(&ctx, of()).unwrap_err();
    assert_eq!(err, format!("{}: 3", git::NOT_DOWNLOADED));
    let detail = graph::detail(&ctx, &head).unwrap();
    assert_eq!((detail.missing, detail.files.len()), (3, 2));
    assert!(detail.files.iter().all(|f| f.lines.is_none()));
    let suggest = |ctx: &RepoCtx| {
        crate::services::changes::engine::suggest_branches(ctx, std::slice::from_ref(&head))
    };
    assert!(git::not_downloaded(&suggest(&ctx).unwrap_err()));

    // Asked to download: one fetch, and everything is there for later reads too.
    let downloading = ctx.downloading(true);
    let detail = graph::detail(&downloading, &head).unwrap();
    assert_eq!(detail.missing, 0);
    assert!(detail.files.iter().all(|f| f.lines.is_some_and(|l| l.added == 1)));
    let fetches = ctx.git().history().iter().filter(|c| c.args.contains("fetch ")).count();
    assert_eq!(fetches, 1);
    missing::ensure(&ctx, of()).unwrap();
    assert_eq!(suggest(&ctx).unwrap().len(), 1);
    // A full clone has nothing to ask about.
    missing::ensure(&f.ctx(), of()).unwrap();
}

#[test]
fn a_long_diff_is_shown_in_parts_and_staged_whole() {
    use crate::services::changes::bounded;
    let f = fixture();
    let ctx = f.ctx();
    let text = |n: usize| (0..n).map(|i| format!("line {i}\n")).collect::<String>();
    std::fs::write(f.work.join("long.txt"), text(3000)).unwrap();
    let first = bounded::file_diff(&ctx, "long.txt", true, None, false).unwrap();
    assert_eq!((first.unstaged.hunks[0].lines.len(), first.unstaged.more_lines), (500, 2500));
    assert!(first.line_staging);
    let more = bounded::file_diff(&ctx, "long.txt", true, Some(3000), false).unwrap();
    assert_eq!(more.unstaged.more_lines, 0);

    // The part shown names the hunk: one of its lines, then all of it.
    let id = first.unstaged.hunks[0].id.clone();
    let pick = |id: String, lines: Vec<usize>, whole| [changes::Selection { hunk: 0, id, lines, whole }];
    changes::apply_lines(&ctx, "long.txt", true, "unstaged", &pick(id, vec![0], false)).unwrap();
    assert_eq!(sh(&f.work, &["show", ":long.txt"]).lines().count(), 1);
    let rest = bounded::file_diff(&ctx, "long.txt", false, None, false).unwrap();
    let id = rest.unstaged.hunks[0].id.clone();
    changes::apply_lines(&ctx, "long.txt", false, "unstaged", &pick(id, vec![], true)).unwrap();
    assert_eq!(sh(&f.work, &["show", ":long.txt"]).lines().count(), 3000);

    // A large new file waits to be asked for; a binary one says so at once.
    std::fs::write(f.work.join("big.txt"), text(200_000)).unwrap();
    let asked = bounded::file_diff(&ctx, "big.txt", true, None, false).unwrap();
    assert!(asked.ask_first.is_some_and(|size| size > 1_000_000));
    assert!(asked.unstaged.hunks.is_empty() && !asked.line_staging);
    let read = bounded::file_diff(&ctx, "big.txt", true, None, true).unwrap();
    assert_eq!((read.ask_first, read.unstaged.more_lines), (None, 199_500));
    std::fs::write(f.work.join("big.bin"), vec![0u8; 2_000_000]).unwrap();
    let binary = bounded::file_diff(&ctx, "big.bin", true, None, false).unwrap();
    assert!(binary.unstaged.binary && binary.ask_first.is_none());
}

#[test]
fn health_describes_the_repository_and_maintenance_tidies_it() {
    use crate::services::repositories::health;
    let f = fixture();
    let ctx = f.ctx();
    std::fs::create_dir_all(f.work.join("assets")).unwrap();
    std::fs::write(f.work.join("assets/big.dat"), vec![7u8; 50_000]).unwrap();
    sh(&f.work, &["add", "."]);
    sh(&f.work, &["commit", "-q", "-m", "assets"]);
    let before = health::health(&ctx).unwrap();
    assert_eq!(
        (before.largest_files[0].path.as_str(), before.largest_files[0].bytes),
        ("assets/big.dat", 50_000)
    );
    assert_eq!(before.largest_folders[0].path, "assets");
    assert!(before.loose > 0 && before.branches > 0 && before.unknown == 0);
    assert!(!before.commit_graph && !before.scheduled && !before.untidy);

    // A commit nothing points at (Undo may want it back) is still there afterwards.
    let dropped = sh(&f.work, &["commit-tree", "HEAD^{tree}", "-m", "dropped"]).trim().to_string();
    let refs = sh(&f.work, &["for-each-ref"]);
    let done = health::maintain(&ctx).unwrap();
    let reads: Vec<&str> = done.after.iter().map(|t| t.read).collect();
    assert_eq!(reads, ["status", "history", "branches"]);
    let after = health::health(&ctx).unwrap();
    assert!(after.commit_graph && after.packs > 0, "{after:?}");
    assert_eq!(sh(&f.work, &["cat-file", "-t", &dropped]).trim(), "commit");
    assert_eq!(sh(&f.work, &["for-each-ref"]), refs);

    // Sizes a partial clone does not know are counted, not downloaded.
    let partial = RepoCtx::open(without_contents(&f));
    let h = health::health(&partial).unwrap();
    assert_eq!((h.unknown, h.largest_files.len()), (h.files, 0));
}

/// Writes real backend output for a repo to JSON so the UI can run in a plain browser
/// (see `src/dev/mock-ipc.ts`). Run with:
/// `DUMP_REPO=<path> DUMP_OUT=<file> cargo test dump_ui_fixture -- --ignored`
#[test]
#[ignore]
fn dump_ui_fixture() {
    let repo = PathBuf::from(std::env::var("DUMP_REPO").expect("DUMP_REPO"));
    let out = std::env::var("DUMP_OUT").expect("DUMP_OUT");
    let info = branches::list(&RepoCtx::open(&repo)).unwrap();
    let g = graph::load(&RepoCtx::open(&repo), 5000).unwrap();
    let details: std::collections::HashMap<String, graph::CommitDetail> = g
        .rows
        .iter()
        .map(|r| (r.hash.clone(), graph::detail(&RepoCtx::open(&repo), &r.hash).unwrap()))
        .collect();
    let candidates = cleanup::candidates(&RepoCtx::open(&repo), 90, now()).unwrap();
    let status = crate::services::changes::status(&RepoCtx::open(&repo)).unwrap();
    let diffs: std::collections::HashMap<String, crate::services::changes::FileDiff> = status
        .iter()
        .map(|f| {
            (
                f.path.clone(),
                crate::services::changes::file_diff(&RepoCtx::open(&repo), &f.path, f.untracked).unwrap(),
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

use crate::services::changes;

fn plain_repo() -> Fixture {
    let n = COUNTER.fetch_add(1, Ordering::SeqCst);
    let root = std::env::temp_dir().join(format!("git-manager-test-{}-{n}", std::process::id()));
    let _ = std::fs::remove_dir_all(&root);
    let work = root.join("work");
    std::fs::create_dir_all(&work).unwrap();
    sh(&work, &["init", "-q", "-b", "main"]);
    set_author(&work);
    sh(&work, &["config", "core.autocrlf", "false"]);
    std::fs::write(
        work.join("f.txt"),
        "1\n2\n3\n4\n5\n6\n7\n8\n9\n10\n11\n12\n13\n14\n15\n",
    )
    .unwrap();
    std::fs::write(work.join("gone.txt"), "x\ny\nz\n").unwrap();
    sh(&work, &["add", "."]);
    sh(&work, &["commit", "-q", "-m", "base"]);
    let ctx = RepoCtx::open(&work);
    Fixture { root, work, ctx }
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
        whole: false,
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
    let st = changes::status(&f.ctx()).unwrap();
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
    let d = changes::file_diff(&f.ctx(), "f.txt", false).unwrap();
    assert_eq!(d.unstaged.hunks.len(), 2);
    assert!(d.line_staging);

    // Stage only the "+FOURTEEN" line of hunk 2 (keep "-14" unstaged): index gets both 14 and FOURTEEN.
    let sel = select_changes(&d.unstaged.hunks[1], 1, |l| l.text == "FOURTEEN");
    changes::apply_lines(&f.ctx(), "f.txt", false, "unstaged", &[sel]).unwrap();
    assert!(cached(&f, "f.txt").contains("13\n14\nFOURTEEN\n15"));

    // Stage all of hunk 1 and the rest of hunk 2 in one call.
    let d = changes::file_diff(&f.ctx(), "f.txt", false).unwrap();
    let sels: Vec<_> = d
        .unstaged
        .hunks
        .iter()
        .enumerate()
        .map(|(i, h)| select_changes(h, i, |_| true))
        .collect();
    changes::apply_lines(&f.ctx(), "f.txt", false, "unstaged", &sels).unwrap();
    assert_eq!(
        cached(&f, "f.txt"),
        std::fs::read_to_string(f.work.join("f.txt"))
            .unwrap()
            .trim_end()
    );

    // Unstage only the "-2" removal: the index keeps line 2 next to TWO.
    let d = changes::file_diff(&f.ctx(), "f.txt", false).unwrap();
    assert!(d.unstaged.hunks.is_empty());
    let sel = select_changes(&d.staged.hunks[0], 0, |l| l.kind == '-');
    changes::apply_lines(&f.ctx(), "f.txt", false, "staged", &[sel]).unwrap();
    assert!(cached(&f, "f.txt").starts_with("1\n2\nTWO\n3"));
}

#[test]
fn partially_stage_untracked_file() {
    let f = plain_repo();
    std::fs::write(f.work.join("new.ts"), "a\nb\nc\n").unwrap();
    let d = changes::file_diff(&f.ctx(), "new.ts", true).unwrap();
    let h = &d.unstaged.hunks[0];
    assert_eq!(h.header, "@@ -0,0 +1,3 @@");
    let sel = select_changes(h, 0, |l| l.text != "b");
    changes::apply_lines(&f.ctx(), "new.ts", true, "unstaged", &[sel]).unwrap();
    assert_eq!(cached(&f, "new.ts"), "a\nc");
    let st = changes::status(&f.ctx()).unwrap();
    assert_eq!(
        st.iter().find(|s| s.path == "new.ts").unwrap().staged,
        "partial"
    );

    // Unstaging everything again leaves an empty new file in the index, not an error.
    let d = changes::file_diff(&f.ctx(), "new.ts", false).unwrap();
    let sel = select_changes(&d.staged.hunks[0], 0, |_| true);
    changes::apply_lines(&f.ctx(), "new.ts", false, "staged", &[sel]).unwrap();
}

#[test]
fn partially_stage_a_deletion() {
    let f = plain_repo();
    std::fs::remove_file(f.work.join("gone.txt")).unwrap();
    let d = changes::file_diff(&f.ctx(), "gone.txt", false).unwrap();
    let sel = select_changes(&d.unstaged.hunks[0], 0, |l| l.text == "y");
    changes::apply_lines(&f.ctx(), "gone.txt", false, "unstaged", &[sel]).unwrap();
    assert_eq!(cached(&f, "gone.txt"), "x\nz");
}

#[test]
fn line_staging_with_crlf_files() {
    let f = plain_repo();
    std::fs::write(f.work.join("w.txt"), "a\r\nb\r\nc\r\n").unwrap();
    sh(&f.work, &["add", "w.txt"]);
    sh(&f.work, &["commit", "-q", "-m", "crlf"]);
    std::fs::write(f.work.join("w.txt"), "a\r\nB\r\nc\r\nd\r\n").unwrap();
    let d = changes::file_diff(&f.ctx(), "w.txt", false).unwrap();
    let sel = select_changes(&d.unstaged.hunks[0], 0, |l| l.text == "d\r");
    changes::apply_lines(&f.ctx(), "w.txt", false, "unstaged", &[sel]).unwrap();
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
    let d = changes::file_diff(&f.ctx(), "f.txt", false).unwrap();
    let sel = select_changes(&d.unstaged.hunks[0], 0, |_| true);
    std::fs::write(
        f.work.join("f.txt"),
        "ONE\nTWO\n3\n4\n5\n6\n7\n8\n9\n10\n11\n12\n13\n14\n15\n",
    )
    .unwrap();
    let err = changes::apply_lines(&f.ctx(), "f.txt", false, "unstaged", &[sel]).unwrap_err();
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
    changes::stage_files(&f.ctx(), &["a.txt".into(), "gone.txt".into()]).unwrap();
    let st = changes::status(&f.ctx()).unwrap();
    assert!(st.iter().all(|s| s.staged == "all"), "{st:?}");
    changes::unstage_files(&f.ctx(), &["a.txt".into()]).unwrap();
    assert!(
        changes::status(&f.ctx())
            .unwrap()
            .iter()
            .any(|s| s.path == "a.txt" && s.untracked)
    );
    assert!(changes::commit(&f.ctx(), "  ").is_err());
    let hash = changes::commit(&f.ctx(), "Remove gone.txt\n\nNo longer needed.").unwrap();
    assert_eq!(sh(&f.work, &["rev-parse", "HEAD"]), hash);
    assert_eq!(
        sh(&f.work, &["log", "-1", "--format=%s%n%b"]),
        "Remove gone.txt\nNo longer needed."
    );
}

// ---- M3: reshape, split, undo ----

use crate::services::rewrite::reshape::{self, Step};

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
    let plan = reshape::load_plan(&f.ctx(), None, 0).unwrap();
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
    let s = reshape::apply(&f.ctx(), "mixed", &plan.base, &steps, "Reshape mixed").unwrap();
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

    crate::services::undo::undo_last(&f.ctx()).unwrap();
    assert_eq!(sh(&f.work, &["rev-parse", "HEAD"]), tip);
    assert!(reshape::state(&f.ctx()).unwrap().undo.is_none());
}

#[test]
fn reshape_squashes_with_combined_message() {
    let (f, [c1, c2, c3]) = mixed_repo();
    let plan = reshape::load_plan(&f.ctx(), None, 0).unwrap();
    let steps = [
        st(&c1, "pick", Some("Search with helper\n\nCombined.")),
        st(&c2, "squash", None),
        st(&c3, "pick", None),
    ];
    reshape::apply(&f.ctx(), "mixed", &plan.base, &steps, "Squash").unwrap();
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
    let plan = reshape::load_plan(&f.ctx(), None, 0).unwrap();
    let steps = [
        st(&c1, "pick", None),
        st(&c2, "split", None),
        st(&c3, "pick", None),
    ];
    let s = reshape::apply(&f.ctx(), "mixed", &plan.base, &steps, "Split").unwrap();
    assert_eq!(s.kind, "rebase");
    assert_eq!(s.branch.as_deref(), Some("mixed"));
    let split = s.split.expect("split stop");
    assert_eq!(split.subject, "Helper plus footer fix");
    assert_eq!((s.tracked_changes, s.untracked), (1, 1));

    // Continuing with changes left is refused.
    assert!(reshape::continue_op(&f.ctx()).is_err());

    changes::stage_files(&f.ctx(), &["helper.ts".into()]).unwrap();
    changes::commit(&f.ctx(), "Add helper").unwrap();
    changes::stage_files(&f.ctx(), &["footer.txt".into()]).unwrap();
    changes::commit(&f.ctx(), "Fix footer").unwrap();
    let s = reshape::continue_op(&f.ctx()).unwrap();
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
    let plan = reshape::load_plan(&f.ctx(), None, 0).unwrap();
    let [a, b] = [&plan.commits[0].hash, &plan.commits[1].hash];
    let s = reshape::apply(
        &f.ctx(),
        "topic",
        &plan.base,
        &[st(b, "pick", None), st(a, "pick", None)],
        "Swap",
    )
    .unwrap();
    assert_eq!(s.kind, "rebase");
    assert_eq!(s.conflicted, vec!["f.txt"]);
    assert!(s.split.is_none());
    assert!(reshape::continue_op(&f.ctx()).is_err());
    let s = reshape::abort_op(&f.ctx()).unwrap();
    assert_eq!(s.kind, "none");
    assert!(s.undo.is_none());
    assert_eq!(sh(&f.work, &["rev-parse", "HEAD"]), tip);
}

#[test]
fn reshape_refuses_unsafe_situations() {
    let (f, [c1, c2, c3]) = mixed_repo();
    sh(&f.work, &["checkout", "-q", "mixed"]);
    // Dirty work tree.
    let plan = reshape::load_plan(&f.ctx(), None, 0).unwrap();
    std::fs::write(f.work.join("footer.txt"), "dirty\n").unwrap();
    let steps = [
        st(&c2, "pick", None),
        st(&c1, "pick", None),
        st(&c3, "pick", None),
    ];
    assert!(
        reshape::apply(&f.ctx(), "mixed", &plan.base, &steps, "x")
            .unwrap_err()
            .contains("uncommitted")
    );
    sh(&f.work, &["checkout", "--", "footer.txt"]);
    // Steps that don't match the branch.
    assert!(
        reshape::apply(&f.ctx(), "mixed", &plan.base, &steps[..2], "x")
            .unwrap_err()
            .contains("changed")
    );
    // Reshape from here: the selected commit is the oldest one.
    let from_c2 = reshape::load_plan(&f.ctx(), Some(&c2), 0).unwrap();
    assert_eq!(from_c2.commits.len(), 2);
}

#[test]
fn reshape_shows_what_it_can_and_says_where_it_stops() {
    let (f, [c1, c2, c3]) = mixed_repo();
    let load = |from: Option<&str>, earlier| reshape::load_plan(&f.ctx(), from, earlier).unwrap();
    let subjects = |p: &reshape::Plan| p.commits.iter().map(|c| c.subject.clone()).collect::<Vec<_>>();
    let names = |p: &reshape::Plan| p.branches.iter().map(|b| (b.name.clone(), b.merged)).collect::<Vec<_>>();

    // A branch shows its own commits; earlier ones come on request, but never the first one.
    let own = load(None, 0);
    assert_eq!((own.commits.len(), own.stops, own.missing), (3, None, None));
    assert!(own.pushed.is_empty());
    let more = load(Some(&c1), 1);
    assert_eq!((more.commits.len(), more.commits[0].subject.as_str()), (4, "more base"));
    let all = load(None, 50);
    assert_eq!(all.stops, Some("first"));
    assert_eq!(load(Some(&all.base), 0).missing, Some("first"));

    // The default branch shows its last commits, with none of its own.
    sh(&f.work, &["checkout", "-q", "main"]);
    let main = load(None, 0);
    assert_eq!(subjects(&main).last().unwrap(), "more base");
    // A commit of another branch is not here, but that branch has it.
    let other = load(Some(&c2), 0);
    assert_eq!((other.commits.len(), other.missing), (0, Some("otherBranch")));
    assert_eq!(names(&other), [("mixed".to_string(), false)]);

    // A pull request merged into main: nothing after the merge, and the branch is offered.
    sh(&f.work, &["merge", "-q", "--no-ff", "-m", "Merge mixed", "mixed"]);
    let merged = load(None, 0);
    assert_eq!((merged.commits.len(), merged.stops, merged.missing), (0, Some("merge"), None));
    assert_eq!(merged.base_subject, "Merge mixed");
    let before = load(Some(&c3), 0);
    assert_eq!((before.commits.len(), before.missing), (0, Some("merge")));
    assert_eq!(names(&before), [("mixed".to_string(), true)]);

    // With a commit on top, that one can be changed, and only that one.
    commit(&f.work, "later.txt", "Later");
    let later = load(Some(&c2), 5);
    assert_eq!((subjects(&later), later.missing), (vec!["Later".to_string()], Some("merge")));
    let steps = [st(&later.commits[0].hash, "reword", Some("Later on"))];
    reshape::apply(&f.ctx(), "main", &later.base, &steps, "Reshape main").unwrap();
    assert_eq!(sh(&f.work, &["log", "-1", "--format=%s"]), "Later on");
    assert_eq!(sh(&f.work, &["log", "-1", "--format=%s", "HEAD^"]), "Merge mixed");
}

#[test]
fn abort_during_split_restores_the_branch() {
    let (f, [c1, c2, c3]) = mixed_repo();
    let tip = sh(&f.work, &["rev-parse", "HEAD"]);
    let plan = reshape::load_plan(&f.ctx(), None, 0).unwrap();
    let steps = [
        st(&c1, "pick", None),
        st(&c2, "split", None),
        st(&c3, "pick", None),
    ];
    reshape::apply(&f.ctx(), "mixed", &plan.base, &steps, "Split").unwrap();
    changes::stage_files(&f.ctx(), &["helper.ts".into()]).unwrap();
    changes::commit(&f.ctx(), "Add helper").unwrap();
    let s = reshape::abort_op(&f.ctx()).unwrap();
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
    let source = resplit::load(&f.ctx(), "mixed", Some("main")).unwrap();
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
    let preview = resplit::preview(&f.ctx(), "mixed", "main", &groups).unwrap();
    assert_eq!(preview.len(), 3);
    assert!(
        preview
            .iter()
            .all(|p| p.problem.is_none() && p.conflict.is_none())
    );

    let msg = resplit::create(
        &f.ctx(),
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
    assert!(f.ctx().rev("refs/heads/mixed").is_none());
    assert_eq!(sh(&f.work, &["status", "--porcelain"]), "");
    assert_eq!(rev_of(&f, "HEAD"), main_tip);

    assert_eq!(
        undo::last_label(&f.ctx()).as_deref(),
        Some("Resplit mixed into search, footer, underline")
    );
    undo::undo_last(&f.ctx()).unwrap();
    assert_eq!(rev_of(&f, "mixed"), mixed_tip);
    for b in ["search", "footer", "underline"] {
        assert!(f.ctx().rev(&format!("refs/heads/{b}")).is_none());
    }
    assert!(undo::last_label(&f.ctx()).is_none());
}

#[test]
fn resplit_keeps_dependent_commits_in_order_on_one_branch() {
    let (f, [c1, c2, c3]) = mixed_repo();
    let main_tip = rev_of(&f, "main");
    let groups = [group("search", &[&c2, &c1]), group("underline", &[&c3])];
    resplit::create(
        &f.ctx(),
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
    let p = resplit::preview(&f.ctx(), "topic", "main", &groups).unwrap();
    let conflict = p[0].conflict.as_ref().unwrap();
    assert_eq!(conflict.hash, b);
    assert_eq!(conflict.files, vec!["f.txt"]);
    assert!(p[1].problem.as_ref().unwrap().contains("already exists"));
    let err = resplit::create(
        &f.ctx(),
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
        &f.ctx(),
        "topic",
        "main",
        &[
            group("bad..name", &[&a]),
            group("dup", &[]),
            group("x", &[&b]),
        ],
    )
    .unwrap();
    assert!(p[0].problem.as_ref().unwrap().contains("Not a valid"));
    // Commits used twice, deleting a checked-out source, leaving commits behind.
    assert!(
        resplit::preview(
            &f.ctx(),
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
            &f.ctx(),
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
            &f.ctx(),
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
            &f.ctx(),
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
    assert!(f.ctx().rev("refs/heads/both").is_none());
}

#[test]
fn merge_into_a_branch_that_is_not_checked_out() {
    let (f, [_, _, c3]) = mixed_repo();
    let main_tip = rev_of(&f, "main");
    let p = merge::preview(&f.ctx(), "mixed", "main").unwrap();
    assert_eq!(p.commits, 3);
    assert!(p.conflicts.is_empty() && !p.target_checked_out && !p.already_merged);
    assert_eq!(p.message, "Merge branch 'mixed'");

    let s = merge::merge(&f.ctx(), "mixed", "main", "").unwrap();
    assert_eq!(s.kind, "none");
    assert_eq!(
        sh(&f.work, &["log", "-1", "--format=%P|%s", "main"]),
        format!("{main_tip} {c3}|Merge branch 'mixed'")
    );
    assert_eq!(rev_of(&f, "main^{tree}"), rev_of(&f, "mixed^{tree}"));
    assert_eq!(rev_of(&f, "HEAD"), c3);
    assert!(
        merge::preview(&f.ctx(), "mixed", "main")
            .unwrap()
            .already_merged
    );
    assert!(
        merge::merge(&f.ctx(), "mixed", "main", "")
            .unwrap_err()
            .contains("already")
    );

    assert_eq!(s.undo.as_deref(), Some("Merge mixed into main"));
    undo::undo_last(&f.ctx()).unwrap();
    assert_eq!(rev_of(&f, "main"), main_tip);
}

#[test]
fn merge_into_the_checked_out_branch_with_a_message() {
    let (f, [_, _, c3]) = mixed_repo();
    merge::switch(&f.ctx(), "main").unwrap();
    let main_tip = rev_of(&f, "main");
    let p = merge::preview(&f.ctx(), "mixed", "main").unwrap();
    assert!(p.target_checked_out);
    let s = merge::merge(&f.ctx(), "mixed", "main", "Merge the mixed work").unwrap();
    assert_eq!(s.kind, "none");
    assert_eq!(s.undo.as_deref(), Some("Merge mixed into main"));
    assert_eq!(
        sh(&f.work, &["log", "-1", "--format=%P|%s", "HEAD"]),
        format!("{main_tip} {c3}|Merge the mixed work")
    );
    assert!(f.work.join("helper.ts").exists());
    undo::undo_last(&f.ctx()).unwrap();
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

    let p = merge::preview(&f.ctx(), "topic", "main").unwrap();
    assert_eq!(p.conflicts, vec!["f.txt"]);
    let err = merge::merge(&f.ctx(), "topic", "main", "").unwrap_err();
    assert!(err.contains("Switch to main"), "{err}");
    assert_eq!(rev_of(&f, "main"), main_tip);

    merge::switch(&f.ctx(), "main").unwrap();
    let s = merge::merge(&f.ctx(), "topic", "main", "").unwrap();
    assert_eq!(s.kind, "merge");
    assert_eq!(s.conflicted, vec!["f.txt"]);
    assert!(reshape::continue_op(&f.ctx()).is_err());
    std::fs::write(f.work.join("f.txt"), "both\n").unwrap();
    changes::stage_files(&f.ctx(), &["f.txt".into()]).unwrap();
    let s = reshape::continue_op(&f.ctx()).unwrap();
    assert_eq!(s.kind, "none");
    assert_eq!(s.undo.as_deref(), Some("Merge topic into main"));
    assert_eq!(
        sh(&f.work, &["log", "-1", "--format=%s", "HEAD"]),
        "Merge branch 'topic'"
    );
    undo::undo_last(&f.ctx()).unwrap();
    assert_eq!(rev_of(&f, "HEAD"), main_tip);
}

#[test]
fn undo_refuses_after_later_work_and_reads_old_entries() {
    let (f, [c1, _, _]) = mixed_repo();
    let main_tip = rev_of(&f, "main");
    resplit::create(
        &f.ctx(),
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
    merge::switch(&f.ctx(), "search").unwrap();
    commit(&f.work, "later.txt", "later work");
    assert!(undo::last_label(&f.ctx()).is_none());
    assert!(
        undo::undo_last(&f.ctx())
            .unwrap_err()
            .contains("search has changed")
    );

    // An undo.json written by M3 (single-branch entries) still works.
    let dir = f.ctx().state_dir().unwrap();
    let head = rev_of(&f, "HEAD");
    let legacy = format!(
        r#"[{{"label":"Reshape search","branch":"search","before":"{c1}","after":"{head}","time":1,"backupRef":"refs/git-manager/undo/legacy"}}]"#
    );
    std::fs::write(dir.join("undo.json"), legacy).unwrap();
    assert_eq!(undo::last_label(&f.ctx()).as_deref(), Some("Reshape search"));
    undo::undo_last(&f.ctx()).unwrap();
    assert_eq!(rev_of(&f, "HEAD"), c1);
}

// ---- M5: profiles, push, GitHub ----

pub(super) fn profile(label: &str, login: &str) -> accounts::Profile {
    accounts::Profile {
        id: String::new(),
        label: label.into(),
        name: format!("{label} Name"),
        email: format!("{}@example.invalid", label.to_lowercase()),
        login: login.into(),
        host: "github.com".into(),
    }
}

#[test]
fn profiles_are_stored_and_applied_per_repo() {
    let f = plain_repo();
    let saved = Accounts::new(Db::app(&f.root.join("config")), Default::default());
    let ctx = f.ctx();
    let list = saved.save(profile("Work", "work-login")).unwrap();
    let list2 = saved.save(profile("Personal", "")).unwrap();
    assert_eq!(list.len(), 1);
    assert_eq!(
        list2.iter().map(|p| p.id.as_str()).collect::<Vec<_>>(),
        ["p1", "p2"]
    );
    assert!(saved.save(profile("Bad", "not a login")).is_err());
    let mut bad = profile("Bad", "");
    bad.email = "nope".into();
    assert!(saved.save(bad).unwrap_err().contains("email"));

    let work = list2[0].clone();
    accounts::apply(&ctx, &work).unwrap();
    let id = accounts::identity(&ctx, &list2);
    assert_eq!(id.profile.as_deref(), Some("p1"));
    assert_eq!(id.email.value.as_deref(), Some("work@example.invalid"));
    assert_eq!(id.email.scope.as_deref(), Some("local"));
    assert_eq!(id.login.value.as_deref(), Some("work-login"));

    // Switching to a profile without a login removes the pinned GitHub account.
    accounts::apply(&ctx, &list2[1]).unwrap();
    let id = accounts::identity(&ctx, &list2);
    assert_eq!(id.profile.as_deref(), Some("p2"));
    assert!(id.login.value.is_none());

    let mut renamed = work.clone();
    renamed.label = "Job".into();
    let list3 = saved.save(renamed).unwrap();
    assert_eq!(list3[0].label, "Job");
    let list4 = saved.delete("p1").unwrap();
    assert_eq!(list4.len(), 1);
    assert_eq!(saved.list().unwrap(), list4);
}

#[test]
fn push_sets_upstream_and_never_forces() {
    let f = fixture();
    sh(&f.work, &["checkout", "-q", "-b", "fresh"]);
    commit(&f.work, "fresh.txt", "fresh work");
    let msg = forge::push(&f.ctx(), "fresh", None).unwrap();
    assert_eq!(msg, "Pushed fresh to origin.");
    assert_eq!(rev_of(&f, "origin/fresh"), rev_of(&f, "fresh"));
    assert_eq!(sh(&f.work, &["config", "branch.fresh.remote"]), "origin");

    // A rewritten branch is refused instead of overwriting the remote.
    sh(&f.work, &["commit", "-q", "--amend", "-m", "rewritten"]);
    assert!(forge::push(&f.ctx(), "fresh", None).is_err());
    assert_ne!(rev_of(&f, "origin/fresh"), rev_of(&f, "fresh"));
}

/// What a stubbed forge answers: status line, JSON body, and an ETag.
pub(super) type Reply = (&'static str, serde_json::Value, Option<&'static str>);

/// A tiny HTTP server that plays a forge API: `respond(method, path, body, auth, if_none_match)`
/// gives each answer. Returns its base URL and the requests seen (`method path auth body`).
pub(super) fn forge_stub(
    respond: impl Fn(&str, &str, &str, &str, &str) -> Reply + Send + 'static,
) -> (String, std::sync::Arc<std::sync::Mutex<Vec<String>>>) {
    use std::io::{BufRead, BufReader, Read};
    let listener = std::net::TcpListener::bind("127.0.0.1:0").unwrap();
    let base = format!("http://{}", listener.local_addr().unwrap());
    let seen = std::sync::Arc::new(std::sync::Mutex::new(Vec::new()));
    let log = seen.clone();
    std::thread::spawn(move || {
        for stream in listener.incoming() {
            let Ok(stream) = stream else { continue };
            let mut reader = BufReader::new(stream.try_clone().unwrap());
            let mut first = String::new();
            reader.read_line(&mut first).unwrap();
            let (mut len, mut auth, mut tag) = (0usize, String::new(), String::new());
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
                if lower.starts_with("if-none-match:") {
                    tag = line["if-none-match:".len()..].trim().to_string();
                }
            }
            let mut body = vec![0; len];
            reader.read_exact(&mut body).unwrap();
            let body = String::from_utf8_lossy(&body).to_string();
            let mut parts = first.split_whitespace();
            let (method, path) = (parts.next().unwrap_or(""), parts.next().unwrap_or(""));
            log.lock().unwrap().push(format!("{method} {path} {auth} {body}"));
            let (status, json, etag) = respond(method, path, &body, &auth, &tag);
            let text = if status.starts_with("304") || json.is_null() {
                String::new()
            } else {
                json.to_string()
            };
            let etag = etag.map(|e| format!("ETag: {e}\r\n")).unwrap_or_default();
            let head = format!(
                "HTTP/1.1 {status}\r\nContent-Type: application/json\r\n{etag}Content-Length: {}\r\nConnection: close",
                text.len()
            );
            answer(stream, &format!("{head}\r\n\r\n{text}"));
        }
    });
    (base, seen)
}

/// A stub of the GitHub API for one repository, `lea/demo`, whose PR #7 heads at `sha`. Its
/// GraphQL API answers once and is out of order after that.
fn github_stub(sha: String) -> (String, std::sync::Arc<std::sync::Mutex<Vec<String>>>) {
    let asked = std::sync::atomic::AtomicBool::new(false);
    forge_stub(move |method, path, body, auth, _| {
            let commit = |oid: &str, conclusion: &str| {
                serde_json::json!({ "oid": oid, "statusCheckRollup": { "contexts": { "nodes": [{
                    "__typename": "CheckRun", "status": "COMPLETED", "conclusion": conclusion,
                    "url": "https://github.com/lea/demo/actions/runs/1"
                }]}}})
            };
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
            } else if path == "/graphql" && asked.swap(true, std::sync::atomic::Ordering::SeqCst) {
                ("502 Bad Gateway", serde_json::json!({ "message": "Something went wrong" }))
            } else if path == "/graphql" {
                let req: serde_json::Value = serde_json::from_str(body).unwrap();
                assert_eq!(req["variables"], serde_json::json!({ "owner": "lea", "name": "demo" }));
                // The commits of branches without a request are asked for by name.
                let query = req["query"].as_str().unwrap();
                let main = query.split("c0: object(oid: \"").nth(1).unwrap().split('"').next().unwrap();
                (
                    "200 OK",
                    serde_json::json!({ "data": { "repository": {
                        "defaultBranchRef": { "name": "main" },
                        "pullRequests": { "nodes": [{
                            "number": 7, "title": "Search box", "url": "https://github.com/lea/demo/pull/7",
                            "isDraft": false, "headRefName": "search", "headRefOid": sha, "baseRefName": "main",
                            "isCrossRepository": false, "author": { "__typename": "User", "login": "test-login" },
                            "reviewRequests": { "totalCount": 0 },
                            "latestOpinionatedReviews": { "nodes": [{ "state": "APPROVED" }] },
                            "commits": { "nodes": [{ "commit": commit(&sha, "FAILURE") }] }
                        }]},
                        "c0": commit(main, "SUCCESS")
                    }}}),
                )
            } else if path == "/repos/lea/demo" {
                ("200 OK", serde_json::json!({ "default_branch": "main" }))
            } else if method == "POST" && path == "/repos/lea/demo/pulls/8/requested_reviewers" {
                ("201 Created", pr(8, "Search box"))
            } else if path.starts_with("/repos/lea/demo/commits?sha=") {
                (
                    "200 OK",
                    serde_json::json!([{ "commit": { "author": { "email": "demo@example.invalid" } }, "author": { "login": "demo" } }]),
                )
            } else if method == "PATCH" && path == "/repos/lea/demo/releases/55" && body.contains("\"body\"") {
                let req: serde_json::Value = serde_json::from_str(body).unwrap();
                (
                    "200 OK",
                    serde_json::json!({ "id": 55, "tag_name": "v0.2", "name": req["name"], "draft": true,
                        "prerelease": req["prerelease"], "html_url": "u" }),
                )
            } else if path.starts_with("/repos/lea/demo/pulls/7/reviews") {
                (
                    "200 OK",
                    serde_json::json!([{ "user": { "login": "rev" }, "state": "APPROVED" }]),
                )
            } else if path.starts_with("/repos/lea/demo/actions/runs?branch=") {
                let branch = &path["/repos/lea/demo/actions/runs?branch=".len()..];
                let branch = branch.split('&').next().unwrap_or("");
                (
                    "200 OK",
                    serde_json::json!({ "workflow_runs": [{
                        "id": if branch == "main" { 100 } else { 101 }, "run_number": 3, "name": "CI",
                        "head_branch": branch, "head_sha": "abc", "status": "completed",
                        "conclusion": if branch == "main" { "success" } else { "failure" },
                        "html_url": "https://github.com/lea/demo/actions/runs/100",
                        "run_started_at": if branch == "main" { "2026-12-01T10:00:00Z" } else { "2026-12-02T10:00:00Z" },
                        "updated_at": "2026-12-02T10:03:00Z"
                    }]}),
                )
            } else if method == "POST" && path == "/repos/lea/demo/actions/runs/101/rerun-failed-jobs" {
                ("201 Created", serde_json::Value::Null)
            } else if path == "/repos/lea/demo/releases?per_page=20" {
                ("200 OK", serde_json::json!([]))
            } else if method == "POST" && path == "/repos/lea/demo/releases" {
                let req: serde_json::Value = serde_json::from_str(&body).unwrap();
                (
                    "201 Created",
                    serde_json::json!({ "id": 55, "tag_name": req["tag_name"], "name": req["name"],
                        "draft": req["draft"], "prerelease": false, "published_at": null,
                        "created_at": "2026-12-14T10:00:00Z",
                        "html_url": "https://github.com/lea/demo/releases/tag/v0.2" }),
                )
            } else if path == "/repos/lea/demo/releases/55" && method == "PATCH" {
                (
                    "200 OK",
                    serde_json::json!({ "id": 55, "tag_name": "v0.2", "name": "v0.2", "draft": false,
                        "published_at": "2026-12-14T11:00:00Z", "html_url": "u" }),
                )
            } else if path == "/repos/lea/demo/releases/55" && method == "GET" {
                let api = std::env::var("GIT_MANAGER_GITHUB_API").unwrap_or_default();
                let upload_url = format!("{api}/uploads/repos/lea/demo/releases/55/assets{{?name,label}}");
                (
                    "200 OK",
                    serde_json::json!({ "id": 55, "tag_name": "v0.2", "name": "v0.2", "body": "One\r\ntwo",
                        "draft": true, "upload_url": upload_url }),
                )
            } else if method == "POST" && path.starts_with("/uploads/repos/lea/demo/releases/55/assets?name=") {
                let name = path.rsplit('=').next().unwrap_or("");
                (
                    "201 Created",
                    serde_json::json!({ "id": 900, "name": name, "size": body.len(), "download_count": 0,
                        "state": "uploaded", "browser_download_url": format!("https://github.com/x/{name}") }),
                )
            } else if path == "/repos/lea/demo/releases/55" && method == "DELETE" {
                ("204 No Content", serde_json::Value::Null)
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
            (status, json, None)
    })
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
    let st = forge::status(&f.ctx());
    assert_eq!(
        st.repo.as_ref().map(|r| r.web_url.as_str()),
        Some("https://github.com/lea/demo")
    );
    assert!(st.error.as_deref().unwrap().contains("Choose a profile"));

    let (base, seen) = github_stub(c1.clone());
    let _api = forge_api();
    // SAFETY: the tests that read or write this variable take turns.
    unsafe { std::env::set_var("GIT_MANAGER_GITHUB_API", &base) };
    accounts::apply(&f.ctx(), &profile("Work", "test-login")).unwrap();
    let st = forge::status(&f.ctx());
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
    // All of that was one request, besides pipelines and releases.
    let asked = |what: &str| seen.lock().unwrap().iter().filter(|r| r.contains(what)).count();
    assert_eq!((asked("POST /graphql"), asked("check-runs"), asked("/pulls")), (1, 0, 0));

    let d = forge::pr_draft(&f.ctx(), "mixed", "main").unwrap();
    assert_eq!((d.commits, d.unpushed, d.on_remote), (3, 3, false));
    assert_eq!(d.title, "Mixed: Search box using helper");
    let request_body = d.body;
    assert!(
        request_body.ends_with("\n- Helper plus footer fix\n- Search box using helper"),
        "newest first: {request_body}"
    );
    let d = forge::pr_draft(&f.ctx(), "search", "main").unwrap();
    assert_eq!((d.commits, d.unpushed, d.on_remote), (1, 0, true));
    assert_eq!(
        (d.title.as_str(), d.body.as_str()),
        ("Search box using helper", "")
    );

    // A branch that is not pushed is refused before anything is sent.
    let err = forge::create_request(&f.ctx(), "mixed", "main", "Mixed", "", false).unwrap_err();
    assert!(err.contains("Push mixed first"), "{err}");
    let pr = forge::create_request(&f.ctx(), "search", "main", "Search box", "Adds it", true).unwrap();
    assert_eq!(pr.number, 8);
    assert_eq!(pr.title, "Search box");
    let posted = seen
        .lock()
        .unwrap()
        .iter()
        .find(|r| r.starts_with("POST /repos"))
        .cloned()
        .unwrap();
    assert!(
        posted.contains("\"head\":\"search\"") && posted.contains("\"draft\":true"),
        "{posted}"
    );
    assert_eq!(rev_of(&f, "HEAD"), c3);

    // Reviewers come from CODEOWNERS on the base branch, without the account itself.
    assert!(d.reviewers.is_empty(), "no CODEOWNERS yet");
    sh(&f.work, &["checkout", "-q", "-b", "owned", "main"]);
    std::fs::create_dir_all(f.work.join(".github")).unwrap();
    let owners = "* @test-login @kim @team/core\n/elsewhere/ @bo\n";
    std::fs::write(f.work.join(".github/CODEOWNERS"), owners).unwrap();
    sh(&f.work, &["add", "-A"]);
    sh(&f.work, &["commit", "-q", "-m", "Owners"]);
    sh(&f.work, &["checkout", "-q", "-b", "change"]);
    commit(&f.work, "change.txt", "A change");
    let d = forge::pr_draft(&f.ctx(), "change", "owned").unwrap();
    let who: Vec<(&str, bool, usize)> = d.reviewers.iter().map(|r| (r.name.as_str(), r.team, r.files)).collect();
    assert_eq!(who, [("kim", false, 1), ("team/core", true, 1)]);
    sh(&f.work, &["checkout", "-q", "mixed"]);
    sh(&f.work, &["branch", "-q", "-D", "owned", "change"]);
    forge::requests::ask_reviewers(&f.ctx(), 8, &["kim".into(), "team/core".into()]).unwrap();
    let posted = seen.lock().unwrap().iter().find(|r| r.contains("requested_reviewers")).cloned().unwrap();
    assert!(posted.contains("\"reviewers\":[\"kim\"]") && posted.contains("\"team_reviewers\":[\"core\"]"), "{posted}");

    // M26: reviews, pipelines on the checked-out and the default branch.
    assert_eq!(st.prs[0].review, "approved");
    let runs: Vec<(u64, &str)> = st.pipelines.iter().map(|p| (p.id, p.state.as_str())).collect();
    assert_eq!(runs, [(101, "failure"), (100, "success")], "{:?}", st.extras_error);
    assert!(forge::pipelines::run_again(&f.ctx(), 101).unwrap().contains("again"));

    // A request from a fork: its head is fetched outside refs/remotes, shown in the graph,
    // checked out as pr-4, and forgotten once the request is closed.
    let remote = f.root.join("gh-remote.git");
    sh(&f.root, &["init", "-q", "--bare", remote.to_str().unwrap()]);
    sh(&f.work, &["checkout", "-q", "-b", "fork-work", "main"]);
    commit(&f.work, "fork.txt", "From a fork");
    let fork_tip = rev_of(&f, "HEAD");
    sh(&f.work, &["push", "-q", remote.to_str().unwrap(), "HEAD:refs/pull/4/head"]);
    sh(&f.work, &["checkout", "-q", "mixed"]);
    sh(&f.work, &["branch", "-q", "-D", "fork-work"]);
    let instead = format!("url.{}.insteadOf", remote.to_str().unwrap());
    sh(&f.work, &["config", &instead, "https://github.com/lea/demo.git"]);
    assert_eq!(forge::requests::fetch_head(&f.ctx(), 4).unwrap(), fork_tip);
    assert_eq!(rev_of(&f, "refs/pull/origin/4"), fork_tip);
    let g = graph::load_with(&f.ctx(), 100, &Default::default()).unwrap();
    assert!(g.rows.iter().any(|r| r.hash == fork_tip), "the fetched head is in the graph");
    let msg = forge::requests::check_out_fork(&f.ctx(), 4).unwrap();
    assert!(msg.contains("pr-4"), "{msg}");
    assert_eq!(rev_of(&f, "HEAD"), fork_tip);
    assert_eq!(sh(&f.work, &["symbolic-ref", "--short", "HEAD"]), "pr-4");
    sh(&f.work, &["checkout", "-q", "mixed"]);
    // GraphQL fails now: the REST calls give the same answer.
    let rest = forge::status(&f.ctx());
    assert!(rest.error.is_none(), "{:?}", rest.error);
    assert_eq!((&rest.prs, &rest.default_branch), (&st.prs, &st.default_branch));
    let checks = |s: &forge::ForgeStatus| -> Vec<_> {
        s.checks.iter().filter(|c| c.branch != "pr-4").map(|c| (c.branch.clone(), c.sha.clone(), c.checks.clone())).collect()
    };
    assert_eq!(checks(&rest), checks(&st));
    assert!(asked("check-runs") > 0);
    assert!(
        sh(&f.work, &["for-each-ref", "refs/pull/"]).is_empty(),
        "closed requests' heads are deleted"
    );

    // Releases: notes from the commits since the previous tag; the tag is pushed first; the
    // release is saved as a draft, then published or deleted.
    sh(&f.work, &["tag", "v0.1", "main"]);
    sh(&f.work, &["tag", "-a", "v0.2", "-m", "v0.2", "mixed"]);
    let d = forge::releases::draft(&f.ctx(), "v0.2").unwrap();
    assert_eq!(d.previous.as_deref(), Some("v0.1"));
    assert_eq!(d.commits, 3);
    assert!(d.notes.starts_with("Changes since v0.1:\n\n- Underline tweak"), "{}", d.notes);
    assert_eq!(d.notes, format!("Changes since v0.1:\n\n{request_body}"), "both list commits the same way");
    assert!(!d.on_remote && d.drafts);
    let new = forge::releases::NewRelease {
        tag: "v0.2".into(),
        name: String::new(),
        notes: d.notes.clone(),
        prerelease: false,
        publish: false,
        files: vec![],
        checksums: false,
    };
    let r = forge::releases::create(&f.ctx(), &new, &mut |_| {}).unwrap();
    assert_eq!((r.id, r.name.as_str(), r.draft), (55, "v0.2", true));
    // The tag was only here: the draft was saved first, naming the tag's commit, then pushed.
    let made = seen.lock().unwrap().iter().find(|r| r.starts_with("POST /repos/lea/demo/releases")).cloned().unwrap();
    let tagged = sh(&f.work, &["rev-parse", "v0.2^{commit}"]);
    assert!(made.contains(&format!("\"target_commitish\":\"{tagged}\"")), "{made}");

    // Files go to the draft's upload address, each with its progress, then SHA256SUMS.
    let out = f.root.join("out");
    std::fs::create_dir_all(&out).unwrap();
    std::fs::write(out.join("app.zip"), "zip bytes").unwrap();
    std::fs::write(out.join("app.exe"), "exe").unwrap();
    let mut events = Vec::new();
    let attach = forge::releases::Attach {
        id: 55,
        paths: vec![out.join("app.zip").to_string_lossy().into(), out.join("app.exe").to_string_lossy().into()],
        replace: false,
        checksums: true,
    };
    forge::releases::attach(&f.ctx(), &attach, &mut |p| events.push((p.file, p.index, p.sent, p.total))).unwrap();
    assert_eq!(events.last().unwrap(), &("SHA256SUMS".to_string(), 2, 148, 148));
    assert!(events.contains(&("app.zip".to_string(), 0, 9, 9)));
    let uploads: Vec<String> = seen.lock().unwrap().iter().filter(|r| r.starts_with("POST /uploads/")).cloned().collect();
    assert_eq!(uploads.len(), 3, "{uploads:?}");
    assert!(uploads[0].contains("?name=app.zip Bearer tok123 zip bytes"), "{}", uploads[0]);
    let sums = &uploads[2];
    assert!(sums.contains(&format!("{}  app.zip", forge::releases::sha256_of(&out.join("app.zip")).unwrap())), "{sums}");
    let twice = forge::releases::Attach { paths: vec![attach.paths[0].clone(), attach.paths[0].clone()], ..attach };
    assert!(forge::releases::attach(&f.ctx(), &twice, &mut |_| {}).unwrap_err().contains("Two of the files"));
    assert!(!sh(&f.work, &["ls-remote", "--tags", remote.to_str().unwrap(), "v0.2"]).is_empty());
    // The title and notes can be changed afterwards, read fresh first.
    let text = forge::releases::text(&f.ctx(), 55, "v0.2").unwrap();
    assert_eq!((text.name.as_str(), text.notes.as_str()), ("v0.2", "One\ntwo"));
    let edit = forge::releases::EditRelease {
        id: 55,
        tag: "v0.2".into(),
        name: "Search".into(),
        notes: "Better notes".into(),
        prerelease: true,
    };
    let r = forge::releases::edit(&f.ctx(), &edit).unwrap();
    assert_eq!((r.name.as_str(), r.draft, r.prerelease), ("Search", true, true));
    let sent = seen.lock().unwrap().iter().rfind(|r| r.starts_with("PATCH")).cloned().unwrap();
    assert!(sent.contains("\"body\":\"Better notes\"") && !sent.contains("draft"), "{sent}");
    assert!(!forge::releases::publish(&f.ctx(), 55).unwrap().draft);
    forge::releases::delete_draft(&f.ctx(), 55).unwrap();
    assert!(seen.lock().unwrap().iter().any(|r| r.starts_with("DELETE /repos/lea/demo/releases/55")));
}

#[test]
fn gitlab_merge_requests_pipelines_and_the_disk_cache() {
    let (f, [c1, _, _]) = mixed_repo();
    let main_tip = rev_of(&f, "main");
    // origin is a project in a subgroup on gitlab.com that has main and search.
    sh(&f.work, &["remote", "add", "origin", "git@gitlab.com:team/web/demo.git"]);
    sh(&f.work, &["update-ref", "refs/remotes/origin/main", &main_tip]);
    sh(&f.work, &["symbolic-ref", "refs/remotes/origin/HEAD", "refs/remotes/origin/main"]);
    sh(&f.work, &["branch", "search", &c1]);
    sh(&f.work, &["update-ref", "refs/remotes/origin/search", &c1]);
    sh(&f.work, &["config", "credential.helper", ""]);
    sh(
        &f.work,
        &["config", "--add", "credential.helper", "!f() { echo username=gl-login; echo password=glpat-tok; }; f"],
    );
    let not_modified = std::sync::Arc::new(std::sync::atomic::AtomicUsize::new(0));
    let counter = not_modified.clone();
    let sha = c1.clone();
    let (base, seen) = forge_stub(move |method, path, body, auth, tag| {
        let project = "/projects/team%2Fweb%2Fdemo";
        let mr = |iid: u64, title: &str| {
            serde_json::json!({
                "iid": iid, "title": title, "web_url": format!("https://gitlab.com/team/web/demo/-/merge_requests/{iid}"),
                "source_branch": "search", "target_branch": "main", "sha": sha, "draft": false,
                "author": { "username": "gl-login" }, "source_project_id": 5, "target_project_id": 5
            })
        };
        if auth != "Bearer glpat-tok" {
            ("401 Unauthorized", serde_json::json!({ "message": "401 Unauthorized" }), None)
        } else if method == "POST" && path == format!("{project}/merge_requests") {
            let req: serde_json::Value = serde_json::from_str(body).unwrap();
            ("201 Created", mr(8, req["title"].as_str().unwrap()), None)
        } else if path == format!("{project}/merge_requests?state=opened&per_page=100") {
            if tag == "\"v1\"" {
                counter.fetch_add(1, std::sync::atomic::Ordering::SeqCst);
                ("304 Not Modified", serde_json::Value::Null, Some("\"v1\""))
            } else {
                ("200 OK", serde_json::json!([mr(7, "Search box")]), Some("\"v1\""))
            }
        } else if method == "PUT" && path.starts_with(&format!("{project}/packages/generic/demo/v3.0/")) {
            ("201 Created", serde_json::json!({ "message": "201 Created" }), None)
        } else if method == "POST" && path == format!("{project}/releases") {
            let req: serde_json::Value = serde_json::from_str(body).unwrap();
            let links: Vec<serde_json::Value> = req["assets"]["links"]
                .as_array()
                .cloned()
                .unwrap_or_default()
                .into_iter()
                .enumerate()
                .map(|(i, l)| serde_json::json!({ "id": 40 + i, "name": l["name"], "url": l["url"],
                    "direct_asset_url": format!("https://gitlab.com/team/web/demo/-/releases/v3.0/downloads{}", l["direct_asset_path"].as_str().unwrap_or("")) }))
                .collect();
            (
                "201 Created",
                serde_json::json!({ "tag_name": req["tag_name"], "name": req["name"], "released_at": "2026-12-15T10:00:00Z",
                    "assets": { "links": links }, "_links": { "self": "https://gitlab.com/team/web/demo/-/releases/v3.0" } }),
                None,
            )
        } else if path == format!("{project}/releases/v3.0") {
            if method == "PUT" {
                let req: serde_json::Value = serde_json::from_str(body).unwrap();
                ("200 OK", serde_json::json!({ "tag_name": "v3.0", "name": req["name"] }), None)
            } else {
                ("200 OK", serde_json::json!({ "tag_name": "v3.0", "name": "v3.0", "description": "Notes" }), None)
            }
        } else if path == "/graphql" {
            let req: serde_json::Value = serde_json::from_str(body).unwrap();
            assert_eq!(req["variables"]["path"], "team/web/demo");
            let commit = serde_json::json!({ "lastCommit": { "author": { "username": "Kim" } } });
            ("200 OK", serde_json::json!({ "data": { "project": { "repository": { "c0": commit } } } }), None)
        } else if path.starts_with("/users?username=") {
            let name = path.rsplit('=').next().unwrap();
            let picture = "/uploads/kim.png";
            ("200 OK", serde_json::json!([{ "id": if name == "kim" { 31 } else { 32 }, "avatar_url": picture }]), None)
        } else if method == "PUT" && path == format!("{project}/merge_requests/8") {
            ("200 OK", serde_json::json!({ "reviewers": [{ "username": "kim" }] }), None)
        } else if path == "/groups?min_access_level=30&order_by=path&per_page=100" {
            ("200 OK", serde_json::json!([{ "full_path": "team" }, { "full_path": "team/web" }]), None)
        } else if path == "/namespaces/team%2Fweb" {
            ("200 OK", serde_json::json!({ "id": 77 }), None)
        } else if method == "POST" && path == "/projects" {
            let req: serde_json::Value = serde_json::from_str(body).unwrap();
            let web = format!("https://gitlab.com/team/web/{}", req["path"].as_str().unwrap());
            ("201 Created", serde_json::json!({ "http_url_to_repo": format!("{web}.git"), "web_url": web }), None)
        } else if path == project {
            ("200 OK", serde_json::json!({ "default_branch": "main" }), None)
        } else if path.ends_with("/statuses?per_page=100") {
            let failing = path.contains(&sha);
            let state = if failing { "failed" } else { "success" };
            ("200 OK", serde_json::json!([{ "status": state, "target_url": "https://gitlab.com/j/1" }]), None)
        } else {
            ("404 Not Found", serde_json::json!({ "message": "404 Not Found" }), None)
        }
    });
    let _api = forge_api();
    // SAFETY: the tests that read or write this variable take turns.
    unsafe { std::env::set_var("GIT_MANAGER_GITLAB_API", &base) };
    let mut p = profile("Lab", "gl-login");
    p.host = "gitlab.com".into();
    accounts::apply(&f.ctx(), &p).unwrap();
    assert_eq!(sh(&f.work, &["config", "credential.https://gitlab.com.username"]), "gl-login");
    let id = accounts::identity(&f.ctx(), &[accounts::Profile { id: "p1".into(), ..p.clone() }]);
    assert_eq!((id.host.as_str(), id.profile.as_deref()), ("gitlab.com", Some("p1")));

    let st = forge::status(&f.ctx());
    assert!(st.error.is_none(), "{:?}", st.error);
    let fr = st.repo.clone().unwrap();
    assert_eq!((fr.kind, fr.owner.as_str(), fr.name.as_str()), (forge::Kind::Gitlab, "team/web", "demo"));
    assert_eq!(fr.web_url, "https://gitlab.com/team/web/demo");
    assert_eq!(st.default_branch.as_deref(), Some("main"));
    assert_eq!((st.prs.len(), st.prs[0].number, st.prs[0].head.as_str()), (1, 7, "search"));
    let by_branch: std::collections::HashMap<_, _> =
        st.checks.iter().map(|c| (c.branch.as_str(), c.checks.state.as_str())).collect();
    assert_eq!(by_branch.get("main"), Some(&"success"));
    assert_eq!(by_branch.get("search"), Some(&"failure"));

    // Asking again sends the ETag; the 304 gives the same merge requests.
    let again = forge::status(&f.ctx());
    assert_eq!(not_modified.load(std::sync::atomic::Ordering::SeqCst), 1);
    assert_eq!(again.prs, st.prs);

    let mr = forge::create_request(&f.ctx(), "search", "main", "Search box", "Adds it", true).unwrap();
    assert_eq!(mr.number, 8);
    let posted = seen.lock().unwrap().iter().find(|r| r.starts_with("POST")).cloned().unwrap();
    assert!(
        posted.contains("\"source_branch\":\"search\"") && posted.contains("\"title\":\"Draft: Search box\""),
        "{posted}"
    );

    // Reviewers go by user id; GitLab says who it kept.
    forge::requests::ask_reviewers(&f.ctx(), 8, &["kim".into()]).unwrap();
    let sent = seen.lock().unwrap().iter().rfind(|r| r.starts_with("PUT")).cloned().unwrap();
    assert!(sent.contains("\"reviewer_ids\":[31]"), "{sent}");
    let left = forge::requests::ask_reviewers(&f.ctx(), 8, &["kim".into(), "bo".into()]).unwrap_err();
    assert_eq!(left, "GitLab did not take bo as reviewer.");

    // An author without a private commit address is looked up from a commit, once.
    let row = [[main_tip.clone(), "Kim@work.example".to_string()]];
    let found = forge::authors::logins(&f.ctx(), &row);
    let kim = &found["kim@work.example"];
    assert_eq!((kim.host.as_str(), kim.login.as_str()), ("gitlab.com", "kim"));
    assert_eq!(forge::authors::logins(&f.ctx(), &row), found);
    assert_eq!(seen.lock().unwrap().iter().filter(|r| r.contains(" /graphql ")).count(), 1);

    // Publishing makes the project in a group (by its id), then pushes to it.
    let made = hub::create_repo(&f.ctx(), &hub::NewRepo {
        parent: &f.root,
        name: "card",
        gitignore: None,
        readme: true,
        identity: Some(("Demo", "demo@example.invalid", "", "")),
    })
    .unwrap();
    let published = f.root.join("card.git");
    sh(&f.root, &["init", "-q", "--bare", published.to_str().unwrap()]);
    sh(&made, &["config", &format!("url.{}.insteadOf", published.to_str().unwrap()), "https://gitlab.com/team/web/card.git"]);
    let there = f.ctx().at(&made);
    let info = hub::publish_info(&there, "gitlab.com", "gl-login").unwrap();
    assert_eq!(info.owners, ["gl-login", "team", "team/web"]);
    assert_eq!((info.name.as_str(), info.remote.as_str()), ("card", "origin"));
    let done = hub::publish(&there, &hub::Publish {
        host: "gitlab.com".into(),
        login: "gl-login".into(),
        owner: "team/web".into(),
        name: "card".into(),
        description: "Cards".into(),
        private: true,
    })
    .unwrap();
    assert_eq!(done.url, "https://gitlab.com/team/web/card");
    let sent = seen.lock().unwrap().iter().find(|r| r.starts_with("POST /projects ")).cloned().unwrap();
    assert!(sent.contains("\"namespace_id\":77") && sent.contains("\"visibility\":\"private\""), "{sent}");
    assert_eq!(sh(&made, &["config", "credential.https://gitlab.com.username"]), "gl-login");
    assert_eq!(sh(&published, &["rev-parse", "main"]), sh(&made, &["rev-parse", "main"]));

    // A release with files: they go to the package registry first, then the release links them.
    // The tag is pushed to a local bare repository standing in for gitlab.com.
    let bare = f.root.join("gl.git");
    sh(&f.root, &["init", "-q", "--bare", bare.to_str().unwrap()]);
    sh(&f.work, &["config", &format!("url.{}.insteadOf", bare.to_str().unwrap()), "git@gitlab.com:team/web/demo.git"]);
    sh(&f.work, &["tag", "v3.0", "main"]);
    let out = f.root.join("out");
    std::fs::create_dir_all(&out).unwrap();
    std::fs::write(out.join("My App.tar.gz"), "tarball").unwrap();
    let new = forge::releases::NewRelease {
        tag: "v3.0".into(),
        name: String::new(),
        notes: "Notes".into(),
        prerelease: false,
        publish: true,
        files: vec![out.join("My App.tar.gz").to_string_lossy().into()],
        checksums: true,
    };
    let mut sent = Vec::new();
    let r = forge::releases::create(&f.ctx(), &new, &mut |p| sent.push((p.file, p.sent))).unwrap();
    assert!(sent.contains(&("My App.tar.gz".to_string(), 7)), "{sent:?}");
    let files: Vec<(&str, &str)> = r.files.iter().map(|x| (x.name.as_str(), x.url.as_str())).collect();
    assert_eq!(
        files,
        [
            ("My App.tar.gz", "https://gitlab.com/team/web/demo/-/releases/v3.0/downloads/My-App.tar.gz"),
            ("SHA256SUMS", "https://gitlab.com/team/web/demo/-/releases/v3.0/downloads/SHA256SUMS"),
        ]
    );
    let log = seen.lock().unwrap().clone();
    let puts: Vec<&String> = log.iter().filter(|r| r.starts_with("PUT ") && r.contains("/packages/")).collect();
    assert_eq!(puts.len(), 2, "{puts:?}");
    assert!(puts[0].contains("/packages/generic/demo/v3.0/My-App.tar.gz Bearer glpat-tok tarball"), "{}", puts[0]);
    let made = log.iter().rposition(|r| r.starts_with("POST /projects/team%2Fweb%2Fdemo/releases")).unwrap();
    assert!(made > log.iter().rposition(|r| r.starts_with("PUT ")).unwrap(), "files go up before the release");
    assert!(log[made].contains("\"link_type\":\"package\"") && log[made].contains(&format!("{base}/projects/")), "{}", log[made]);
    assert!(!sh(&f.root, &["--git-dir", bare.to_str().unwrap(), "tag", "-l", "v3.0"]).is_empty());

    // Its title and notes can be changed; the tag names the release.
    assert_eq!(forge::releases::text(&f.ctx(), 0, "v3.0").unwrap().notes, "Notes");
    let edit = forge::releases::EditRelease {
        id: 0,
        tag: "v3.0".into(),
        name: " ".into(),
        notes: "Better notes".into(),
        prerelease: false,
    };
    assert_eq!(forge::releases::edit(&f.ctx(), &edit).unwrap().name, "v3.0");
    let sent = seen.lock().unwrap().iter().rfind(|r| r.starts_with("PUT")).cloned().unwrap();
    assert!(sent.contains("/releases/v3.0 ") && sent.contains("\"description\":\"Better notes\""), "{sent}");

    // When GitLab refuses, the last saved state stays on screen, marked stale.
    let host = forge::Host::named(&f.ctx(), "gitlab.com").unwrap();
    forge::auth::forget(&f.ctx(), &host, "gl-login");
    // The empty entry first keeps the machine's helpers (GCM) out, as above; without it GCM
    // would be asked, and show its sign-in.
    sh(&f.work, &["config", "--unset-all", "credential.helper"]);
    sh(&f.work, &["config", "credential.helper", ""]);
    sh(
        &f.work,
        &["config", "--add", "credential.helper", "!f() { echo username=gl-login; echo password=wrong; }; f"],
    );
    let failed = forge::status(&f.ctx());
    assert!(failed.error.as_deref().unwrap().contains("did not accept"), "{:?}", failed.error);
    assert!(failed.stale);
    assert_eq!(failed.prs, st.prs);
    assert!(failed.fetched_at.is_some());
    forge::auth::forget(&f.ctx(), &host, "gl-login");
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

    let d = graph::detail(&f.ctx(), &head).unwrap();
    let by = |p: &str| d.files.iter().find(|x| x.path == p).unwrap();
    let lines = |p: &str| by(p).lines.unwrap();
    assert_eq!((lines("f.txt").added, lines("f.txt").deleted), (1, 1));
    assert_eq!(by("kept.txt").old_path.as_deref(), Some("gone.txt"));
    assert_eq!((lines("kept.txt").added, lines("kept.txt").deleted), (0, 0));
    assert!(lines("img.bin").binary);
    assert_eq!(lines("src/ui/a.ts").added, 2);

    let diff = changes::commit_file_diff(&f.ctx(), &head, "f.txt", None).unwrap();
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
    let renamed = changes::commit_file_diff(&f.ctx(), &head, "kept.txt", Some("gone.txt")).unwrap();
    assert!(renamed.section.hunks.is_empty());
    let bin = changes::commit_file_diff(&f.ctx(), &head, "img.bin", None).unwrap();
    assert!(bin.section.binary);

    // Root commit: everything is added.
    let root = sh(&f.work, &["rev-list", "--max-parents=0", "HEAD"]);
    let first = changes::commit_file_diff(&f.ctx(), &root, "gone.txt", None).unwrap();
    assert_eq!(first.section.hunks[0].lines.len(), 3);
    assert_eq!(
        graph::detail(&f.ctx(), &root).unwrap().files[0]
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
    let st = changes::status(&f.ctx()).unwrap();
    let get = |p: &str| st.iter().find(|x| x.path == p).unwrap().lines.unwrap();
    // Staged: 15 lines -> "only" (+1 -15); unstaged: +1.
    assert_eq!((get("f.txt").added, get("f.txt").deleted), (2, 15));
    assert_eq!(get("new.txt").added, 3);
}

#[test]
fn merge_commit_files_are_against_the_first_parent() {
    let f = fixture();
    let merge = sh(&f.work, &["rev-parse", "main"]);
    let d = graph::detail(&f.ctx(), &merge).unwrap();
    assert_eq!(d.parents.len(), 2);
    let file = &d.files[0];
    assert_eq!(file.path, "feature-footer.txt");
    assert_eq!(file.lines.unwrap().added, 1);
    let diff = changes::commit_file_diff(&f.ctx(), &merge, &file.path, None).unwrap();
    assert_eq!(diff.first_parent.as_deref(), Some(d.parents[0].as_str()));
    assert_eq!(diff.section.hunks[0].lines[0].text, "feature/footer");
}

// ---- M9: acting from the graph and the sidebar ----

use crate::services::rewrite::commits;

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
    let problem = |n: &str| names::problem(&f.ctx(), n, None);
    assert!(problem("fresh/name").is_none());
    assert!(problem("").is_some());
    assert!(problem("has space").is_some());
    assert!(problem("a..b").is_some());
    assert!(problem("-x").is_some());
    assert!(problem("topic").unwrap().contains("already exists"));
    assert!(problem("TOPIC").unwrap().contains("case"));
    assert!(problem("topic/sub").unwrap().contains("folder"));
    assert!(problem("feature").unwrap().contains("folder"));
    assert!(names::problem(&f.ctx(), "topic", Some("topic")).is_none());
}

/// The Resplit board, the split sheet and a new worktree refuse what New branch refuses.
#[test]
fn branch_names_are_checked_the_same_everywhere() {
    let f = topic_fixture();
    let ctx = f.ctx();
    let start = tip(&f, "topic");
    let base = tip(&f, "main");
    let commits: Vec<String> = ["topic~2", "topic~1", "topic"].iter().map(|c| rev_of(&f, c)).collect();
    std::fs::write(f.work.join("new.txt"), "new\n").unwrap();
    let p = plan_here(&f);
    let (mut planned, _) = reviewed(&p);
    planned.iter_mut().for_each(|c| c.lane = 1);
    for bad in ["TOPIC", "topic/sub", "feature", "a b", "-x", "topic"] {
        let why = names::problem(&ctx, bad, None).unwrap();
        let groups = [group(bad, &[&commits[0]])];
        let board = resplit::preview(&ctx, "topic", "main", &groups).unwrap();
        assert_eq!(board[0].problem.as_ref(), Some(&why));
        let folder = f.root.join("tree");
        assert_eq!(worktrees::add(&ctx, folder.to_str().unwrap(), "main", Some(bad)).unwrap_err(), why);
        // On its own branch in the split sheet; `topic` is the one checked out there.
        if bad != "topic" {
            let lanes = [lane("topic", "current", None), lane(bad, "new", Some("main"))];
            assert_eq!(commit_plan::apply(&ctx, &planned, &lanes, false).unwrap_err(), why);
        }
    }

    // Names that get in each other's way among the new ones.
    let groups = [group("Fresh", &[&commits[0]]), group("fresh", &[&commits[1]]), group("fresh/sub", &[&commits[2]])];
    let board = resplit::preview(&ctx, "topic", "main", &groups).unwrap();
    assert!(board[0].problem.is_none());
    assert!(board[1].problem.as_ref().unwrap().contains("differs only in case"));
    assert!(board[2].problem.as_ref().unwrap().contains("folder"));
    assert_eq!(names::problems(&ctx, &["x", "", "x"])[1..], [Some("Enter a name.".into()), Some("x is used twice.".into())]);
    assert_eq!((tip(&f, "topic"), tip(&f, "main")), (start, base));

    // Suggested names step out of the way.
    assert_eq!(names::free(&ctx, "Topic", &[]), "Topic-2");
    assert_eq!(names::free(&ctx, "feature", &["feature-2".into()]), "feature-3");
    assert_eq!(names::free(&ctx, "own", &[]), "own");
}

#[test]
fn create_rename_and_delete_branches_with_undo() {
    let f = topic_fixture();
    let main = tip(&f, "main");
    commits::create_branch(&f.ctx(), "made", "main", false).unwrap();
    assert_eq!(tip(&f, "made"), main);
    assert_eq!(sh(&f.work, &["branch", "--show-current"]), "topic");
    undo::undo_last(&f.ctx()).unwrap();
    assert!(f.ctx().rev("refs/heads/made").is_none());

    // Switching carries uncommitted changes along.
    std::fs::write(f.work.join("one.txt"), "changed").unwrap();
    commits::create_branch(&f.ctx(), "carry", "topic", true).unwrap();
    assert_eq!(sh(&f.work, &["branch", "--show-current"]), "carry");
    assert_eq!(
        std::fs::read_to_string(f.work.join("one.txt")).unwrap(),
        "changed"
    );
    sh(&f.work, &["checkout", "-q", "--", "one.txt"]);
    sh(&f.work, &["switch", "-q", "topic"]);

    commits::rename_branch(&f.ctx(), "other", "renamed").unwrap();
    assert!(f.ctx().rev("refs/heads/other").is_none());
    undo::undo_last(&f.ctx()).unwrap();
    assert_eq!(tip(&f, "other"), main);

    commits::delete_branch(&f.ctx(), "wip").unwrap_or_else(|e| panic!("{e}"));
    assert!(commits::delete_branch(&f.ctx(), "topic").is_err());
    let wip_gone = f.ctx().rev("refs/heads/wip");
    assert!(wip_gone.is_none());
    undo::undo_last(&f.ctx()).unwrap();
    assert_eq!(log_range(&f, "main..wip"), ["unmerged work"]);
}

#[test]
fn move_a_commit_to_another_branch_and_undo() {
    let f = topic_fixture();
    let before_topic = tip(&f, "topic");
    let before_other = tip(&f, "other");
    let two = tip(&f, "topic~1");

    let ctx = commits::commit_context(&f.ctx(), &two).unwrap();
    assert!(ctx.on_head && !ctx.on_default && !ctx.merge);
    assert!(
        commits::commit_context(&f.ctx(), &tip(&f, "main"))
            .unwrap()
            .on_default
    );
    assert!(commits::move_commit(&f.ctx(), &tip(&f, "main"), "other").is_err());

    commits::move_commit(&f.ctx(), &two, "other").unwrap();
    assert_eq!(log_range(&f, "main..topic"), ["three", "one"]);
    assert_eq!(log_range(&f, "main..other"), ["two"]);
    assert!(!f.work.join("two.txt").exists());
    assert_eq!(sh(&f.work, &["status", "--porcelain"]), "");

    undo::undo_last(&f.ctx()).unwrap();
    assert_eq!(tip(&f, "topic"), before_topic);
    assert_eq!(tip(&f, "other"), before_other);
    assert!(f.work.join("two.txt").exists());
}

#[test]
fn copy_a_commit_in_memory_or_by_cherry_pick() {
    let f = topic_fixture();
    let one = tip(&f, "topic~2");
    // Onto a branch that is not checked out: in memory.
    let s = commits::copy_commit(&f.ctx(), &one, "other", false).unwrap();
    assert_eq!(s.kind, "none");
    assert_eq!(log_range(&f, "main..other"), ["one"]);
    assert!(commits::copy_commit(&f.ctx(), &one, "topic", false).is_err());
    undo::undo_last(&f.ctx()).unwrap();
    assert_eq!(tip(&f, "other"), tip(&f, "main"));

    // Onto the checked-out branch: git cherry-pick, then undoable.
    sh(&f.work, &["switch", "-q", "other"]);
    commits::copy_commit(&f.ctx(), &one, "other", false).unwrap();
    assert_eq!(log_range(&f, "main..other"), ["one"]);
    assert!(crate::services::rewrite::reshape::state(&f.ctx()).unwrap().undo.is_some());
}

#[test]
fn revert_reset_and_check_out_a_commit() {
    let f = topic_fixture();
    let before = tip(&f, "topic");
    let two = tip(&f, "topic~1");

    commits::revert_commit(&f.ctx(), &two).unwrap();
    assert_eq!(log_range(&f, "topic~1..topic"), ["Revert \"two\""]);
    assert!(!f.work.join("two.txt").exists());

    // Reset back to `one`: two commits plus the revert come back as uncommitted changes.
    let one = tip(&f, "topic~3");
    let msg = commits::reset_to(&f.ctx(), &one, "mixed").unwrap();
    assert!(msg.contains("3 commits"), "{msg}");
    assert_eq!(tip(&f, "topic"), one);
    assert!(f.work.join("three.txt").exists());
    assert!(!sh(&f.work, &["status", "--porcelain"]).is_empty());
    undo::undo_last(&f.ctx()).unwrap();
    assert_eq!(sh(&f.work, &["status", "--porcelain"]), "");
    assert_ne!(tip(&f, "topic"), before);
    assert_eq!(tip(&f, "topic~1"), before);

    // Hard: refused with uncommitted changes; on a clean tree it drops the commits, and Undo
    // brings back both the branch and the files.
    let now = tip(&f, "topic");
    std::fs::write(f.work.join("one.txt"), "changed").unwrap();
    assert!(commits::reset_to(&f.ctx(), &one, "hard").is_err());
    sh(&f.work, &["checkout", "--", "one.txt"]);
    commits::reset_to(&f.ctx(), &one, "hard").unwrap();
    assert_eq!(tip(&f, "topic"), one);
    assert!(!f.work.join("three.txt").exists());
    assert_eq!(sh(&f.work, &["status", "--porcelain"]), "");
    undo::undo_last(&f.ctx()).unwrap();
    assert_eq!(tip(&f, "topic"), now);
    assert!(f.work.join("three.txt").exists());

    // Soft: the changes come back staged.
    commits::reset_to(&f.ctx(), &one, "soft").unwrap();
    assert!(sh(&f.work, &["diff", "--cached", "--name-only"]).contains("three.txt"));
    undo::undo_last(&f.ctx()).unwrap();
    assert_eq!(tip(&f, "topic"), now);

    commits::checkout_commit(&f.ctx(), &two).unwrap();
    assert_eq!(sh(&f.work, &["branch", "--show-current"]), "");
    assert_eq!(tip(&f, "HEAD"), two);
}

#[test]
fn uncommitted_changes_are_the_top_graph_row() {
    let f = topic_fixture();
    assert!(graph::load(&f.ctx(), 100).unwrap().rows[0].hash != graph::WORK_TREE);
    std::fs::write(f.work.join("new.txt"), "x").unwrap();
    let g = graph::load(&f.ctx(), 100).unwrap();
    let top = &g.rows[0];
    assert_eq!(top.hash, graph::WORK_TREE);
    assert_eq!(top.parents, [tip(&f, "HEAD")]);
    let head_row = g.rows.iter().find(|r| r.hash == top.parents[0]).unwrap();
    assert_eq!(head_row.col, top.col);
}

// ---- M10: pull, update from main, stash ----

use crate::services::sync;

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

    let d = sync::pull_check(&f.ctx()).unwrap();
    assert_eq!((d.other.as_str(), d.ahead, d.behind), ("origin/main", 0, 1));
    let before = tip(&f, "main");
    assert!(sync::pull(&f.ctx(), "ff").unwrap().contains("1 commit"));
    assert_eq!(tip(&f, "main"), tip(&f, "origin/main"));
    undo::undo_last(&f.ctx()).unwrap();
    assert_eq!(tip(&f, "main"), before);
    sync::pull(&f.ctx(), "ff").unwrap();

    // Diverged: refuses without a choice, then merges or rebases.
    commit(&other, "remote2.txt", "remote two");
    sh(&other, &["push", "-q", "origin", "main"]);
    commit(&f.work, "local.txt", "local work");
    let d = sync::pull_check(&f.ctx()).unwrap();
    assert_eq!((d.ahead, d.behind), (1, 1));
    assert!(d.conflicts.is_empty());
    assert!(sync::pull(&f.ctx(), "ff").is_err());
    let before = tip(&f, "main");
    sync::pull(&f.ctx(), "merge").unwrap();
    assert_eq!(
        sh(&f.work, &["rev-list", "--count", "--merges", "-1", "main"]),
        "1"
    );
    undo::undo_last(&f.ctx()).unwrap();
    assert_eq!(tip(&f, "main"), before);
    sync::pull(&f.ctx(), "rebase").unwrap();
    assert_eq!(log_range(&f, "origin/main..main"), ["local work"]);
}

#[test]
fn update_a_branch_from_main_and_see_conflicts_first() {
    let f = topic_fixture();
    sh(&f.work, &["switch", "-q", "main"]);
    commit(&f.work, "one.txt", "main changed one");
    commit(&f.work, "main-only.txt", "main only");
    sh(&f.work, &["switch", "-q", "topic"]);

    let d = sync::update_check(&f.ctx(), "main").unwrap();
    assert_eq!((d.ahead, d.behind), (3, 2));
    assert_eq!(d.conflicts, ["one.txt"]);

    // Without the conflicting file it merges cleanly.
    sh(&f.work, &["switch", "-q", "main"]);
    sh(&f.work, &["reset", "-q", "--hard", "main~2"]);
    commit(&f.work, "main-only.txt", "main only");
    sh(&f.work, &["switch", "-q", "topic"]);
    assert!(
        sync::update_check(&f.ctx(), "main")
            .unwrap()
            .conflicts
            .is_empty()
    );
    sync::update_from(&f.ctx(), "main", "merge").unwrap();
    assert!(f.work.join("main-only.txt").exists());
    assert_eq!(log_range(&f, "-1"), ["Merge main into topic"]);
    undo::undo_last(&f.ctx()).unwrap();
    sync::update_from(&f.ctx(), "main", "rebase").unwrap();
    assert_eq!(log_range(&f, "main..topic"), ["three", "two", "one"]);
    assert!(
        sync::update_from(&f.ctx(), "main", "rebase")
            .unwrap()
            .contains("already")
    );
}

#[test]
fn stash_save_apply_pop_drop_and_restore() {
    let f = topic_fixture();
    assert!(sync::stash_save(&f.ctx(), "nothing", false).is_err());
    std::fs::write(f.work.join("one.txt"), "edited").unwrap();
    std::fs::write(f.work.join("loose.txt"), "untracked").unwrap();
    let s = sync::stash_save(&f.ctx(), "half done", true).unwrap();
    assert_eq!(s.message, "half done");
    assert_eq!(s.branch.as_deref(), Some("topic"));
    assert!(!f.work.join("loose.txt").exists());
    assert_eq!(sh(&f.work, &["status", "--porcelain"]), "");

    sync::stash_apply(&f.ctx(), &s.hash, false).unwrap();
    assert_eq!(
        std::fs::read_to_string(f.work.join("one.txt")).unwrap(),
        "edited"
    );
    assert_eq!(sync::stash_list(&f.ctx()).unwrap().len(), 1);
    sh(&f.work, &["checkout", "-q", "--", "one.txt"]);
    std::fs::remove_file(f.work.join("loose.txt")).unwrap();

    let dropped = sync::stash_drop(&f.ctx(), &s.hash).unwrap();
    assert!(sync::stash_list(&f.ctx()).unwrap().is_empty());
    sync::stash_restore(
        &f.ctx(),
        &dropped.hash,
        &dropped.message,
        dropped.branch.as_deref(),
    )
    .unwrap();
    let back = sync::stash_list(&f.ctx()).unwrap();
    assert_eq!(
        (back[0].message.as_str(), back[0].branch.as_deref()),
        ("half done", Some("topic"))
    );

    sync::stash_apply(&f.ctx(), &back[0].hash, true).unwrap();
    assert!(sync::stash_list(&f.ctx()).unwrap().is_empty());
    assert!(f.work.join("loose.txt").exists());
}

// ---- M11: new repository, clone, publish ----

use crate::services::repositories::hub;

#[test]
fn create_a_new_repository_with_a_first_commit() {
    let f = fixture();
    let made = hub::create_repo(&f.ctx(), &hub::NewRepo {
        parent: &f.root,
        name: "fresh",
        gitignore: Some("target/\n"),
        readme: true,
        identity: Some(("Demo", "demo@example.invalid", "demo-login", "")),
    })
    .unwrap();
    assert_eq!(sh(&made, &["branch", "--show-current"]), "main");
    assert_eq!(log_range_in(&made, "-1"), ["Initial commit"]);
    assert_eq!(sh(&made, &["ls-files"]), ".gitignore\nREADME.md");
    assert_eq!(sh(&made, &["config", "user.email"]), "demo@example.invalid");
    assert_eq!(
        sh(&made, &["config", &forge::auth::credential_key("github.com")]),
        "demo-login"
    );
    // Taken folder names are refused; an empty repo still gets its first commit.
    let err = hub::create_repo(&f.ctx(), &hub::NewRepo {
        parent: &f.root,
        name: "fresh",
        gitignore: None,
        readme: false,
        identity: None,
    })
    .unwrap_err();
    assert!(err.contains("not empty"), "{err}");
    let empty = hub::create_repo(&f.ctx(), &hub::NewRepo {
        parent: &f.root,
        name: "empty",
        gitignore: None,
        readme: false,
        identity: Some(("Demo", "demo@example.invalid", "", "")),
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
    let cloned = hub::clone(&f.ctx(), &f.root, &url, "", None, &Default::default(), &mut |p| seen.push(p)).unwrap();
    assert!(cloned.ends_with("origin"));
    assert_eq!(sh(&cloned, &["rev-parse", "HEAD"]), tip(&f, "origin/main"));
    assert!(
        seen.iter().any(|p| p.phase == "Receiving objects"),
        "{seen:?}"
    );
    assert!(hub::clone(&f.ctx(), &f.root, &url, "origin", None, &Default::default(), &mut |_| {}).is_err());

    // Publishing: the remote part, against a new local bare repository.
    let made = hub::create_repo(&f.ctx(), &hub::NewRepo {
        parent: &f.root,
        name: "to-publish",
        gitignore: None,
        readme: true,
        identity: Some(("Demo", "demo@example.invalid", "", "")),
    })
    .unwrap();
    let bare = f.root.join("published.git");
    sh(&f.root, &["init", "-q", "--bare", bare.to_str().unwrap()]);
    hub::connect_and_push(&RepoCtx::open(&made), &forge::Host::github_com(), "demo-login", bare.to_str().unwrap(), "main").unwrap();
    assert_eq!(
        sh(&made, &["rev-parse", "--abbrev-ref", "main@{upstream}"]),
        "origin/main"
    );
    assert_eq!(
        sh(&made, &["config", &forge::auth::credential_key("github.com")]),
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
        &f.ctx(),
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
        undo::last_label(&f.ctx()).as_deref(),
        Some("Resplit mixed into search, footer, underline and merge into main")
    );
    undo::undo_last(&f.ctx()).unwrap();
    assert_eq!(rev_of(&f, "main"), main_tip);
    assert!(f.ctx().rev("refs/heads/search").is_none());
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
        &f.ctx(),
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
    assert!(f.ctx().rev("refs/heads/footer").is_some());
    assert_eq!(rev_of(&f, "HEAD"), rev_of(&f, "mixed"));
    undo::undo_last(&f.ctx()).unwrap();
    assert_eq!(rev_of(&f, "main"), main_now);
    assert!(f.ctx().rev("refs/heads/underline").is_none());

    // The branch being resplit cannot be the target.
    let err = resplit::create(
        &f.ctx(),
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
        commit_plan::message_for_staged(&f.ctx()).is_err(),
        "nothing staged yet"
    );
    sh(&f.work, &["add", "src/search.ts"]);
    let s = commit_plan::message_for_staged(&f.ctx()).unwrap();
    assert_eq!(
        s.summary,
        "Add highlightMatch and update search in search.ts"
    );
    // What changed inside `search` is worth a description even though the summary names it.
    assert_eq!(
        s.description,
        "- src/search.ts: search calls q.trim()\n- src/search.ts: highlightMatch (new)"
    );
    write(
        &f,
        "src/box.ts",
        "import { highlightMatch } from './search';\nexport const box = highlightMatch('x');\n",
    );
    sh(&f.work, &["add", "src/box.ts"]);
    sh(&f.work, &["mv", "gone.txt", "kept.txt"]);
    let s = commit_plan::message_for_staged(&f.ctx()).unwrap();
    assert_eq!(s.summary, "Update kept, box and 1 more (3 files)");
    assert_eq!(
        s.description,
        "- kept.txt: renamed from gone.txt\n- src/box.ts: new file with box\n- src/search.ts: search calls q.trim()\n- src/search.ts: highlightMatch (new)"
    );
}

/// One set of changes and the message it gets.
struct Told {
    name: &'static str,
    before: &'static [(&'static str, &'static str)],
    after: &'static [(&'static str, &'static str)],
    removed: &'static [&'static str],
    summary: &'static str,
    description: &'static str,
}

/// Suggest, Commit with an empty summary and the split sheet are one writer (`messages.rs`).
#[test]
fn every_button_writes_the_same_message() {
    const TWO: &str = "export function one() {\n  return 1;\n}\n\nexport function two() {\n  return 2;\n}\n";
    let cases = [
        Told {
            name: "a dependency",
            before: &[("package.json", "{\n  \"dependencies\": {\n    \"vue\": \"^3.5.13\"\n  }\n}\n"), ("pnpm-lock.yaml", "vue: 3.5.13\n")],
            after: &[("package.json", "{\n  \"dependencies\": {\n    \"vue\": \"^3.6.0\"\n  }\n}\n"), ("pnpm-lock.yaml", "vue: 3.6.0\n")],
            removed: &[],
            summary: "Update vue to 3.6.0",
            description: "- package.json: dependencies.vue ^3.5.13 → ^3.6.0\n- pnpm-lock.yaml: lock file",
        },
        Told {
            name: "formatting",
            before: &[("a.ts", "export function f(a:number) {\n  return a+1;\n}\n")],
            after: &[("a.ts", "export function f(a: number) {\n  return a + 1;\n}\n")],
            removed: &[],
            summary: "Format a.ts",
            description: "",
        },
        Told {
            name: "a moved function",
            before: &[("a.ts", TWO), ("b.ts", "export const three = 3;\n")],
            after: &[("a.ts", "export function one() {\n  return 1;\n}\n"), ("b.ts", "export const three = 3;\n\nexport function two() {\n  return 2;\n}\n")],
            removed: &[],
            summary: "Move two to b.ts",
            description: "- a.ts: two (removed)\n- b.ts: two (new)",
        },
        Told {
            name: "a new function and its use",
            before: &[("search.ts", "export const query = 1;\n"), ("box.ts", "export function box() {\n  return 1;\n}\n")],
            after: &[("search.ts", "export const query = 1;\n\nexport function mark(s: string) {\n  return s;\n}\n"), ("box.ts", "import { mark } from './search';\nexport function box() {\n  return mark('x');\n}\n")],
            removed: &[],
            summary: "Add mark and use it in box",
            description: "- box.ts: box calls mark('x')\n- search.ts: mark (new)",
        },
        Told {
            name: "the same with a file that has nothing to do with it",
            before: &[("search.ts", "export const query = 1;\n"), ("box.ts", "export function box() {\n  return 1;\n}\n"), ("foot.ts", "export function foot() {\n  return 1;\n}\n")],
            after: &[("search.ts", "export const query = 1;\n\nexport function mark(s: string) {\n  return s;\n}\n"), ("box.ts", "import { mark } from './search';\nexport function box() {\n  return mark('x');\n}\n"), ("foot.ts", "export function foot() {\n  return 7;\n}\n")],
            removed: &[],
            summary: "Add mark to search.ts, update box and foot",
            description: "- box.ts: box calls mark('x')\n- foot.ts: foot 1 → 7\n- search.ts: mark (new)",
        },
        Told {
            name: "a renamed file",
            before: &[("src/old.ts", TWO)],
            after: &[("src/new.ts", TWO)],
            removed: &["src/old.ts"],
            summary: "Rename old.ts to new.ts",
            description: "- src/new.ts: renamed from src/old.ts",
        },
        Told {
            name: "a renamed file with a change, and who imports it",
            before: &[("src/old.ts", TWO), ("src/box.ts", "import { one } from './old';\nexport const box = one();\n")],
            after: &[("src/new.ts", "export function one() {\n  return 1;\n}\n\nexport function two() {\n  return 22;\n}\n"), ("src/box.ts", "import { one } from './new';\nexport const box = one();\n")],
            removed: &["src/old.ts"],
            summary: "Rename old.ts to new.ts, update box",
            description: "- src/box.ts: imports only\n- src/new.ts: renamed from src/old.ts\n- src/new.ts: two 2 → 22",
        },
        Told {
            name: "two functions of one file",
            before: &[("game/player.gd", "extends Node\nvar health = 10\n\nfunc take_damage(n):\n\thealth -= n\n")],
            after: &[("game/player.gd", "extends Node\nvar health = 10\n\nfunc take_damage(n):\n\thealth -= n\n\tif health <= 0:\n\t\tqueue_free()\n\nfunc heal(n):\n\thealth += n\n")],
            removed: &[],
            summary: "Add heal and update take_damage in player.gd",
            description: "- game/player.gd: take_damage calls queue_free() if health <= 0\n- game/player.gd: heal (new)",
        },
        Told {
            name: "a new file",
            before: &[],
            after: &[("notes.txt", "hello\n")],
            removed: &[],
            summary: "Add notes.txt",
            description: "",
        },
        Told {
            name: "different things",
            before: &[("a.ts", TWO), ("b.ts", TWO)],
            after: &[("a.ts", "export function one() {\n  return 11;\n}\n\nexport function two() {\n  return 2;\n}\n"), ("b.ts", "export function one() {\n  return 1;\n}\n")],
            removed: &[],
            summary: "Update a.ts and b.ts",
            description: "- a.ts: one 1 → 11\n- b.ts: two (removed)",
        },
    ];
    for c in cases {
        let f = plain_repo();
        identity(&f);
        for (path, text) in c.before {
            write(&f, path, text);
        }
        sh(&f.work, &["add", "."]);
        sh(&f.work, &["commit", "-q", "--allow-empty", "-m", "before"]);
        for path in c.removed {
            std::fs::remove_file(f.work.join(path)).unwrap();
        }
        for (path, text) in c.after {
            write(&f, path, text);
        }
        // Nothing staged: the split sheet reads all changes, new files included.
        let whole = |f: &Fixture| {
            let p = plan_with(f, Options { no_branching: true, ..Default::default() });
            let ids: Vec<String> = p.units.iter().map(|u| u.id.clone()).collect();
            commit_plan::message_for(&f.ctx(), &ids).unwrap()
        };
        let sheet = whole(&f);
        assert_eq!((sheet.summary.as_str(), sheet.description.as_str()), (c.summary, c.description), "{}", c.name);
        sh(&f.work, &["add", "-A"]);
        assert_eq!(whole(&f), sheet, "{}: staged, in the sheet", c.name);
        assert_eq!(commit_plan::message_for_staged(&f.ctx()).unwrap(), sheet, "{}: Suggest", c.name);
        let p = plan_with(&f, Options { one_commit: true, no_branching: true, ..Default::default() });
        let commit = (p.commits[0].summary.as_str(), p.commits[0].description.as_str());
        assert_eq!(commit, (c.summary, c.description), "{}: Commit", c.name);
    }
}

/// An empty summary is written, and a typed description stays below it.
#[test]
fn a_commit_without_a_summary_gets_one() {
    let f = plain_repo();
    identity(&f);
    write(&f, "a.ts", "export function f(a:number) {\n  return a+1;\n}\n");
    write(&f, "b.ts", "export const b = 1;\n");
    sh(&f.work, &["add", "."]);
    sh(&f.work, &["commit", "-q", "-m", "base"]);
    write(&f, "a.ts", "export function f(a: number) {\n  return a + 1;\n}\n");
    write(&f, "b.ts", "export  const b = 1;\n");
    let typed = |message: &str| {
        let p = plan_with(&f, Options { message: message.into(), one_commit: true, no_branching: true, ..Default::default() });
        (p.commits[0].summary.clone(), p.commits[0].description.clone())
    };
    sh(&f.work, &["add", "a.ts"]);
    let pair = |a: &str, b: &str| (a.to_string(), b.to_string());
    assert_eq!(typed(""), pair("Format a.ts", ""));
    assert_eq!(typed("\n\n- one reason\n- another"), pair("Format a.ts", "- one reason\n- another"));
    assert_eq!(typed("Mine\n\nBecause."), pair("Mine", "Because."));
    sh(&f.work, &["reset", "-q"]);

    // Confirm in the split sheet, with the summaries cleared.
    let p = plan_with(&f, Options { no_branching: true, ..Default::default() });
    let of = |path: &str| p.units.iter().filter(|u| u.path == path).map(|u| u.id.clone()).collect::<Vec<_>>();
    let commits = [
        PlannedCommit { message: String::new(), units: of("a.ts"), ..Default::default() },
        PlannedCommit { message: "\n\nWhy it matters.".into(), units: of("b.ts"), ..Default::default() },
    ];
    commit_plan::apply(&f.ctx(), &commits, &here(), false).unwrap();
    assert_eq!(sh(&f.work, &["log", "-1", "--format=%B", "HEAD~1"]).trim(), "Format a.ts");
    assert_eq!(sh(&f.work, &["log", "-1", "--format=%B"]).trim(), "Format b.ts\n\nWhy it matters.");
}

/// Files without text are renamed when they are identical, and only then.
#[test]
fn a_renamed_picture_is_told() {
    let f = plain_repo();
    identity(&f);
    let bytes = |n: u8| -> Vec<u8> { [0u8, 159, 146, 150, n].repeat(40) };
    std::fs::write(f.work.join("a.png"), bytes(1)).unwrap();
    sh(&f.work, &["add", "."]);
    sh(&f.work, &["commit", "-q", "-m", "picture"]);
    std::fs::rename(f.work.join("a.png"), f.work.join("b.png")).unwrap();
    sh(&f.work, &["add", "-A"]);
    assert_eq!(commit_plan::message_for_staged(&f.ctx()).unwrap().summary, "Rename a.png to b.png");
    std::fs::write(f.work.join("b.png"), bytes(2)).unwrap();
    sh(&f.work, &["add", "-A"]);
    assert_eq!(commit_plan::message_for_staged(&f.ctx()).unwrap().summary, "Update a.png and b.png");
}

// ---- M14: queue, drip-feed pushes, spread dates ----

use crate::services::queue::{self, Queue};
use crate::services::rewrite::redate;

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
    let (queue, ctx) = (Queue::new(Db::app(&dir), Contexts::default()), f.ctx());
    let src = queue::drip_source(&ctx, "timed").unwrap();
    assert_eq!(src.remote, "origin");
    assert_eq!(src.commits.len(), 3);
    let t = now();
    let items = queue.add_drip(&ctx, "timed", &[t - 10, t + 1000, t + 2000], false).unwrap();
    assert_eq!(
        items[1].label,
        format!("Push 2 of 3 of timed to origin: {} Timed 2", &c2[..7])
    );

    let out = queue.run_due(t);
    assert_eq!(out.len(), 1, "{out:?}");
    assert!(out[0].ok, "{out:?}");
    assert_eq!(origin_rev(&f, "timed").as_deref(), Some(c1.as_str()));
    assert!(
        queue.run_due(t + 10).is_empty(),
        "the next step is not due yet"
    );

    queue.run_due(t + 1000);
    assert_eq!(origin_rev(&f, "timed").as_deref(), Some(c2.as_str()));

    // A new local commit: the last step refuses and stays queued with the reason.
    write(&f, "t4.txt", "4\n");
    sh(&f.work, &["add", "."]);
    sh(&f.work, &["commit", "-q", "-m", "Timed 4"]);
    let out = queue.run_due(t + 2000);
    assert!(!out[0].ok);
    assert!(
        out[0]
            .message
            .contains("timed has changed since this was scheduled"),
        "{}",
        out[0].message
    );
    assert_eq!(origin_rev(&f, "timed").as_deref(), Some(c2.as_str()));
    let list = queue.list().unwrap();
    let failed = list
        .iter()
        .find(|i| i.state == queue::State::Failed)
        .unwrap();
    assert_eq!(failed.step, Some(3));

    // Cancel it; a whole-branch push sends the rest and sets the upstream.
    queue.cancel(&failed.id, true).unwrap();
    queue.add_push(&ctx, "timed", t).unwrap();
    let out = queue.run_due(now());
    assert!(out[0].ok, "{out:?}");
    assert_eq!(origin_rev(&f, "timed"), Some(rev_of(&f, "timed")));
    assert_eq!(sh(&f.work, &["config", "branch.timed.remote"]), "origin");
    assert!(
        queue.add_push(&ctx, "timed", t)
            .unwrap_err()
            .contains("already has every commit")
    );
    assert!(!queue.has_pending());
}

/// What Later sends: what is staged as one commit on the checked-out branch.
fn queue_staged(queue: &Queue, f: &Fixture, message: &str, due: i64) -> Result<queue::Item, String> {
    let options = Options { message: message.into(), no_branching: true, one_commit: true, ..Default::default() };
    let p = commit_plan::propose(&f.ctx(), &options)?;
    let commit = PlannedCommit { message: message.into(), units: p.commits[0].units.clone(), ..Default::default() };
    queue.add_plan(&f.ctx(), &[commit], &[lane("timed", "current", None)], false, due)
}

#[test]
fn scheduled_commit_uses_what_was_staged_and_refuses_a_moved_branch() {
    let (f, dir, [_, _, c3]) = timed_repo();
    let queue = Queue::new(Db::app(&dir), Contexts::default());
    write(&f, "t1.txt", "staged\n");
    assert!(queue_staged(&queue, &f, "Later", now()).unwrap_err().contains("Nothing is staged"));
    sh(&f.work, &["add", "t1.txt"]);
    let item = queue_staged(&queue, &f, "Commit later\n\nWith a body.", now() - 5).unwrap();
    assert_eq!(item.label, "Commit on timed: Commit later");
    // Edits made after scheduling are not part of it.
    write(&f, "t1.txt", "changed afterwards\n");
    let out = queue.run_due(now());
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
    queue_staged(&queue, &f, "Second", now() - 5).unwrap();
    sh(&f.work, &["commit", "-q", "-m", "Made by hand"]);
    let out = queue.run_due(now());
    assert!(!out[0].ok);
    assert!(
        out[0].message.contains("timed has moved"),
        "{}",
        out[0].message
    );
    let failed = queue.list()
        .unwrap()
        .into_iter()
        .find(|i| i.state == queue::State::Failed)
        .unwrap();
    queue.cancel(&failed.id, false).unwrap();
    assert_eq!(sh(&f.work, &["for-each-ref", "refs/git-manager/queue"]), "");
}

#[test]
fn a_queued_plan_of_unstaged_changes_leaves_newer_work_alone_and_is_undone_in_one_step() {
    let f = helper_user_notes();
    let queue = Queue::new(Db::app(&f.root.join("config")), Contexts::default());
    let base = rev_of(&f, "HEAD");
    let p = plan_here(&f);
    let (mut commits, _) = reviewed(&p);
    let t0 = head_time(&f);
    for (i, c) in commits.iter_mut().enumerate() {
        c.time = Some(t0 + i as i64);
    }
    let item = queue.add_plan(&f.ctx(), &commits, &[lane("main", "current", None)], false, now() - 5).unwrap();
    assert_eq!(item.label, format!("Commit on main: {} and 1 more", p.commits[0].summary));
    assert_eq!(rev_of(&f, "HEAD"), base);
    // Meanwhile something else is staged, and a planned file is edited.
    write(&f, "other.txt", "other\n");
    sh(&f.work, &["add", "other.txt"]);
    write(&f, "notes.txt", "newer notes\n");
    let out = queue.run_due(now());
    assert_eq!((out[0].ok, out[0].message.as_str()), (true, "Created 2 commits on main."), "{out:?}");
    assert_eq!(sh(&f.work, &["rev-list", "--count", &format!("{base}..main")]), "2");
    assert_eq!(sh(&f.work, &["log", "-1", "--format=%at %ct"]), format!("{0} {0}", t0 + 1));
    let status = sh(&f.work, &["status", "--porcelain"]);
    assert_eq!(status.lines().map(str::trim).collect::<Vec<_>>(), ["M notes.txt", "A  other.txt"]);
    undo::undo_last(&f.ctx()).unwrap();
    assert_eq!(rev_of(&f, "HEAD"), base);
    assert_eq!(std::fs::read_to_string(f.work.join("notes.txt")).unwrap(), "newer notes\n");
}

#[test]
fn a_queued_plan_puts_commits_on_branches_unless_their_files_were_edited() {
    let f = helper_user_notes();
    let queue = Queue::new(Db::app(&f.root.join("config")), Contexts::default());
    let base = rev_of(&f, "HEAD");
    let notes = std::fs::read_to_string(f.work.join("notes.txt")).unwrap();
    let p = plan_here(&f);
    let (mut commits, _) = reviewed(&p);
    commits[commit_of(&p, "notes.txt")].lane = 1;
    let lanes = [lane("main", "current", None), lane("notes", "new", Some("main"))];
    let item = queue.add_plan(&f.ctx(), &commits, &lanes, false, now() - 5).unwrap();
    assert!(item.label.starts_with("Commit on main, notes: "), "{}", item.label);
    write(&f, "notes.txt", "edited\n");
    let out = queue.run_due(now());
    assert_eq!(out[0].message, "notes.txt was edited since these commits were planned. Plan them again.");
    assert_eq!(rev_of(&f, "HEAD"), base);
    assert_eq!(sh(&f.work, &["branch", "--list", "notes"]), "");
    // As planned again: Retry works.
    write(&f, "notes.txt", &notes);
    let out = queue.run_now(&item.id).unwrap();
    assert!(out[0].ok, "{out:?}");
    assert!(!f.work.join("notes.txt").exists());
    assert_eq!(sh(&f.work, &["status", "--porcelain"]), "");
    assert_eq!(sh(&f.work, &["show", "notes:notes.txt"]), notes.trim());
    undo::undo_last(&f.ctx()).unwrap();
    assert_eq!(rev_of(&f, "HEAD"), base);
    assert!(f.work.join("notes.txt").exists() && f.work.join("src/app.ts").exists());

    // What cannot be placed is refused when it is queued, not when it is due.
    sh(&f.work, &["branch", "taken"]);
    let lanes = [lane("main", "current", None), lane("taken", "new", Some("main"))];
    let err = queue.add_plan(&f.ctx(), &commits, &lanes, false, now() + 500).unwrap_err();
    assert_eq!(err, "A branch named taken already exists.");
    assert!(!queue.has_pending());
}

#[test]
fn a_commit_queued_before_plans_were_queued_still_runs() {
    let (f, dir, [_, _, c3]) = timed_repo();
    write(&f, "t1.txt", "staged\n");
    sh(&f.work, &["add", "."]);
    let tree = sh(&f.work, &["write-tree"]);
    std::fs::create_dir_all(&dir).unwrap();
    let old = serde_json::json!({ "items": [{
        "id": "old", "repo": f.work.to_string_lossy(), "label": "Commit on timed: Old", "due": 1, "created": 1,
        "action": { "type": "commit", "branch": "timed", "message": "Old", "tree": tree, "parent": c3 },
        "state": "pending", "message": null, "started": null, "finished": null, "group": null, "step": null, "steps": null
    }]});
    std::fs::write(dir.join("queue.json"), old.to_string()).unwrap();
    let queue = Queue::new(Db::app(&dir), Contexts::default());
    let out = queue.run_due(now());
    assert_eq!((out[0].ok, out[0].message.as_str()), (true, "Created 1 commit on timed."), "{out:?}");
    assert_eq!(sh(&f.work, &["log", "-1", "--format=%s %P"]), format!("Old {c3}"));
    assert_eq!(sh(&f.work, &["status", "--porcelain"]), "");
}

#[test]
fn undo_brings_the_changes_back_when_all_of_them_went_to_two_branches() {
    let f = helper_user_notes();
    let p = plan(&f);
    let (commits, lanes) = reviewed(&p);
    commit_plan::apply(&f.ctx(), &commits, &lanes, false).unwrap();
    assert!(!f.work.join("notes.txt").exists() && !f.work.join("src/app.ts").exists());
    undo::undo_last(&f.ctx()).unwrap();
    assert_eq!(sh(&f.work, &["branch", "--list", &p.lanes[1].branch, &p.lanes[2].branch]), "");
    assert!(f.work.join("notes.txt").exists() && f.work.join("src/app.ts").exists());
}

#[test]
fn spreads_dates_of_unpushed_commits_and_undoes() {
    let (f, _dir, hashes) = timed_repo();
    let trees = || sh(&f.work, &["log", "--format=%T %s", "-3", "timed"]);
    let before_trees = trees();
    let src = redate::load(&f.ctx(), "timed").unwrap();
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
    let msg = redate::apply(&f.ctx(), "timed", &dates).unwrap();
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
    undo::undo_last(&f.ctx()).unwrap();
    assert_eq!(rev_of(&f, "timed"), hashes[2]);

    // Only the last two, out of order: refused.
    let mut late = vec![dates[1].clone(), dates[2].clone()];
    late[1].time = late[0].time - 1;
    assert!(
        redate::apply(&f.ctx(), "timed", &late)
            .unwrap_err()
            .contains("order")
    );
    // Pushed commits are refused.
    sh(&f.work, &["push", "-q", "origin", "timed"]);
    assert!(redate::load(&f.ctx(), "timed").unwrap().commits.is_empty());
    assert!(
        redate::apply(&f.ctx(), "timed", &dates)
            .unwrap_err()
            .contains("pushed")
    );
}

// ---- M16: default branch, naming, commit to new branch, moving commits off a branch ----

use crate::services::branches::branching;

#[test]
fn default_branch_detection_order() {
    let f = fixture();
    let info = branches::list(&f.ctx()).unwrap();
    assert_eq!(
        (info.default_branch.as_deref(), info.default_source.as_str()),
        (Some("main"), "origin/HEAD")
    );
    // A branch chosen in Settings wins and pairs with its own upstream (wip has none).
    branching::install_for(
        &f.ctx(),
        branching::RepoBranching {
            default_branch: "wip".into(),
            ..Default::default()
        },
    );
    let info = branches::list(&f.ctx()).unwrap();
    assert_eq!(
        (info.default_branch.as_deref(), info.default_source.as_str()),
        (Some("wip"), "setting")
    );
    assert_eq!(info.default_remote_branch, None);
    branching::install_for(&f.ctx(), Default::default());
    // Without origin/HEAD: GitHub's default, then init.defaultBranch, then the usual names. A
    // local empty init.defaultBranch hides whatever the machine has configured.
    sh(&f.work, &["remote", "set-head", "origin", "-d"]);
    sh(&f.work, &["config", "init.defaultBranch", ""]);
    branching::remember_github_default(&f.ctx(), "wip");
    let info = branches::list(&f.ctx()).unwrap();
    assert_eq!(
        (info.default_branch.as_deref(), info.default_source.as_str()),
        (Some("wip"), "github")
    );
    branching::remember_github_default(&f.ctx(), "gone-on-github");
    sh(&f.work, &["config", "init.defaultBranch", "feature/footer"]);
    let info = branches::list(&f.ctx()).unwrap();
    assert_eq!(
        (info.default_branch.as_deref(), info.default_source.as_str()),
        (Some("feature/footer"), "init.defaultBranch")
    );
    sh(&f.work, &["config", "init.defaultBranch", ""]);
    let info = branches::list(&f.ctx()).unwrap();
    assert_eq!(
        (info.default_branch.as_deref(), info.default_source.as_str()),
        (Some("main"), "name")
    );
    assert_eq!(info.default_remote_branch.as_deref(), Some("origin/main"));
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

    let source = resplit::load(&f.ctx(), "main", Some(&base)).unwrap();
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
        &f.ctx(),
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
            &f.ctx(),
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
        &f.ctx(),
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

    undo::undo_last(&f.ctx()).unwrap();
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
    let source = resplit::load(&f.ctx(), "testing", Some(&base)).unwrap();
    let groups = [group("feat/search-box", &[&source.commits[0].hash])];
    resplit::create(
        &f.ctx(),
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

fn head_time(f: &Fixture) -> i64 {
    sh(&f.work, &["show", "-s", "--format=%ct", "HEAD"])
        .parse()
        .unwrap()
}

#[test]
fn branch_names_skip_file_counts_and_repeated_words() {
    assert_eq!(
        crate::services::branches::branching::name_words("Update src-tauri/src (4 files)", 4),
        "src-tauri"
    );
    assert_eq!(
        crate::services::branches::branching::name_words("Update vue to 3.5.13", 4),
        "vue-3-5-13"
    );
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
    crate::services::branches::nesting::set_parent(&f.ctx(), "dates", Some("M15")).unwrap();
    f
}

#[test]
fn parents_are_stored_per_branch_and_follow_renames() {
    let f = epic_repo();
    sh(&f.work, &["branch", "sub", "dates"]);
    crate::services::branches::nesting::set_parent(&f.ctx(), "sub", Some("dates")).unwrap();
    // Any depth, but no loops.
    let err = crate::services::branches::nesting::set_parent(&f.ctx(), "M15", Some("sub")).unwrap_err();
    assert!(err.contains("would make a loop"), "{err}");
    sh(&f.work, &["branch", "-m", "dates", "feat/dates"]);
    let info = branches::list(&f.ctx()).unwrap();
    assert_eq!(
        info.parents.get("feat/dates").map(String::as_str),
        Some("M15")
    );
    // The child's own record moved with it; the grandchild still names the old name, which is gone.
    assert!(!info.parents.contains_key("sub"));
    crate::services::branches::nesting::set_parent(&f.ctx(), "sub", Some("feat/dates")).unwrap();
    let info = branches::list(&f.ctx()).unwrap();
    assert_eq!(
        info.parents.get("sub").map(String::as_str),
        Some("feat/dates")
    );
    // The auto brancher picks branches everywhere unless turned off for a branch.
    assert!(info.branch_off.contains(&"main".to_string()));
    crate::services::branches::nesting::set_branch_off(&f.ctx(), "M15", Some(false)).unwrap();
    let info = branches::list(&f.ctx()).unwrap();
    assert!(!info.branch_off.contains(&"M15".to_string()));
    assert!(info.branch_off.contains(&"main".to_string()));
    crate::services::branches::nesting::set_parent(&f.ctx(), "sub", None).unwrap();
    assert!(!branches::list(&f.ctx()).unwrap().parents.contains_key("sub"));
}

#[test]
fn a_child_merged_into_its_parent_counts_as_merged() {
    let f = epic_repo();
    let merged = |f: &Fixture| {
        branches::list(&f.ctx())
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

fn on_branch(f: &Fixture) -> String {
    sh(&f.work, &["branch", "--show-current"])
}

#[test]
fn a_parents_commits_become_child_branches_with_the_same_files() {
    let f = plain_repo();
    identity(&f);
    sh(&f.work, &["checkout", "-q", "-b", "M15"]);
    commit(&f.work, "a.txt", "story a");
    commit(&f.work, "b.txt", "story b");
    let tree = rev_of(&f, "M15^{tree}");
    let source = resplit::load(&f.ctx(), "M15", Some("main")).unwrap();
    let (a, b) = (
        source.commits[0].hash.clone(),
        source.commits[1].hash.clone(),
    );
    let msg = resplit::create(
        &f.ctx(),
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
    let info = branches::list(&f.ctx()).unwrap();
    assert_eq!(info.parents.get("story-a").map(String::as_str), Some("M15"));
    assert_eq!(info.parents.get("story-b").map(String::as_str), Some("M15"));
    assert!(
        info.branches
            .iter()
            .filter(|b| b.branch.starts_with("story-"))
            .all(|b| b.merged)
    );
}

// ---- M18: one commit button ----

use crate::services::changes::engine::{self as commit_plan, LaneChoice, Options, Plan, PlannedCommit};

fn plan_with(f: &Fixture, opts: Options) -> Plan {
    commit_plan::propose(&f.ctx(), &opts).unwrap()
}

/// A plan that keeps everything on the checked-out branch.
fn plan_here(f: &Fixture) -> Plan {
    plan_with(f, Options { no_branching: true, ..Default::default() })
}

fn plan(f: &Fixture) -> Plan {
    plan_with(f, Options::default())
}

/// The plan as the review sheet would send it back unchanged.
fn reviewed(p: &Plan) -> (Vec<PlannedCommit>, Vec<LaneChoice>) {
    let commits = p
        .commits
        .iter()
        .map(|c| PlannedCommit {
            message: c.summary.clone(),
            units: c.units.clone(),
            lane: c.lane,
            ..Default::default()
        })
        .collect();
    let lanes = p
        .lanes
        .iter()
        .map(|l| LaneChoice {
            branch: l.branch.clone(),
            kind: l.kind.to_string(),
            start: l.start.clone(),
            parent: l.parent.clone(),
        })
        .collect();
    (commits, lanes)
}

fn here() -> Vec<LaneChoice> {
    vec![LaneChoice { kind: "current".into(), ..Default::default() }]
}

fn lane(branch: &str, kind: &str, start: Option<&str>) -> LaneChoice {
    LaneChoice { branch: branch.into(), kind: kind.into(), start: start.map(str::to_string), parent: None }
}

/// Each commit as `path symbol` of its blocks, sorted.
fn commit_members(p: &Plan) -> Vec<Vec<String>> {
    p.commits
        .iter()
        .map(|c| {
            let mut m: Vec<String> = c
                .units
                .iter()
                .map(|id| {
                    let u = p.units.iter().find(|u| &u.id == id).unwrap();
                    format!("{} {}", u.path, u.symbol)
                })
                .collect();
            m.sort();
            m
        })
        .collect()
}

fn summaries(p: &Plan) -> Vec<&str> {
    p.commits.iter().map(|c| c.summary.as_str()).collect()
}

fn reason_of<'a>(p: &'a Plan, path: &str, symbol: &str) -> &'a str {
    &p.units.iter().find(|u| u.path == path && u.symbol == symbol).unwrap().reason
}

fn left_out(p: &Plan) -> Vec<String> {
    let placed: Vec<&String> = p.commits.iter().flat_map(|c| &c.units).collect();
    let mut out: Vec<String> = p
        .units
        .iter()
        .filter(|u| !placed.contains(&&u.id))
        .map(|u| format!("{} {}", u.path, u.symbol))
        .collect();
    out.sort();
    out
}

#[test]
fn plan_groups_by_evidence_and_commits_single_lines() {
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
    write(&f, "f.txt", "1\nTWO\n3\n4\n5\n6\n7\n8\n9\n10\n11\n12\n13\nFOURTEEN\n15\n");
    std::fs::remove_file(f.work.join("gone.txt")).unwrap();
    let before_diff = sh(&f.work, &["diff", "HEAD", "--stat"]);

    let p = plan_here(&f);
    assert!(!p.staged && !p.direct);
    assert_eq!(
        commit_members(&p),
        [
            vec!["src/box.ts new file", "src/search.ts highlightMatch", "src/search.ts search"],
            vec!["web/footer.css .footer"],
            vec!["README.md top level"],
        ]
    );
    assert_eq!(
        summaries(&p),
        ["Add highlightMatch and use it in box", "Update .footer in footer.css", "Update README.md"]
    );
    assert_eq!(left_out(&p), ["f.txt top level", "gone.txt deleted file"]);
    assert_eq!(reason_of(&p, "src/box.ts", "new file"), "Uses highlightMatch from search.ts.");
    assert_eq!(reason_of(&p, "src/search.ts", "highlightMatch"), "Adds highlightMatch, used in box.ts.");
    assert_eq!(
        reason_of(&p, "src/search.ts", "search"),
        "No link found; every other change in this file is in this commit."
    );
    assert_eq!(reason_of(&p, "web/footer.css", ".footer"), "Only change in its folder.");
    let hm = p.units.iter().find(|u| u.symbol == "highlightMatch").unwrap();
    // The blank line before the new function goes with it.
    assert_eq!(hm.lines.len(), 4);
    let box_unit = p.units.iter().find(|u| u.path == "src/box.ts").unwrap();
    assert_eq!(box_unit.uses.len(), 1);
    assert_eq!(box_unit.uses[0].by, std::slice::from_ref(&hm.id));

    // Move search out by hand and commit it later with line 2 of f.txt.
    let ftxt = p.units.iter().find(|u| u.path == "f.txt").unwrap();
    let line2: Vec<String> = ftxt
        .lines
        .iter()
        .filter(|l| l.old_no == Some(2) || l.new_no == Some(2))
        .map(|l| l.id.clone())
        .collect();
    assert_eq!(line2.len(), 2);
    assert_eq!(commit_plan::message_for(&f.ctx(), &line2).unwrap().summary, "Update f.txt");
    let search = p.units.iter().find(|u| u.symbol == "search").unwrap();
    let (mut commits, _) = reviewed(&p);
    for c in &mut commits {
        c.units.retain(|u| *u != search.id);
    }
    let mut extra = line2.clone();
    extra.push(search.id.clone());
    commits.push(PlannedCommit { message: "Trim queries".into(), units: extra, ..Default::default() });
    let msg = commit_plan::apply(&f.ctx(), &commits, &here(), true).unwrap();
    assert_eq!(msg, "Created 4 commits. 2 changes left uncommitted.");
    assert_eq!(
        sh(&f.work, &["log", "--reverse", "--format=%s", &format!("{base}..HEAD")]),
        "Add highlightMatch and use it in box\nUpdate .footer in footer.css\nUpdate README.md\nTrim queries"
    );
    assert_eq!(
        sh(&f.work, &["show", "HEAD~3:src/search.ts"]),
        "export function search(q: string) {\n  return q;\n}\n\nexport function highlightMatch(s: string) {\n  return `<b>${s}</b>`;\n}"
    );
    assert_eq!(sh(&f.work, &["show", "HEAD:src/search.ts"]), SEARCH_V2.trim_end());
    let committed_f = sh(&f.work, &["show", "HEAD:f.txt"]);
    assert_eq!(committed_f.lines().nth(1), Some("TWO"));
    assert_eq!(committed_f.lines().nth(13), Some("14"));
    let status = sh(&f.work, &["status", "--porcelain"]);
    assert!(status.contains("M f.txt") && status.contains("D gone.txt"), "{status}");
    assert_eq!(sh(&f.work, &["diff", "--cached", "--name-only"]), "");
    // A stale plan is refused.
    assert!(commit_plan::apply(&f.ctx(), &commits, &here(), true).unwrap_err().contains("changed since"));
    undo::undo_last(&f.ctx()).unwrap();
    assert_eq!(rev_of(&f, "HEAD"), base);
    assert_eq!(sh(&f.work, &["diff", "HEAD", "--stat"]), before_diff);
}

#[test]
fn plan_evidence_renames_moves_formatting_comments_and_lock_files() {
    let f = plain_repo();
    identity(&f);
    let files: &[(&str, &str)] = &[
        ("src/api.ts", "export function fetchRepo(id: string) {\n  return id;\n}\n"),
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
        ("src/fmt.ts", "export function f(a:number,b:number) {\n  return a+b;\n}\n"),
        ("src/notes.ts", "export const x = 1;\n"),
        (
            "src/old.ts",
            "export function slugify(s: string) {\n  const lower = s.toLowerCase();\n  const dashed = lower.replace(/ +/g, '-');\n  return dashed.trim();\n}\n",
        ),
        ("package.json", "{\n  \"name\": \"demo\",\n  \"dependencies\": {\n    \"vue\": \"^3.5.12\"\n  }\n}\n"),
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
    write(&f, "src/fmt.ts", "export function f(a: number, b: number) {\n  return a + b;\n}\n");
    write(&f, "src/notes.ts", "// explains x\nexport const x = 1;\n");
    std::fs::remove_file(f.work.join("src/old.ts")).unwrap();
    write(&f, "src/text.ts", files[6].1);
    write(&f, "package.json", &files[7].1.replace("3.5.12", "3.5.13"));
    write(&f, "pnpm-lock.yaml", &files[8].1.replace("3.5.12", "3.5.13"));

    let p = plan_here(&f);
    assert_eq!(
        summaries(&p),
        [
            "Update vue to 3.5.13",
            "Rename fetchRepo to loadRepo (3 files)",
            "Rename old.ts to text.ts",
            "Update other in util.ts",
            "Format fmt.ts",
            "Update comments in notes.ts",
        ]
    );
    assert_eq!(
        commit_members(&p)[1],
        ["src/api.ts loadRepo", "src/app.ts imports", "src/app.ts start", "src/list.ts imports", "src/list.ts list"]
    );
    assert_eq!(
        reason_of(&p, "src/util.ts", "other"),
        "Uses loadRepo (api.ts) and slugify (text.ts), which are committed before it."
    );
    assert_eq!(reason_of(&p, "src/text.ts", "new file"), "Moved from old.ts.");
    assert_eq!(reason_of(&p, "src/fmt.ts", "f"), "Formatting only.");
    assert_eq!(
        reason_of(&p, "pnpm-lock.yaml", "whole file"),
        "Manifest and lock file change together."
    );
}

#[test]
fn names_in_strings_comments_and_private_scripts_link_nothing() {
    let f = plain_repo();
    identity(&f);
    sh(&f.work, &["checkout", "-q", "-b", "work"]);
    write(&f, "src/search.ts", SEARCH_V1);
    sh(&f.work, &["add", "."]);
    sh(&f.work, &["commit", "-q", "-m", "search"]);
    write(&f, "src/search.ts", SEARCH_V2);
    // Mentions highlightMatch only in a string and a comment.
    write(
        &f,
        "src/help.ts",
        "// see highlightMatch\nexport const help = 'call highlightMatch to mark text';\n",
    );
    // A script's private load is not the view's load.
    write(&f, "scripts/shots.mjs", "import { rmSync } from 'node:fs';\nfunction load(page) {\n  rmSync(page);\n}\nload('x');\n");
    write(&f, "src/view.ts", "import { load } from './data';\nexport function show() {\n  return load();\n}\n");
    let p = plan_here(&f);
    for path in ["src/help.ts", "src/view.ts"] {
        let u = p.units.iter().find(|u| u.path == path).unwrap();
        assert!(u.uses.is_empty(), "{path}: {:?}", u.uses);
    }
    // For existing commits too: two commits that do not build on each other.
    sh(&f.work, &["add", "scripts"]);
    sh(&f.work, &["commit", "-q", "-m", "Add a screenshot script"]);
    let a = rev_of(&f, "HEAD");
    sh(&f.work, &["add", "src/view.ts"]);
    sh(&f.work, &["commit", "-q", "-m", "Show the loaded data"]);
    let b = rev_of(&f, "HEAD");
    assert_eq!(commit_plan::suggest_branches(&f.ctx(), &[a, b]).unwrap().len(), 2);
}

/// A repository with `before` committed on a branch and `after` written over it, uncommitted; an
/// empty text deletes the file.
fn changed(before: &[(&str, &str)], after: &[(&str, &str)]) -> Fixture {
    let f = plain_repo();
    identity(&f);
    sh(&f.work, &["checkout", "-q", "-b", "work"]);
    for (p, t) in before {
        write(&f, p, t);
    }
    sh(&f.work, &["add", "."]);
    sh(&f.work, &["commit", "-q", "-m", "before"]);
    for (p, t) in after {
        if t.is_empty() {
            std::fs::remove_file(f.work.join(p)).unwrap();
        } else {
            write(&f, p, t);
        }
    }
    f
}

#[test]
fn a_definition_goes_with_the_uses_that_are_removed_or_new() {
    // `old` is removed with its use; `load` changes and gets a new use.
    let f = changed(
        &[
            ("src/api.ts", "export function old() {\n  return 1;\n}\n\nexport function load() {\n  return 1;\n}\n"),
            ("src/view/a.ts", "import { old } from '../api';\nexport function a() {\n  return [old()];\n}\n"),
            ("src/page/b.ts", "import { load } from '../api';\nexport function b() {\n  return [];\n}\nload();\n"),
        ],
        &[
            ("src/api.ts", "export function load() {\n  return 2;\n}\n"),
            ("src/view/a.ts", "export function a() {\n  return [];\n}\n"),
            ("src/page/b.ts", "import { load } from '../api';\nexport function b() {\n  return [load()];\n}\nload();\n"),
        ],
    );
    let p = plan_here(&f);
    assert_eq!(
        commit_members(&p),
        [
            vec!["src/api.ts old", "src/view/a.ts a", "src/view/a.ts imports"],
            vec!["src/api.ts load", "src/page/b.ts b"],
        ]
    );
    assert_eq!(reason_of(&p, "src/api.ts", "old"), "Removes old, no longer used in a.ts.");
    assert_eq!(reason_of(&p, "src/page/b.ts", "b"), "Uses load, which changes in api.ts.");
}

#[test]
fn local_names_and_names_imported_from_elsewhere_link_nothing() {
    let f = changed(
        &[
            ("src/tip.ts", "export const wait = 1;\n"),
            ("src/line/code.ts", "export function code() {\n  return 1;\n}\n"),
            ("src/other/list.ts", "export const list = 1;\n"),
            ("src/view/view.ts", "import { show } from './show';\nexport function view() {\n  return 1;\n}\nshow();\n"),
        ],
        &[
            ("src/tip.ts", "export const wait = 1;\nexport function text() {\n  return 2;\n}\n"),
            // `text` is a parameter here.
            ("src/line/code.ts", "export function code(text: string) {\n  return text.trim();\n}\n"),
            ("src/other/list.ts", "export const list = 1;\nexport function draw() {\n  return 2;\n}\n"),
            // This `draw` comes from a package.
            (
                "src/view/view.ts",
                "import { draw } from 'canvas';\nimport { show } from './show';\nexport function view() {\n  return draw();\n}\nshow();\n",
            ),
        ],
    );
    let p = plan_here(&f);
    assert!(p.units.iter().all(|u| u.uses.is_empty()), "{:?}", p.units);
    let files: Vec<std::collections::HashSet<String>> = commit_members(&p)
        .iter()
        .map(|c| c.iter().map(|u| u.split(' ').next().unwrap().to_string()).collect())
        .collect();
    assert_eq!(files.len(), 4, "{files:?}");
    assert!(files.iter().all(|c| c.len() == 1), "{files:?}");
}

#[test]
fn styles_go_with_their_markup_and_texts_with_the_code_that_reads_them() {
    let f = changed(
        &[
            ("src/Row.vue", "<template>\n  <p>a</p>\n</template>\n\n<style scoped>\n.other-row {\n  color: red;\n}\n</style>\n"),
            ("src/locales/review.json", "{\n  \"title\": \"Review\"\n}\n"),
            ("src/dialogs/sheet.ts", "export function heading(t: (k: string) => string) {\n  return '';\n}\n"),
        ],
        &[
            (
                "src/Row.vue",
                "<template>\n  <p class=\"wide-row\">a</p>\n</template>\n\n<style scoped>\n.other-row {\n  color: red;\n}\n.wide-row {\n  width: 100%;\n}\n</style>\n",
            ),
            ("src/locales/review.json", "{\n  \"title\": \"Review\",\n  \"later\": \"Later\"\n}\n"),
            ("src/dialogs/sheet.ts", "export function heading(t: (k: string) => string) {\n  return t('dialogs.review.later');\n}\n"),
        ],
    );
    let p = plan_here(&f);
    let members = commit_members(&p);
    assert_eq!(members.len(), 2, "{members:?}");
    assert_eq!(reason_of(&p, "src/Row.vue", ".wide-row"), "Styles wide-row, used in Row.vue.");
    assert_eq!(reason_of(&p, "src/Row.vue", "template"), "Has the class wide-row, styled in Row.vue.");
    assert_eq!(reason_of(&p, "src/dialogs/sheet.ts", "heading"), "Reads later from review.json.");
}

#[test]
fn a_renamed_file_goes_with_the_imports_that_follow_it() {
    let body = "export function slug(s: string) {\n  const lower = s.toLowerCase();\n  return lower.trim();\n}\n";
    let f = changed(
        &[
            ("src/lib/old.ts", body),
            ("src/view/a.ts", "import { slug } from '../lib/old';\nexport const a = slug('A');\n"),
        ],
        &[
            ("src/lib/old.ts", ""),
            ("src/lib/text.ts", body),
            ("src/view/a.ts", "import { slug } from '../lib/text';\nexport const a = slug('A');\n"),
        ],
    );
    let p = plan_here(&f);
    assert_eq!(
        commit_members(&p),
        [vec!["src/lib/old.ts deleted file", "src/lib/text.ts new file", "src/view/a.ts imports"]]
    );
    assert_eq!(reason_of(&p, "src/view/a.ts", "imports"), "Imports text.ts from its new place.");
}

#[test]
fn a_block_without_links_goes_where_weak_ones_point() {
    let two = |a: &str, b: &str| {
        format!("export function first() {{\n  return {a};\n}}\n\nexport const near = {b};\n\n\n\n\n\n\nexport function last() {{\n  return {a};\n}}\n")
    };
    let f = changed(
        &[
            ("src/both.ts", &two("1", "1")),
            ("src/x/one.ts", "export const one = 1;\n"),
            ("src/y/two.ts", "export const two = 1;\n"),
            ("conf/limits.yaml", "max: 1\n"),
            ("conf/other.yaml", "max: 1\n"),
        ],
        &[],
    );
    // limits.yaml changed with one.ts three times before.
    for n in 2..5 {
        write(&f, "conf/limits.yaml", &format!("max: {n}\n"));
        write(&f, "src/x/one.ts", &format!("export const one = {n};\n"));
        sh(&f.work, &["commit", "-qam", "limits"]);
    }
    write(&f, "src/both.ts", &two("2", "2"));
    write(&f, "src/x/one.ts", "import { first } from '../both';\nexport const one = first();\n");
    write(&f, "src/y/two.ts", "import { last } from '../both';\nexport const two = last();\n");
    write(&f, "conf/limits.yaml", "max: 9\n");
    write(&f, "conf/other.yaml", "max: 9\n");
    let p = plan_here(&f);
    let of = |path: &str, symbol: &str| {
        let id = &p.units.iter().find(|u| u.path == path && u.symbol == symbol).unwrap().id;
        p.commits.iter().position(|c| c.units.contains(id))
    };
    let first = of("src/both.ts", "first");
    assert!(first.is_some() && first != of("src/both.ts", "last"));
    assert_eq!(of("src/both.ts", "near"), first);
    assert_eq!(
        reason_of(&p, "src/both.ts", "near"),
        "No link found; the change nearest to it in this file is in this commit."
    );
    let limits = p.units.iter().find(|u| u.path == "conf/limits.yaml").unwrap();
    assert_eq!(
        limits.reason,
        "No link found; 4 of the last 4 commits that changed this file changed one.ts too."
    );
    assert_eq!(of("conf/limits.yaml", &limits.symbol), of("src/x/one.ts", "one"));
    // Nothing points anywhere for this one.
    assert!(left_out(&p).iter().any(|u| u.starts_with("conf/other.yaml")));
}

#[test]
fn existing_commits_are_grouped_into_branches_by_evidence() {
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
    let a = step(&[("src/util.ts", "export function formatDate(d: Date) {\n  return d.toISOString();\n}\n")], "Add formatDate helper");
    let b = step(&[("notes.txt", "unrelated\n")], "Write notes");
    let c = step(
        &[("src/app.ts", "import { formatDate } from './util';\nconsole.log(formatDate(new Date()));\n")],
        "Show the date in the app",
    );
    let d = step(&[("src/util.ts", "export function formatDate(d: Date) {\n  return d.toLocaleDateString();\n}\n")], "Use local dates");
    let e = step(&[("f.txt", "1\n2\n3\n4\n5\n6\n7\n8\n9\n10\n11\n12\n13\n14\nfifteen\n")], "Tweak the last line");
    let got = commit_plan::suggest_branches(&f.ctx(), &[a.clone(), b, c.clone(), d.clone(), e]).unwrap();
    let names: Vec<(&str, usize)> = got.iter().map(|g| (g.name.as_str(), g.commits.len())).collect();
    assert_eq!(names, [("feat/format-date-helper", 3), ("feat/write-notes", 1), ("feat/tweak-last-line", 1)]);
    assert_eq!(got[0].commits, [a, c, d]);

    // Commits in the wrong order still go together, named after the telling subject.
    let g = plain_repo();
    sh(&g.work, &["checkout", "-q", "-b", "work"]);
    let step = |path: &str, text: &str, msg: &str| {
        write(&g, path, text);
        sh(&g.work, &["add", "."]);
        sh(&g.work, &["commit", "-q", "-m", msg]);
        rev_of(&g, "HEAD")
    };
    let user = step("src/app.ts", "import { formatDate } from './util';\nconsole.log(formatDate(new Date()));\n", "Update src (2 files)");
    let notes = step("notes.txt", "unrelated\n", "Write notes");
    let helper = step("src/util.ts", "export function formatDate(d: Date) {\n  return d.toISOString();\n}\n", "Add formatDate helper");
    let got = commit_plan::suggest_branches(&RepoCtx::open(&g.work), &[user.clone(), notes, helper.clone()]).unwrap();
    assert_eq!(got.len(), 2, "{got:?}");
    assert_eq!(got[0].commits, [user, helper]);
    assert_eq!(got[0].name, "feat/format-date-helper");
}

#[test]
fn plan_commits_partial_hunks_of_crlf_files() {
    let f = plain_repo();
    identity(&f);
    sh(&f.work, &["config", "core.autocrlf", "true"]);
    write(&f, "a.ts", "export function one() {\r\n  return 1;\r\n}\r\n\r\nexport function two() {\r\n  return 2;\r\n}\r\n");
    sh(&f.work, &["add", "."]);
    sh(&f.work, &["commit", "-q", "-m", "crlf base"]);
    write(&f, "a.ts", "export function one() {\r\n  return 11;\r\n}\r\n\r\nexport function two() {\r\n  return 22;\r\n}\r\n");
    let p = plan_here(&f);
    let units: Vec<&commit_plan::Unit> = p.units.iter().filter(|u| u.path == "a.ts").collect();
    assert_eq!(units.iter().map(|u| u.label.as_str()).collect::<Vec<_>>(), ["one", "two"]);
    let commits = [
        PlannedCommit { message: "one".into(), units: vec![units[0].id.clone()], ..Default::default() },
        PlannedCommit { message: "two".into(), units: vec![units[1].id.clone()], ..Default::default() },
    ];
    commit_plan::apply(&f.ctx(), &commits, &here(), true).unwrap();
    assert!(sh(&f.work, &["show", "HEAD~1:a.ts"]).contains("return 11;\n}\n\nexport function two() {\n  return 2;"));
    assert_eq!(sh(&f.work, &["status", "--porcelain"]), "");
}

#[test]
fn a_vue_component_stays_together_through_its_template() {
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
    let p = plan_here(&f);
    let comp = p.units.iter().filter(|u| u.path == "src/Comp.vue").count();
    assert!(comp > 1);
    assert_eq!(p.commits.len(), 1, "{:?}", commit_members(&p));
    assert_eq!(p.commits[0].units.len(), comp);
    let template = p.units.iter().find(|u| u.symbol == "template").unwrap();
    assert_eq!(template.reason, "Uses shown from Comp.vue.");
}

#[test]
fn one_commit_on_its_branch_needs_no_review_and_takes_the_typed_summary() {
    let f = plain_repo();
    identity(&f);
    sh(&f.work, &["checkout", "-q", "-b", "fresh"]);
    write(&f, "f.txt", "1\nTWO\n3\n4\n5\n6\n7\n8\n9\n10\n11\n12\n13\n14\n15\n");
    let p = plan_with(&f, Options { message: "Shout two\n\nBecause.".into(), ..Default::default() });
    assert!(p.direct, "{:?}", p.lanes);
    assert_eq!(p.commits[0].summary, "Shout two");
    assert_eq!(p.commits[0].description, "Because.");
    assert_eq!(p.lanes[0].reason, "fresh has no work of its own yet, so this is its first story.");
}

#[test]
fn staged_lines_are_planned_alone_and_the_rest_stays() {
    let f = plain_repo();
    identity(&f);
    sh(&f.work, &["checkout", "-q", "-b", "fresh"]);
    write(&f, "f.txt", "1\nTWO\n3\n4\n5\n6\n7\n8\n9\n10\n11\n12\n13\n14\n15\n");
    sh(&f.work, &["add", "f.txt"]);
    write(&f, "f.txt", "1\nTWO\n3\n4\n5\n6\n7\n8\n9\n10\n11\n12\n13\nFOURTEEN\n15\n");
    write(&f, "new.txt", "untracked\n");
    let p = plan(&f);
    assert!(p.staged && p.direct);
    assert_eq!(p.units.iter().map(|u| u.path.as_str()).collect::<Vec<_>>(), ["f.txt"]);
    assert_eq!(p.units[0].lines.len(), 2);
    let (commits, lanes) = reviewed(&p);
    commit_plan::apply(&f.ctx(), &commits, &lanes, true).unwrap();
    assert_eq!(sh(&f.work, &["show", "HEAD:f.txt"]).lines().nth(13), Some("14"));
    let status = sh(&f.work, &["status", "--porcelain"]);
    assert!(status.lines().any(|l| l.trim() == "M f.txt") && status.contains("?? new.txt"), "{status}");
    assert_eq!(sh(&f.work, &["diff", "--cached", "--name-only"]), "");
}

#[test]
fn on_main_unrelated_work_goes_to_a_new_branch_and_it_is_checked_out() {
    let f = plain_repo();
    identity(&f);
    let base = rev_of(&f, "HEAD");
    write(&f, "f.txt", "1\nTWO\n3\n4\n5\n6\n7\n8\n9\n10\n11\n12\n13\n14\n15\n");
    let p = plan_with(&f, Options { message: "Change two".into(), ..Default::default() });
    assert!(!p.direct);
    assert_eq!(p.lanes.len(), 2);
    assert_eq!(
        (p.lanes[1].branch.as_str(), p.lanes[1].kind, p.lanes[1].start.as_deref()),
        ("feat/two", "new", Some("main"))
    );
    assert_eq!(p.commits[0].lane, 1);
    let (commits, lanes) = reviewed(&p);
    let msg = commit_plan::apply(&f.ctx(), &commits, &lanes, false).unwrap();
    assert_eq!(msg, "Created feat/two from main with 1 commit and switched to it.");
    assert_eq!(sh(&f.work, &["branch", "--show-current"]), "feat/two");
    assert_eq!(rev_of(&f, "main"), base);
    assert_eq!(rev_of(&f, "feat/two~1"), base);
    assert_eq!(sh(&f.work, &["status", "--porcelain"]), "");
    // Turned off for main, the same kind of change stays.
    sh(&f.work, &["checkout", "-q", "main"]);
    write(&f, "f.txt", "1\n2\nTHREE\n4\n5\n6\n7\n8\n9\n10\n11\n12\n13\n14\n15\n");
    crate::services::branches::nesting::set_branch_off(&f.ctx(), "main", Some(false)).unwrap();
    assert!(plan(&f).direct);
}

/// The commit holding the block of `path`.
fn commit_of(p: &Plan, path: &str) -> usize {
    let id = &p.units.iter().find(|u| u.path == path).unwrap().id;
    p.commits.iter().position(|c| c.units.contains(id)).unwrap()
}

/// Uncommitted changes for the branch tests: a helper and a user of it, which belong on one
/// branch, and an unrelated note.
fn helper_user_notes() -> Fixture {
    let f = plain_repo();
    identity(&f);
    write(&f, "src/util.ts", "export function formatDate(d: Date) {\n  return d.toISOString();\n}\n");
    write(&f, "src/app.ts", "import { formatDate } from './util';\nconsole.log(formatDate(new Date()));\n");
    write(&f, "notes.txt", "unrelated\n");
    f
}

#[test]
fn plan_puts_independent_commits_on_their_own_branches_and_merges_back() {
    let f = helper_user_notes();
    let base = rev_of(&f, "HEAD");
    let p = plan(&f);
    assert_eq!(
        commit_members(&p),
        [vec!["notes.txt new file"], vec!["src/app.ts new file", "src/util.ts new file"]]
    );
    let kinds: Vec<&str> = p.lanes.iter().map(|l| l.kind).collect();
    assert_eq!(kinds, ["current", "new", "new"]);
    assert_eq!(p.commits.iter().map(|c| c.lane).collect::<Vec<_>>(), [1, 2]);
    let (a, b) = (p.lanes[1].branch.clone(), p.lanes[2].branch.clone());
    assert_eq!(rev_of(&f, "HEAD"), base);

    let (mut commits, lanes) = reviewed(&p);
    let t0 = head_time(&f);
    for (i, c) in commits.iter_mut().enumerate() {
        c.time = Some(t0 - 10 * 3600 + 3600 * (i as i64 + 1));
        c.offset = 60;
    }
    let msg = commit_plan::apply(&f.ctx(), &commits, &lanes, true).unwrap();
    assert_eq!(msg, format!("Created 2 commits on {a}, {b}, and merged them into main."));
    assert_eq!(
        sh(&f.work, &["log", "--first-parent", "--format=%s", &format!("{base}..main")]),
        format!("Merge branch '{b}'\nMerge branch '{a}'")
    );
    let second = t0 - 8 * 3600;
    assert_eq!(sh(&f.work, &["log", "-1", "--format=%at %ct", &b]), format!("{second} {second}"));
    assert!(sh(&f.work, &["log", "-1", "--format=%ai", &b]).ends_with("+0100"));
    assert_eq!(sh(&f.work, &["status", "--porcelain"]), "");
    // One Undo: the changes are uncommitted again and the branches are gone.
    undo::undo_last(&f.ctx()).unwrap();
    assert_eq!(rev_of(&f, "HEAD"), base);
    assert_eq!(sh(&f.work, &["branch", "--list", &a, &b]), "");
    assert!(f.work.join("notes.txt").exists() && f.work.join("src/app.ts").exists());
}

#[test]
fn without_merging_back_other_branches_leave_the_work_tree_in_one_undo_step() {
    let f = helper_user_notes();
    let base = rev_of(&f, "HEAD");
    let p = plan_here(&f);
    let (mut commits, _) = reviewed(&p);
    let notes = commit_of(&p, "notes.txt");
    commits[notes].lane = 1;
    let lanes = vec![lane("main", "current", None), lane("notes", "new", Some("main"))];
    let msg = commit_plan::apply(&f.ctx(), &commits, &lanes, false).unwrap();
    assert_eq!(
        msg,
        "Created 2 commits: 1 on main, 1 on notes. The changes on notes left the work tree; switch to it to see them."
    );
    assert_eq!(sh(&f.work, &["log", "--format=%s", &format!("{base}..notes")]), p.commits[notes].summary);
    assert!(!f.work.join("notes.txt").exists());
    assert_eq!(sh(&f.work, &["status", "--porcelain"]), "");
    undo::undo_last(&f.ctx()).unwrap();
    assert_eq!(rev_of(&f, "HEAD"), base);
    assert_eq!(sh(&f.work, &["branch", "--list", "notes"]), "");
    assert!(f.work.join("notes.txt").exists() && f.work.join("src/app.ts").exists());
    assert_eq!(sh(&f.work, &["diff", "--cached", "--name-only"]), "");
}

#[test]
fn applying_a_plan_refuses_before_changing_anything() {
    let f = helper_user_notes();
    let base = rev_of(&f, "HEAD");
    let p = plan_here(&f);
    sh(&f.work, &["branch", "taken"]);
    let (mut commits, _) = reviewed(&p);
    commits[commit_of(&p, "notes.txt")].lane = 1;
    let lanes = vec![lane("main", "current", None), lane("taken", "new", Some("main"))];
    assert_eq!(
        commit_plan::apply(&f.ctx(), &commits, &lanes, true).unwrap_err(),
        "A branch named taken already exists."
    );
    assert_eq!(rev_of(&f, "HEAD"), base);
    let t0 = head_time(&f);
    let (mut commits, _) = reviewed(&p);
    commits[0].time = Some(t0 + 200);
    commits[1].time = Some(t0 + 100);
    assert_eq!(
        commit_plan::apply(&f.ctx(), &commits, &here(), true).unwrap_err(),
        "The dates must follow the order of the commits."
    );

    // Lines of f.txt that stay uncommitted keep its other lines from leaving for a branch.
    write(&f, "f.txt", "1\nTWO\n3\n4\n5\n6\n7\n8\n9\n10\n11\n12\n13\nFOURTEEN\n15\n");
    let p = plan_here(&f);
    let line2: Vec<String> = p
        .units
        .iter()
        .filter(|u| u.path == "f.txt")
        .flat_map(|u| &u.lines)
        .filter(|l| l.old_no == Some(2) || l.new_no == Some(2))
        .map(|l| l.id.clone())
        .collect();
    let commits = [PlannedCommit { message: "Capitalize two".into(), units: line2, lane: 1, ..Default::default() }];
    let lanes = vec![lane("main", "current", None), lane("caps", "new", Some("main"))];
    assert_eq!(
        commit_plan::apply(&f.ctx(), &commits, &lanes, false).unwrap_err(),
        "f.txt has lines left uncommitted, so the changes going to other branches cannot be taken out of it. Commit those lines too, or keep the commits on main."
    );
    assert_eq!(rev_of(&f, "HEAD"), base);
    // Merged back, the work tree keeps everything.
    let msg = commit_plan::apply(&f.ctx(), &commits, &lanes, true).unwrap();
    assert!(msg.starts_with("Created 1 commit on caps, and merged them into main."), "{msg}");
    assert_eq!(std::fs::read_to_string(f.work.join("f.txt")).unwrap().lines().nth(13), Some("FOURTEEN"));
    assert_eq!(sh(&f.work, &["diff", "--cached", "--name-only"]), "");
}

#[test]
fn on_an_epic_work_goes_to_the_child_it_builds_on_or_a_new_child() {
    let f = epic_repo();
    write(&f, "src/page.ts", "import { formatDate } from './util';\nexport const page = formatDate(new Date());\n");
    let p = plan_with(&f, Options { message: "Show the date on the page".into(), ..Default::default() });
    assert_eq!((p.lanes[1].branch.as_str(), p.lanes[1].kind), ("dates", "existing"));
    assert_eq!(p.commits[0].lane, 1);
    assert!(
        p.lanes[1].reason.starts_with("It builds on dates, an open branch under it (uses formatDate)"),
        "{}",
        p.lanes[1].reason
    );
    let before = rev_of(&f, "M15");
    let (commits, lanes) = reviewed(&p);
    let msg = commit_plan::apply(&f.ctx(), &commits, &lanes, false).unwrap();
    assert_eq!(msg, "Committed 1 commit on dates and switched to it.");
    assert_eq!(on_branch(&f), "dates");
    assert_eq!(rev_of(&f, "M15"), before);
    assert_eq!(sh(&f.work, &["status", "--porcelain"]), "");
    assert!(std::fs::read_to_string(f.work.join("src/page.ts")).unwrap().contains("formatDate(new Date())"));
    // Undo puts the change back as uncommitted work on dates.
    undo::undo_last(&f.ctx()).unwrap();
    assert_eq!(on_branch(&f), "dates");
    assert_eq!(sh(&f.work, &["status", "--porcelain"]), "M src/page.ts");
    sh(&f.work, &["checkout", "-q", "--", "src/page.ts"]);

    // Something unrelated on the epic: a new branch under it.
    sh(&f.work, &["checkout", "-q", "M15"]);
    write(&f, "notes.md", "notes\n");
    let p = plan_with(&f, Options { message: "Add release notes".into(), ..Default::default() });
    let l = &p.lanes[1];
    assert_eq!(
        (l.branch.as_str(), l.kind, l.start.as_deref(), l.parent.as_deref()),
        ("feat/release-notes", "new", Some("M15"), Some("M15"))
    );
    let (commits, lanes) = reviewed(&p);
    commit_plan::apply(&f.ctx(), &commits, &lanes, false).unwrap();
    assert_eq!(on_branch(&f), "feat/release-notes");
    let info = branches::list(&f.ctx()).unwrap();
    assert_eq!(info.parents.get("feat/release-notes").map(String::as_str), Some("M15"));

    // More work on the same notes builds on the branch's own commit: it stays.
    write(&f, "notes.md", "more notes\n");
    let p = plan(&f);
    assert!(p.direct, "{:?}", p.lanes);
    // An unrelated change on that feature starts a branch next to it, unless turned off.
    sh(&f.work, &["checkout", "-q", "--", "notes.md"]);
    write(&f, "src/page.ts", "export const page = 2;\n");
    let p = plan_with(&f, Options { message: "Fix the page constant".into(), ..Default::default() });
    let l = &p.lanes[1];
    assert_eq!((l.kind, l.start.as_deref(), l.parent.as_deref()), ("new", Some("M15"), Some("M15")));
    crate::services::branches::nesting::set_branch_off(&f.ctx(), "feat/release-notes", Some(false)).unwrap();
    assert!(plan(&f).direct);
}

#[test]
fn work_for_a_child_keeps_half_staged_files_where_they_are() {
    let f = epic_repo();
    let dates = rev_of(&f, "dates");
    write(&f, "src/page.ts", "import { formatDate } from './util';\nexport const page = 2;\n");
    sh(&f.work, &["add", "."]);
    write(&f, "src/page.ts", "import { formatDate } from './util';\nexport const page = 3;\n");
    let p = plan(&f);
    assert!(p.staged);
    assert_eq!(p.lanes[1].branch, "dates");
    let (commits, lanes) = reviewed(&p);
    let err = commit_plan::apply(&f.ctx(), &commits, &lanes, false).unwrap_err();
    assert!(err.contains("unstaged changes"), "{err}");
    assert_eq!(on_branch(&f), "M15");
    assert_eq!(rev_of(&f, "dates"), dates);
    assert!(std::fs::read_to_string(f.work.join("src/page.ts")).unwrap().contains("page = 3"));
    assert_eq!(sh(&f.work, &["diff", "--cached", "--name-only"]), "src/page.ts");
}

#[test]
fn a_protected_branch_never_takes_commits_and_new_branches_start_where_the_layout_says() {
    let f = plain_repo();
    identity(&f);
    sh(&f.work, &["checkout", "-q", "-b", "testing"]);
    write(&f, "src/util.ts", "export function formatDate(d: Date) {\n  return d.toISOString();\n}\n");
    sh(&f.work, &["add", "."]);
    sh(&f.work, &["commit", "-q", "-m", "Add formatDate helper"]);
    // Builds on testing's own commit: it starts at testing, which has that commit.
    write(&f, "src/app.ts", "import { formatDate } from './util';\nconsole.log(formatDate(new Date()));\n");
    let opts = Options { protected: true, start_from: Some("main".into()), ..Default::default() };
    let p = plan_with(&f, opts.clone());
    assert_eq!((p.lanes[1].kind, p.lanes[1].start.as_deref()), ("new", Some("testing")));
    std::fs::remove_file(f.work.join("src/app.ts")).unwrap();
    // Unrelated: it starts where the layout starts new branches.
    write(&f, "notes.md", "notes\n");
    let p = plan_with(&f, opts);
    assert_eq!((p.lanes[1].kind, p.lanes[1].start.as_deref()), ("new", Some("main")));
    assert_eq!(p.lanes[1].reason, "testing is protected, so it goes on a new branch from main.");
}

#[test]
fn staging_skips_deletions_that_are_staged_already() {
    let f = plain_repo();
    identity(&f);
    sh(&f.work, &["rm", "-q", "gone.txt"]);
    sh(&f.work, &["mv", "f.txt", "g.txt"]);
    write(&f, "new.txt", "new\n");
    let paths: Vec<String> = ["gone.txt", "f.txt", "g.txt", "new.txt"].map(String::from).to_vec();
    crate::services::changes::stage_files(&f.ctx(), &paths).unwrap();
    assert_eq!(
        sh(&f.work, &["diff", "--cached", "--name-status", "-M"]),
        "R100\tf.txt\tg.txt\nD\tgone.txt\nA\tnew.txt"
    );
}

#[test]
fn one_commit_mode_keeps_the_staged_selection_whole_and_only_picks_the_branch() {
    let f = helper_user_notes();
    let err = commit_plan::propose(&f.ctx(), &Options { one_commit: true, ..Default::default() }).unwrap_err();
    assert!(err.starts_with("Nothing is staged."), "{err}");
    sh(&f.work, &["add", "src", "notes.txt"]);
    let p = plan_with(&f, Options { one_commit: true, no_branching: true, ..Default::default() });
    assert_eq!(p.commits.len(), 1);
    assert_eq!(p.commits[0].units.len(), p.units.len());
    assert!(p.direct);
    // On main, which branches off, the one commit goes to a new branch.
    let p = plan_with(&f, Options { one_commit: true, message: "Show dates".into(), ..Default::default() });
    assert_eq!(p.commits.len(), 1);
    assert_eq!((p.lanes[p.commits[0].lane].kind, p.commits[0].summary.as_str()), ("new", "Show dates"));
}

#[test]
fn suggest_stage_stages_the_first_commit_of_the_split_from_every_change() {
    let f = helper_user_notes();
    write(&f, "f.txt", "1\nTWO\n3\n4\n5\n6\n7\n8\n9\n10\n11\n12\n13\n14\n15\n");
    let all = plan(&f);
    let expected: Vec<String> = {
        let mut paths: Vec<String> = all.commits[0]
            .units
            .iter()
            .map(|id| all.units.iter().find(|u| &u.id == id).unwrap().path.clone())
            .collect();
        paths.sort();
        paths.dedup();
        paths
    };
    // Something staged already is replaced.
    sh(&f.work, &["add", "f.txt"]);
    commit_plan::suggest_stage(&f.ctx()).unwrap();
    assert_eq!(sh(&f.work, &["diff", "--cached", "--name-only"]), expected.join("\n"));
    // Untracked files that were staged are new in the index; the rest is untouched on disk.
    assert!(f.work.join("notes.txt").exists() && f.work.join("src/app.ts").exists());
    assert_eq!(std::fs::read_to_string(f.work.join("f.txt")).unwrap().lines().nth(1), Some("TWO"));

    // Partial files: only the lines of the first commit are staged (the rename of fetchRepo
    // comes before the formatting of the same file).
    let g = plain_repo();
    identity(&g);
    write(&g, "a.ts", "export function fetchRepo() {\n  return 1;\n}\n\nexport function f(a:number) {\n  return a+1;\n}\n");
    write(&g, "b.ts", "import { fetchRepo } from './a';\nexport const b = fetchRepo();\n");
    sh(&g.work, &["add", "."]);
    sh(&g.work, &["commit", "-q", "-m", "base"]);
    write(&g, "a.ts", "export function loadRepo() {\n  return 1;\n}\n\nexport function f(a: number) {\n  return a + 1;\n}\n");
    write(&g, "b.ts", "import { loadRepo } from './a';\nexport const b = loadRepo();\n");
    assert_eq!(summaries(&plan_here(&g)), ["Rename fetchRepo to loadRepo (2 files)", "Format a.ts"]);
    commit_plan::suggest_stage(&RepoCtx::open(&g.work)).unwrap();
    assert_eq!(
        sh(&g.work, &["show", ":a.ts"]),
        "export function loadRepo() {\n  return 1;\n}\n\nexport function f(a:number) {\n  return a+1;\n}"
    );
    assert_eq!(sh(&g.work, &["diff", "--name-only"]), "a.ts");
}

#[test]
fn a_commit_waits_for_a_lock_another_program_holds_for_a_moment() {
    let f = plain_repo();
    identity(&f);
    for i in 0..12 {
        write(&f, &format!("f{i}.txt"), "new\n");
    }
    sh(&f.work, &["add", "."]);
    let p = plan_with(&f, Options { one_commit: true, no_branching: true, ..Default::default() });
    let (commits, lanes) = reviewed(&p);
    // An IDE's `git status` takes index.lock while the commit runs, and lets go.
    let lock = f.work.join(".git/index.lock");
    std::fs::write(&lock, "").unwrap();
    let held = lock.clone();
    let ide = std::thread::spawn(move || {
        std::thread::sleep(std::time::Duration::from_millis(400));
        std::fs::remove_file(held).unwrap();
    });
    commit_plan::apply(&f.ctx(), &commits, &lanes, false).unwrap();
    ide.join().unwrap();
    assert_eq!(sh(&f.work, &["show", "--name-only", "--format=", "HEAD"]).lines().count(), 12);
    assert_eq!(sh(&f.work, &["status", "--porcelain"]), "");
}

#[test]
fn a_commit_of_many_files_takes_a_few_git_calls() {
    let f = plain_repo();
    identity(&f);
    for i in 0..40 {
        write(&f, &format!("f{i}.txt"), "new\n");
    }
    sh(&f.work, &["add", "."]);
    sh(&f.work, &["commit", "-q", "-m", "forty files"]);
    for i in 0..40 {
        write(&f, &format!("f{i}.txt"), "changed\n");
    }
    sh(&f.work, &["add", "."]);
    let p = plan_with(&f, Options { one_commit: true, no_branching: true, ..Default::default() });
    let (commits, lanes) = reviewed(&p);
    // Every fixture's work tree is called `work`, so match the whole path: tests run in parallel.
    let calls = || f.ctx().git().history().iter().filter(|c| Path::new(&c.repo) == f.work).count();
    let before = calls();
    let started = std::time::Instant::now();
    commit_plan::apply(&f.ctx(), &commits, &lanes, false).unwrap();
    let made = calls() - before;
    println!("40 files: {made} git calls in {:?}", started.elapsed());
    // It was three per file (120 and more); now a few per commit, and 15 for the timeline before
    // and after it, however many files there are.
    assert!(made < 40, "{made} git calls");
    assert_eq!(sh(&f.work, &["show", "--name-only", "--format=", "HEAD"]).lines().count(), 40);
    assert_eq!(sh(&f.work, &["status", "--porcelain"]), "");
}

#[test]
fn a_lock_left_behind_is_named_and_can_be_removed() {
    let f = plain_repo();
    identity(&f);
    write(&f, "f.txt", "new\n");
    sh(&f.work, &["add", "f.txt"]);
    let p = plan_with(&f, Options { one_commit: true, no_branching: true, ..Default::default() });
    let (commits, lanes) = reviewed(&p);
    let lock = f.work.join(".git/index.lock");
    std::fs::write(&lock, "").unwrap();
    let err = commit_plan::apply(&f.ctx(), &commits, &lanes, false).unwrap_err();
    let named = err.lines().find_map(|l| l.strip_prefix(crate::core::git::LOCKED)).expect(&err);
    assert_eq!(std::fs::canonicalize(named).unwrap(), std::fs::canonicalize(&lock).unwrap());
    // Not a file outside the repository's git directory, and not a lock written just now.
    let outside = f.work.join("x.lock");
    std::fs::write(&outside, "").unwrap();
    assert!(crate::core::repo_state::remove_lock(&f.ctx(), &outside).is_err());
    std::fs::File::options()
        .write(true)
        .open(&lock)
        .unwrap()
        .set_modified(std::time::SystemTime::now())
        .unwrap();
    assert!(crate::core::repo_state::remove_lock(&f.ctx(), std::path::Path::new(named)).is_err());
    std::fs::File::options()
        .write(true)
        .open(&lock)
        .unwrap()
        .set_modified(std::time::SystemTime::now() - std::time::Duration::from_secs(60))
        .unwrap();
    crate::core::repo_state::remove_lock(&f.ctx(), std::path::Path::new(named)).unwrap();
    assert!(!lock.exists());
    std::fs::remove_file(&outside).unwrap();
    commit_plan::apply(&f.ctx(), &commits, &lanes, false).unwrap();
}

#[test]
fn a_staged_new_file_commits_on_the_checked_out_branch() {
    let f = plain_repo();
    identity(&f);
    sh(&f.work, &["checkout", "-q", "-b", "fresh"]);
    write(&f, "page.html", "<p>new</p>\n");
    write(&f, "f.txt", "1\nTWO\n3\n4\n5\n6\n7\n8\n9\n10\n11\n12\n13\n14\n15\n");
    sh(&f.work, &["add", "page.html", "f.txt"]);
    let p = plan_with(&f, Options { one_commit: true, no_branching: true, ..Default::default() });
    let (commits, lanes) = reviewed(&p);
    // A hook that refuses the commit leaves the staging as it was.
    let hook = f.work.join(".git/hooks/pre-commit");
    std::fs::write(&hook, "#!/bin/sh\nexit 1\n").unwrap();
    // Git skips a hook that is not executable.
    #[cfg(unix)]
    std::fs::set_permissions(&hook, std::os::unix::fs::PermissionsExt::from_mode(0o755)).unwrap();
    let err = commit_plan::apply(&f.ctx(), &commits, &lanes, false).unwrap_err();
    assert!(err.starts_with("The commit failed; what was staged is as before."), "{err}");
    assert_eq!(sh(&f.work, &["diff", "--cached", "--name-only"]), "f.txt\npage.html");
    std::fs::remove_file(&hook).unwrap();
    commit_plan::apply(&f.ctx(), &commits, &lanes, false).unwrap();
    assert_eq!(sh(&f.work, &["show", "--name-status", "--format=", "HEAD"]), "M\tf.txt\nA\tpage.html");
    assert_eq!(sh(&f.work, &["status", "--porcelain"]), "");
}

#[test]
fn aborting_a_split_removes_its_untracked_files_only_when_unchanged() {
    let (f, [c1, c2, c3]) = mixed_repo();
    let tip = rev_of(&f, "HEAD");
    let plan = reshape::load_plan(&f.ctx(), None, 0).unwrap();
    let steps = [st(&c1, "pick", None), st(&c2, "split", None), st(&c3, "pick", None)];
    reshape::apply(&f.ctx(), "mixed", &plan.base, &steps, "Split").unwrap();
    assert!(sh(&f.work, &["status", "--porcelain"]).contains("?? helper.ts"));
    // Changed by hand: the abort is refused and nothing is lost.
    let helper = std::fs::read_to_string(f.work.join("helper.ts")).unwrap();
    write(&f, "helper.ts", "edited\n");
    let err = reshape::abort_op(&f.ctx()).unwrap_err();
    assert!(err.starts_with("Aborting would overwrite helper.ts"), "{err}");
    assert_eq!(std::fs::read_to_string(f.work.join("helper.ts")).unwrap(), "edited\n");
    // As the split left it: the abort goes through.
    write(&f, "helper.ts", &helper);
    let s = reshape::abort_op(&f.ctx()).unwrap();
    assert_eq!(s.kind, "none");
    assert_eq!(rev_of(&f, "HEAD"), tip);
    assert_eq!(on_branch(&f), "mixed");
    assert_eq!(sh(&f.work, &["status", "--porcelain"]), "");
}

/// Conflict check before acting (M23): `topic` changes line 2 twice (the second change needs the
/// first), `other` changes the same line its own way.
fn precheck_repo() -> (Fixture, String, String) {
    let f = plain_repo();
    let set_line2 = |text: &str, msg: &str| {
        let body = std::fs::read_to_string(f.work.join("f.txt")).unwrap();
        let mut lines: Vec<&str> = body.lines().collect();
        lines[1] = text;
        std::fs::write(f.work.join("f.txt"), lines.join("\n") + "\n").unwrap();
        sh(&f.work, &["commit", "-q", "-am", msg]);
        sh(&f.work, &["rev-parse", "HEAD"])
    };
    sh(&f.work, &["checkout", "-q", "-b", "other"]);
    set_line2("B", "other's line 2");
    sh(&f.work, &["checkout", "-q", "-b", "topic", "main"]);
    let a = set_line2("A", "line 2 is A");
    let a2 = set_line2("AA", "line 2 is AA");
    (f, a, a2)
}

#[test]
fn precheck_finds_conflicts_without_changing_anything() {
    use crate::services::rewrite::precheck;
    let (f, a, a2) = precheck_repo();
    let head = sh(&f.work, &["rev-parse", "HEAD"]);
    let refs = sh(&f.work, &["for-each-ref"]);

    // Copy: clean onto main, conflicts onto other.
    let check = precheck::commit_targets(
        &f.ctx(),
        &a,
        &["main".to_string(), "other".to_string()],
        false,
    )
    .unwrap();
    assert_eq!(check.targets[0].files, Vec::<String>::new());
    assert_eq!(check.targets[1].files, vec!["f.txt".to_string()]);
    assert_eq!(check.replay, None);

    // Move to main: the later commit no longer applies without it.
    let check = precheck::commit_targets(&f.ctx(), &a, &["main".to_string()], true).unwrap();
    let replay = check.replay.expect("the later commit conflicts");
    assert_eq!(replay.hash, a2);
    assert_eq!(replay.files, vec!["f.txt".to_string()]);
    // Moving the tip leaves nothing to replay.
    let check = precheck::commit_targets(&f.ctx(), &a2, &["other".to_string()], true).unwrap();
    assert_eq!(check.replay, None);

    // Revert: the first change is built on, the last one is not.
    assert_eq!(precheck::revert(&f.ctx(), &a).unwrap(), vec!["f.txt".to_string()]);
    assert!(precheck::revert(&f.ctx(), &a2).unwrap().is_empty());

    // Reshape: the same order is clean; swapping or dropping the first stops at the second.
    let base = sh(&f.work, &["rev-parse", "main"]);
    let same = [st(&a, "pick", None), st(&a2, "reword", None)];
    assert_eq!(precheck::reshape(&f.ctx(), &base, &same).unwrap(), None);
    let swapped = [st(&a2, "pick", None), st(&a, "pick", None)];
    let stop = precheck::reshape(&f.ctx(), &base, &swapped).unwrap().unwrap();
    assert_eq!((stop.hash, stop.subject), (a2.clone(), "line 2 is AA".to_string()));
    let dropped = [st(&a, "drop", None), st(&a2, "pick", None)];
    assert!(precheck::reshape(&f.ctx(), &base, &dropped).unwrap().is_some());
    let squashed = [st(&a, "pick", None), st(&a2, "squash", None)];
    assert_eq!(precheck::reshape(&f.ctx(), &base, &squashed).unwrap(), None);

    // Nothing moved and the work tree is untouched.
    assert_eq!(sh(&f.work, &["rev-parse", "HEAD"]), head);
    assert_eq!(sh(&f.work, &["for-each-ref"]), refs);

    // A merge after the commit: the move refuses, as `move_commit` does.
    sh(&f.work, &["merge", "-q", "--no-ff", "-m", "merge other", "other", "-X", "ours"]);
    let check = precheck::commit_targets(&f.ctx(), &a, &["main".to_string()], true).unwrap();
    assert!(check.refusal.is_some());
    sh(&f.work, &["reset", "-q", "--hard", &head]);
    assert_eq!(sh(&f.work, &["for-each-ref"]), refs);
    assert_eq!(sh(&f.work, &["status", "--porcelain"]), "");
}

#[test]
fn a_partial_clone_can_be_completed_step_by_step() {
    let f = fixture();
    let origin = f.root.join("origin.git");
    sh(&origin, &["config", "uploadpack.allowFilter", "true"]);
    sh(&origin, &["config", "uploadpack.allowAnySHA1InWant", "true"]);
    std::fs::create_dir_all(f.work.join("docs/deep")).unwrap();
    std::fs::create_dir_all(f.work.join("src")).unwrap();
    std::fs::write(f.work.join("docs/deep/a.md"), "a").unwrap();
    std::fs::write(f.work.join("docs/b.md"), "b").unwrap();
    std::fs::write(f.work.join("src/c.rs"), "c").unwrap();
    sh(&f.work, &["add", "docs", "src"]);
    sh(&f.work, &["commit", "-q", "-m", "folders"]);
    commit(&f.work, "a.txt", "newest");
    sh(&f.work, &["push", "-q", "origin", "main"]);
    let url = format!(
        "file:///{}",
        origin.to_string_lossy().replace('\\', "/").trim_start_matches('/')
    );
    let options = cloning::Options {
        depth: Some(1),
        blobless: true,
        branch: Some("main".into()),
        sparse: true,
        ..Default::default()
    };
    let clone = hub::clone(&f.ctx(), &f.root, &url, "partial", None, &options, &mut |_| {}).unwrap();

    // Only the top-level files are checked out, and the clone says what it lacks.
    assert!(clone.join("a.txt").exists());
    assert!(!clone.join("docs").exists());
    let st = cloning::state(&RepoCtx::open(&clone));
    assert_eq!(st.remote, "origin");
    assert!(st.shallow_since.is_some(), "{st:?}");
    assert_eq!(st.filter.as_deref(), Some("blob:none"));
    assert_eq!(st.single_branch.as_deref(), Some("main"));
    assert_eq!(st.folders, Some(vec![]));

    // Folders step.
    let folders = cloning::folders(&RepoCtx::open(&clone)).unwrap();
    assert_eq!(folders.root_files, 3);
    let names: Vec<(&str, usize)> = folders.folders.iter().map(|f| (f.name.as_str(), f.files)).collect();
    assert_eq!(names, [("docs", 2), ("src", 1)]);
    cloning::set_folders(&RepoCtx::open(&clone), Some(&["docs".to_string()]), &mut |_| {}).unwrap();
    assert!(clone.join("docs/deep/a.md").exists());
    assert!(!clone.join("src").exists());
    assert_eq!(cloning::state(&RepoCtx::open(&clone)).folders, Some(vec!["docs".to_string()]));

    // The rest, one part at a time.
    cloning::fetch_more(&RepoCtx::open(&clone), cloning::More::All, &mut |_| {}).unwrap();
    cloning::fetch_every_branch(&RepoCtx::open(&clone), &mut |_| {}).unwrap();
    cloning::download_all(&RepoCtx::open(&clone), &mut |_| {}).unwrap();
    cloning::set_folders(&RepoCtx::open(&clone), None, &mut |_| {}).unwrap();
    assert!(clone.join("src/c.rs").exists());
    let st = cloning::state(&RepoCtx::open(&clone));
    assert_eq!(
        (st.shallow_since, st.filter, st.single_branch, st.folders),
        (None, None, None, None)
    );
    assert!(sh(&clone, &["branch", "-r"]).contains("origin/feature/search"));
    let missing = sh(&clone, &["rev-list", "--objects", "--all", "--missing=print"]);
    assert!(!missing.lines().any(|l| l.starts_with('?')), "{missing}");
}

#[test]
fn release_files_are_checked_against_the_tag() {
    let f = fixture();
    sh(&f.work, &["checkout", "-q", "main"]);
    sh(&f.work, &["tag", "v2.0", "main"]);
    let out = f.root.join("out");
    std::fs::create_dir_all(&out).unwrap();
    let fresh = out.join("app-2.0.zip");
    std::fs::write(&fresh, "built").unwrap();
    let stale = out.join("app-1.9.zip");
    std::fs::write(&stale, "old").unwrap();
    let file = std::fs::File::options().write(true).open(&stale).unwrap();
    file.set_modified(std::time::UNIX_EPOCH + std::time::Duration::from_secs(1_000_000))
        .unwrap();
    drop(file);
    let paths = [fresh.to_string_lossy().into_owned(), stale.to_string_lossy().into_owned()];

    let c = forge::releases::check_files(&f.ctx(), "v2.0", &paths).unwrap();
    assert!(c.head_is_tag && !c.dirty);
    let facts: Vec<(&str, u64, bool)> = c.files.iter().map(|x| (x.name.as_str(), x.size, x.older)).collect();
    assert_eq!(facts, [("app-2.0.zip", 5, false), ("app-1.9.zip", 3, true)]);

    // Untracked build output does not count as a change; a changed tracked file does.
    std::fs::write(f.work.join("dist.bin"), "x").unwrap();
    assert!(!forge::releases::check_files(&f.ctx(), "v2.0", &paths).unwrap().dirty);
    let tracked = sh(&f.work, &["ls-files"]).lines().next().unwrap().to_string();
    std::fs::write(f.work.join(&tracked), "changed").unwrap();
    assert!(forge::releases::check_files(&f.ctx(), "v2.0", &paths).unwrap().dirty);

    commit(&f.work, "later.txt", "later");
    assert!(!forge::releases::check_files(&f.ctx(), "v2.0", &paths).unwrap().head_is_tag);
    assert!(forge::releases::check_files(&f.ctx(), "v2.0", &[f.root.to_string_lossy().into_owned()]).is_err());
}

/// The receipt before a rebase (M42) names what is rewritten and what keeps the old commits, and
/// the comparison afterwards shows only what really changed.
#[test]
fn a_rebase_says_what_it_rewrites_and_what_changed() {
    use crate::services::rewrite::receipt::Fate;
    use crate::services::rewrite::{patches, patches::Change};
    use crate::services::sync;
    let f = topic_fixture();
    let ctx = f.ctx();
    // `one` is on a remote, `child` builds on `two`, and main gets the same patch as `three`.
    sh(&f.work, &["push", "-q", "origin", "topic~2:refs/heads/topic"]);
    sh(&f.work, &["branch", "child", "topic~1"]);
    sh(&f.work, &["switch", "-q", "main"]);
    commit(&f.work, "main-only.txt", "main only");
    sh(&f.work, &["cherry-pick", "topic"]);
    sh(&f.work, &["switch", "-q", "topic"]);
    let refs = sh(&f.work, &["for-each-ref"]);

    let r = sync::rebase_receipt(&ctx, "main").unwrap();
    let fates: Vec<_> = r.commits.iter().map(|c| (c.subject.as_str(), c.fate)).collect();
    assert_eq!(fates, [("one", Fate::Rewritten), ("two", Fate::Rewritten), ("three", Fate::Present)]);
    assert_eq!((r.branch.as_str(), r.onto, r.pushed), ("topic", tip(&f, "main"), 1));
    assert_eq!(r.left_behind, ["child"]);
    assert_eq!(sync::check_rebase(&ctx, "main").unwrap(), None);
    assert_eq!(sh(&f.work, &["for-each-ref"]), refs);

    // The user's own setting would move `child` along, which Undo could not take back.
    sh(&f.work, &["config", "rebase.updateRefs", "true"]);
    let child = tip(&f, "child");
    sync::update_from(&ctx, "main", "rebase").unwrap();
    assert_eq!(tip(&f, "child"), child);
    let c = patches::changes(&ctx).unwrap();
    let got: Vec<_> = c.pairs.iter().map(|p| (p.subject.as_str(), p.change)).collect();
    assert_eq!(got, [("one", Change::Same), ("two", Change::Same), ("three", Change::Gone)]);
    assert_eq!(c.pairs[1].new.as_deref(), Some(tip(&f, "topic").as_str()));

    // Undo leaves nothing to compare; Redo brings it back.
    undo::undo_last(&ctx).unwrap();
    assert!(patches::changes(&ctx).is_err());
    undo::redo_last(&ctx).unwrap();
    assert_eq!(patches::changes(&ctx).unwrap().pairs, c.pairs);
    // An operation that rewrites nothing has nothing to compare.
    crate::services::rewrite::commits::create_branch(&ctx, "fresh", "main", false).unwrap();
    assert!(patches::changes(&ctx).is_err());
}

/// Where a rebase stops is not where a merge conflicts: the later commit that goes back to the
/// other side's line merges cleanly, but the first one stops.
#[test]
fn the_rebase_check_names_the_commit_it_stops_on() {
    use crate::services::rewrite::{patches, patches::Change, reshape};
    use crate::services::sync;
    let (f, a, _) = precheck_repo();
    let ctx = f.ctx();
    let stop = sync::check_rebase(&ctx, "other").unwrap().unwrap();
    assert_eq!((stop.hash.as_str(), stop.files.as_slice()), (a.as_str(), &["f.txt".to_string()][..]));
    let before = tip(&f, "topic");
    sync::update_from(&ctx, "other", "rebase").unwrap();
    assert_eq!(reshape::state(&ctx).unwrap().conflicted, ["f.txt"]);
    reshape::abort_op(&ctx).unwrap();
    assert_eq!(tip(&f, "topic"), before);
    assert_eq!(reshape::state(&ctx).unwrap().rewrote, None, "an aborted rebase rewrote nothing");

    // Resolved by hand: the comparison shows that the patch is another one now.
    sync::update_from(&ctx, "other", "rebase").unwrap();
    for text in ["mine\n", "both\n"] {
        if reshape::state(&ctx).unwrap().kind == "none" {
            break;
        }
        std::fs::write(f.work.join("f.txt"), text).unwrap();
        sh(&f.work, &["add", "f.txt"]);
        reshape::continue_op(&ctx).unwrap();
    }
    let s = reshape::state(&ctx).unwrap();
    assert_eq!(s.kind, "none");
    assert!(s.rewrote.is_some());
    let pairs = patches::changes(&ctx).unwrap().pairs;
    assert!(pairs.iter().any(|p| p.change != Change::Same), "{pairs:?}");
}

#[test]
fn a_reshape_receipt_leaves_out_what_stays() {
    use crate::services::rewrite::receipt::{self, Fate};
    use crate::services::rewrite::{patches, patches::Change, reshape};
    let f = topic_fixture();
    let ctx = f.ctx();
    let hashes: Vec<String> = ["topic~2", "topic~1", "topic"].iter().map(|r| rev_of(&f, r)).collect();
    let base = rev_of(&f, "topic~3");
    let fates = |steps: &[reshape::Step]| {
        let r = receipt::reshape(&ctx, &base, steps).unwrap();
        (r.kept, r.onto, r.commits.iter().map(|c| c.fate).collect::<Vec<_>>())
    };
    let [one, two, three] = [&hashes[0], &hashes[1], &hashes[2]];
    assert_eq!(
        fates(&[st(one, "pick", None), st(three, "pick", None), st(two, "pick", None)]),
        (1, one.clone(), vec![Fate::Rewritten, Fate::Rewritten])
    );
    // The commit a later one is squashed into changes as well.
    let squash = [st(one, "pick", None), st(two, "pick", None), st(three, "squash", None)];
    assert_eq!(fates(&squash), (1, one.clone(), vec![Fate::Rewritten, Fate::Squashed]));
    let drop = [st(one, "pick", None), st(two, "pick", None), st(three, "drop", None)];
    assert_eq!(fates(&drop), (2, two.clone(), vec![Fate::Dropped]));

    reshape::apply(&ctx, "topic", &base, &squash, "Reshape topic").unwrap();
    let pairs = patches::changes(&ctx).unwrap().pairs;
    let got: Vec<_> = pairs.iter().map(|p| p.change).collect();
    assert_eq!(got, [Change::Same, Change::Changed, Change::Gone], "{pairs:?}");
    assert!(pairs[1].diff.lines().any(|l| l.starts_with('+') && l.contains("three")), "{pairs:?}");
}

#[test]
fn a_resplit_is_compared_with_every_new_branch() {
    use crate::services::rewrite::{patches, patches::Change};
    let f = topic_fixture();
    let ctx = f.ctx();
    let source = resplit::load(&ctx, "topic", Some("main")).unwrap();
    let group = |name: &str, commits: &[usize]| resplit::Group {
        name: name.into(),
        commits: commits.iter().map(|i| source.commits[*i].hash.clone()).collect(),
    };
    let groups = [group("feat/a", &[0]), group("feat/b", &[2])];
    let finish = resplit::Finish { delete_source: false, merge_into: None, move_off: false, into_children: false };
    resplit::create(&ctx, "topic", "main", &source.base, &groups, &finish).unwrap();
    let pairs = patches::changes(&ctx).unwrap().pairs;
    let got: Vec<_> = pairs.iter().map(|p| (p.subject.as_str(), p.change, p.branch.as_deref())).collect();
    assert_eq!(
        got,
        [("one", Change::Same, Some("feat/a")), ("two", Change::Gone, None), ("three", Change::Same, Some("feat/b"))]
    );
}

// ---- running a command on a commit (M47) ----

use crate::services::runs;

/// Run a command on `commit`, without looking at its progress.
fn run_on(f: &Fixture, commit: &str, command: &str) -> Result<runs::Outcome, String> {
    runs::run(&f.ctx(), commit, command, &mut |_| {})
}

#[test]
fn a_command_runs_on_a_commit_and_the_work_tree_stays_as_it_is() {
    let f = plain_repo();
    write(&f, ".gitignore", "built.txt\n");
    sh(&f.work, &["add", "-A"]);
    sh(&f.work, &["commit", "-qm", "ignore"]);
    write(&f, "later.txt", "x\n");
    sh(&f.work, &["add", "-A"]);
    sh(&f.work, &["commit", "-qm", "later"]);
    write(&f, "f.txt", "changed\n");
    let before = sh(&f.work, &["status", "--porcelain=v2", "--branch"]);

    let show = "git ls-files --others --cached && echo made> built.txt && echo left> stray.txt";
    let out = run_on(&f, "HEAD~1", show).unwrap();
    assert!(out.passed && out.code == Some(0), "{out:?}");
    assert!(out.output.contains("f.txt") && !out.output.contains("later.txt"), "{out:?}");
    // The folder stays with what git ignores; files left behind go.
    let out = run_on(&f, "HEAD", show).unwrap();
    assert!(out.output.contains("later.txt") && out.output.contains("built.txt"), "{out:?}");
    assert!(!out.output.contains("stray.txt"), "{out:?}");

    let out = run_on(&f, "HEAD", "echo wrong>&2 && exit 3").unwrap();
    assert_eq!((out.passed, out.code), (false, Some(3)));
    assert!(out.output.contains("wrong"), "{out:?}");
    assert!(run_on(&f, "nothing", "echo").unwrap_err().contains("is not a commit"));

    assert_eq!(sh(&f.work, &["status", "--porcelain=v2", "--branch"]), before);
    assert_eq!(worktrees::list(&f.ctx()).unwrap().len(), 1, "the managed folder is not listed");
    runs::delete_folder(&f.ctx()).unwrap();
    assert_eq!(sh(&f.work, &["worktree", "list"]).lines().count(), 1);
}

#[test]
fn a_running_command_stops_with_what_it_started() {
    let f = plain_repo();
    let endless = if cfg!(windows) { "echo on && ping -n 60 127.0.0.1" } else { "echo on; sleep 60; true" };
    let started = std::time::Instant::now();
    let mut refused = None;
    let out = runs::run(&f.ctx(), "HEAD", endless, &mut |_| {
        // One at a time.
        refused.get_or_insert_with(|| run_on(&f, "HEAD", "echo").unwrap_err());
        runs::stop(&f.ctx()).unwrap();
    });
    assert_eq!(out, Err("Stopped.".to_string()));
    assert!(refused.unwrap().contains("already running"));
    assert!(started.elapsed().as_secs() < 30, "it waited for the command");
    assert!(run_on(&f, "HEAD", "echo again").unwrap().passed);
    runs::delete_folder(&f.ctx()).unwrap();
}

#[test]
fn a_test_goes_with_the_code_its_coverage_says_it_runs() {
    let code = |name: &str, n: u32| format!("export function {name}() {{\n  return {n};\n}}\n");
    // The test reaches the code through a page address, so no name links them.
    let page = |n: u32| format!("test('page', async () => {{\n  expect(await open('/two')).toBe({n});\n}});\n");
    let ran = "SF:src/one.ts\nFN:1,one\nFNDA:0,one\nend_of_record\nSF:src/two.ts\nFN:1,two\nFNDA:1,two\nend_of_record\n";
    let f = changed(
        &[
            ("src/one.ts", &code("one", 1)),
            ("src/two.ts", &code("two", 1)),
            ("e2e/page.spec.ts", &page(1)),
            ("cover/page.spec.ts.info", ran),
        ],
        &[],
    );
    write(&f, "src/one.ts", &code("one", 2));
    write(&f, "src/two.ts", &code("two", 2));
    write(&f, "e2e/page.spec.ts", &page(2));
    // The files in one commit with the test.
    let beside = |p: &Plan| {
        let of = |id: &String| p.units.iter().find(|u| u.id == *id).unwrap().path.clone();
        let files = p.commits.iter().map(|c| c.units.iter().map(of).collect::<Vec<_>>());
        files.into_iter().find(|c| c.iter().any(|p| p == "e2e/page.spec.ts")).unwrap_or_default()
    };
    assert!(!beside(&plan_here(&f)).contains(&"src/two.ts".to_string()));

    let copy = if cfg!(windows) {
        "if not exist coverage mkdir coverage & for %f in ({test}) do copy cover\\%~nxf.info coverage\\lcov.info"
    } else {
        "mkdir -p coverage && cp cover/$(basename {test}).info coverage/lcov.info"
    };
    let out = run_on(&f, "HEAD", copy).unwrap();
    assert_eq!((out.passed, out.covered, out.failed.len()), (true, 1, 0), "{out:?}");
    let p = plan_here(&f);
    let mut files = beside(&p);
    files.sort();
    assert_eq!(files, ["e2e/page.spec.ts", "src/two.ts"], "{:#?}", p.commits);
    runs::delete_folder(&f.ctx()).unwrap();
}
