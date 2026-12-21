//! Watching the open repository, so changes made in the IDE or a terminal show up without a click
//! (PLAN.md M24 item 3).
//!
//! One watcher at a time, on the work tree and the git directory. Events are gathered for 150 ms
//! after the last one (at most 1 s while they keep coming), then sorted:
//! - refs: `HEAD`, `refs/`, `packed-refs`, operation files such as `MERGE_HEAD` or `rebase-merge/`.
//!   The app reloads branches, history and changes.
//! - work tree: files outside the git directory, and the index. The app reloads changes only.
//!
//! Ignored: `objects/`, `logs/`, `hooks/` and lock files in the git directory, and work-tree paths
//! that `.gitignore` excludes (`git check-ignore`), so builds in `target/` or `node_modules/` do not
//! cause reloads.

use std::path::{Path, PathBuf};
use std::sync::mpsc::{RecvTimeoutError, channel};
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};

use notify::{Event, EventKind, RecommendedWatcher, RecursiveMode, Watcher};
use serde::Serialize;

use crate::core::repo_ctx::RepoCtx;

/// Quiet time after the last event before reporting.
const SETTLE: Duration = Duration::from_millis(150);
/// Longest wait while events keep coming.
const MAX_WAIT: Duration = Duration::from_secs(1);
/// Work-tree paths checked against `.gitignore` per batch; past this the batch counts as a change.
const MAX_CHECKED: usize = 2000;

/// What changed in a repository; the app sends it as the `repo-changed` event.
#[derive(Serialize, Clone, Debug, Default, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct Change {
    pub repo: String,
    /// Branches, HEAD or an operation's state changed.
    pub refs: bool,
    /// Files or the index changed.
    pub worktree: bool,
}

/// Watches one repository at a time, the open one. Clones are the same watcher.
#[derive(Clone, Default)]
pub struct RepoWatcher {
    /// What runs now; dropping it stops the watching and ends its thread.
    current: Arc<Mutex<Option<RecommendedWatcher>>>,
}

#[derive(Debug, PartialEq)]
enum Kind {
    Refs,
    Worktree,
}

/// Where a changed path belongs, or None when it does not matter.
fn classify(path: &Path, work: &Path, git_dir: &Path) -> Option<Kind> {
    if let Ok(rel) = path.strip_prefix(git_dir) {
        let first = rel.components().next()?.as_os_str().to_str()?;
        let name = path.file_name()?.to_str()?;
        // Git Manager's own files (`git-manager/`, the private indexes a commit is staged in)
        // change nothing the user sees: staging a commit wrote one per file, and each write set
        // off a refresh of everything while the commit ran.
        if matches!(first, "objects" | "logs" | "hooks" | "lfs" | "FETCH_HEAD")
            || first.starts_with("git-manager")
            || name.ends_with(".lock")
        {
            return None;
        }
        return Some(if first == "index" {
            Kind::Worktree
        } else {
            Kind::Refs
        });
    }
    path.strip_prefix(work).ok().map(|_| Kind::Worktree)
}

/// The work-tree paths `.gitignore` does not exclude.
fn not_ignored(ctx: &RepoCtx, paths: Vec<String>) -> Vec<String> {
    if paths.is_empty() || paths.len() > MAX_CHECKED {
        return paths;
    }
    let input = paths.join("\n") + "\n";
    // Exit code 1 means none are ignored.
    let ignored = ctx.run_with_input(&["check-ignore", "--stdin"], input.as_bytes())
        .unwrap_or_default();
    let ignored: std::collections::HashSet<&str> = ignored.lines().collect();
    paths
        .into_iter()
        .filter(|p| !ignored.contains(p.as_str()))
        .collect()
}

/// Sorts one batch of changed paths into a change to report, if any.
fn summarize(repo: &str, ctx: &RepoCtx, git_dir: &Path, paths: &[PathBuf]) -> Option<Change> {
    let work = ctx.path();
    let mut change = Change {
        repo: repo.to_string(),
        ..Change::default()
    };
    let mut files = Vec::new();
    for p in paths {
        match classify(p, work, git_dir) {
            Some(Kind::Refs) => change.refs = true,
            Some(Kind::Worktree) if p.starts_with(git_dir) => change.worktree = true,
            Some(Kind::Worktree) => {
                if let Ok(rel) = p.strip_prefix(work) {
                    files.push(rel.to_string_lossy().replace('\\', "/"));
                }
            }
            None => {}
        }
    }
    if !change.worktree {
        files.sort();
        files.dedup();
        change.worktree = !not_ignored(ctx, files).is_empty();
    }
    (change.refs || change.worktree).then_some(change)
}

fn absolute_git_dir(ctx: &RepoCtx) -> Result<PathBuf, String> {
    let p = ctx.git_dir()?;
    Ok(p.canonicalize().unwrap_or_else(|_| p.to_path_buf()))
}

impl RepoWatcher {
    /// Starts watching the repository, replacing any earlier one. An error (too many folders for the
    /// system's limit, say) leaves the app reloading on focus only.
    pub fn start(&self, ctx: &RepoCtx, on_change: impl Fn(Change) + Send + 'static) -> Result<(), String> {
        self.stop();
        let repo = ctx.path().to_string_lossy().into_owned();
        let work = ctx.path().canonicalize().unwrap_or_else(|_| ctx.path().to_path_buf());
        let ctx = ctx.at(&work);
        let git_dir = absolute_git_dir(&ctx)?;

        let (tx, rx) = channel::<notify::Result<Event>>();
        let mut watcher = notify::recommended_watcher(tx).map_err(|e| e.to_string())?;
        watcher
            .watch(&work, RecursiveMode::Recursive)
            .map_err(|e| format!("Cannot watch {repo}: {e}"))?;
        // A linked work tree or a separate git dir lives elsewhere.
        if !git_dir.starts_with(&work) {
            watcher
                .watch(&git_dir, RecursiveMode::Recursive)
                .map_err(|e| format!("Cannot watch {}: {e}", git_dir.display()))?;
        }

        std::thread::spawn(move || {
            let wanted = |e: &Event| !matches!(e.kind, EventKind::Access(_));
            loop {
                // Ends when the watcher is dropped.
                let Ok(first) = rx.recv() else { return };
                let mut paths: Vec<PathBuf> = first
                    .ok()
                    .filter(wanted)
                    .map(|e| e.paths)
                    .unwrap_or_default();
                let started = Instant::now();
                loop {
                    match rx.recv_timeout(SETTLE) {
                        Ok(Ok(e)) if wanted(&e) => paths.extend(e.paths),
                        Ok(_) => {}
                        Err(RecvTimeoutError::Timeout) => break,
                        Err(RecvTimeoutError::Disconnected) => return,
                    }
                    if started.elapsed() > MAX_WAIT {
                        break;
                    }
                }
                if let Some(change) = summarize(&repo, &ctx, &git_dir, &paths) {
                    on_change(change);
                }
            }
        });

        *self.current.lock().unwrap_or_else(|e| e.into_inner()) = Some(watcher);
        Ok(())
    }

    /// Stops watching.
    pub fn stop(&self) {
        self.current.lock().unwrap_or_else(|e| e.into_inner()).take();
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::process::Command;

    fn repo(name: &str) -> PathBuf {
        let dir =
            std::env::temp_dir().join(format!("git-manager-watch-{}-{name}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).unwrap();
        let ok = Command::new("git")
            .arg("-C")
            .arg(&dir)
            .args(["init", "-q"])
            .status()
            .unwrap();
        assert!(ok.success());
        dir.canonicalize().unwrap()
    }

    #[test]
    fn sorts_paths_into_refs_work_tree_and_noise() {
        let work = Path::new("/r");
        let g = Path::new("/r/.git");
        assert_eq!(
            classify(Path::new("/r/.git/HEAD"), work, g),
            Some(Kind::Refs)
        );
        assert_eq!(
            classify(Path::new("/r/.git/refs/heads/main"), work, g),
            Some(Kind::Refs)
        );
        assert_eq!(
            classify(Path::new("/r/.git/packed-refs"), work, g),
            Some(Kind::Refs)
        );
        assert_eq!(
            classify(Path::new("/r/.git/rebase-merge/done"), work, g),
            Some(Kind::Refs)
        );
        assert_eq!(
            classify(Path::new("/r/.git/index"), work, g),
            Some(Kind::Worktree)
        );
        assert_eq!(
            classify(Path::new("/r/src/main.rs"), work, g),
            Some(Kind::Worktree)
        );
        assert_eq!(
            classify(Path::new("/r/.git/objects/ab/cdef"), work, g),
            None
        );
        assert_eq!(classify(Path::new("/r/.git/logs/HEAD"), work, g), None);
        assert_eq!(classify(Path::new("/r/.git/index.lock"), work, g), None);
        assert_eq!(classify(Path::new("/r/.git/git-manager-stage-index"), work, g), None);
        assert_eq!(classify(Path::new("/r/.git/git-manager/stage-1/0"), work, g), None);
        assert_eq!(
            classify(Path::new("/r/.git/refs/heads/main.lock"), work, g),
            None
        );
        assert_eq!(classify(Path::new("/elsewhere/x"), work, g), None);
    }

    #[test]
    fn ignored_files_do_not_count() {
        let work = repo("ignored");
        std::fs::write(work.join(".gitignore"), "target/\n*.log\n").unwrap();
        let g = work.join(".git");
        let only_ignored = [work.join("target/debug/app"), work.join("run.log")];
        assert_eq!(summarize("r", &RepoCtx::open(&work), &g, &only_ignored), None);
        let mixed = [work.join("target/debug/app"), work.join("src/lib.rs")];
        let c = summarize("r", &RepoCtx::open(&work), &g, &mixed).unwrap();
        assert!(c.worktree && !c.refs);
        let refs = [g.join("refs/heads/main")];
        assert!(summarize("r", &RepoCtx::open(&work), &g, &refs).unwrap().refs);
    }

    #[test]
    fn reports_a_commit_and_an_edit() {
        let work = repo("live");
        let (tx, rx) = channel();
        let watcher = RepoWatcher::default();
        watcher.start(&RepoCtx::open(&work), move |c| {
            let _ = tx.send(c);
        })
        .unwrap();
        let wait = || rx.recv_timeout(Duration::from_secs(5)).expect("a change");

        std::fs::write(work.join("a.txt"), "hi").unwrap();
        let c = wait();
        assert!(c.worktree && !c.refs);

        let git = |args: &[&str]| {
            let ok = Command::new("git")
                .arg("-C")
                .arg(&work)
                .args(args)
                .status()
                .unwrap();
            assert!(ok.success());
        };
        git(&["add", "a.txt"]);
        git(&[
            "-c",
            "user.name=T",
            "-c",
            "user.email=t@t",
            "commit",
            "-qm",
            "a",
        ]);
        // The commit may arrive split over more than one batch; one of them names the refs.
        let mut refs = false;
        while let Ok(c) = rx.recv_timeout(Duration::from_secs(2)) {
            refs |= c.refs;
        }
        assert!(refs);

        // Reads by the app itself wake nothing.
        RepoCtx::open(&work).run(&["status"]).unwrap();
        assert!(rx.recv_timeout(Duration::from_millis(600)).is_err());
        watcher.stop();
    }
}
