//! Watching the open repository, so changes made in the IDE or a terminal show up without a click
//! (PLAN.md M24 item 3).
//!
//! One watcher at a time, on the work tree and the git directory. Events are gathered for 150 ms
//! after the last one (at most 1 s while they keep coming), then sorted:
//! - refs: `HEAD`, `refs/`, `packed-refs`, operation files such as `MERGE_HEAD` or `rebase-merge/`.
//! - work tree: files outside the git directory, and the index.
//!
//! What that means for the window is in [`look`](super::look).
//!
//! Where every watched folder costs one of the system's watches (Linux), a work tree of more than
//! [`MAX_FOLDERS`] folders is not watched: only the git directory is, and the window looks at the
//! files when it gets the focus (M44). Windows and macOS watch a whole tree at once, however many
//! folders it has. The same happens anywhere when the work tree cannot be watched.
//!
//! Ignored: `objects/`, `logs/`, `hooks/` and lock files in the git directory, and work-tree paths
//! that `.gitignore` excludes (`git check-ignore`), so builds in `target/` or `node_modules/` do not
//! cause reloads.

use std::path::{Path, PathBuf};
use std::sync::mpsc::{RecvTimeoutError, channel};
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};

use serde::Serialize;

use notify::{Event, EventKind, RecommendedWatcher, RecursiveMode, Watcher};

use crate::core::repo_ctx::RepoCtx;

/// Quiet time after the last event before reporting.
const SETTLE: Duration = Duration::from_millis(150);
/// Longest wait while events keep coming.
const MAX_WAIT: Duration = Duration::from_secs(1);
/// Work-tree paths checked against `.gitignore` per batch; past this the batch counts as a change.
const MAX_CHECKED: usize = 2000;
/// Work trees with more folders than this are not watched where each folder costs a watch.
const MAX_FOLDERS: usize = 20_000;
/// Whether watching a tree takes one watch for each of its folders (inotify).
const WATCH_PER_FOLDER: bool = cfg!(any(target_os = "linux", target_os = "android"));

/// What is watched of a repository.
#[derive(Clone, Copy, Debug, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub enum Watched {
    /// The git directory and the work tree.
    Everything,
    /// The git directory only: the files are looked at when the window gets the focus.
    GitOnly,
}

/// What changed in the repository.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Change {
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
            // What the timeline notes is no news, nor is the folder it is in.
            || rel == Path::new("refs/git-manager")
            || rel.starts_with("refs/git-manager/timeline")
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
fn summarize(ctx: &RepoCtx, git_dir: &Path, paths: &[PathBuf]) -> Option<Change> {
    let work = ctx.path();
    let mut change = Change::default();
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

/// Whether `dir` holds more than `limit` folders, itself not counted. Stops at the limit, and
/// does not follow links.
fn more_folders_than(dir: &Path, limit: usize) -> bool {
    let mut left = vec![dir.to_path_buf()];
    let mut found = 0;
    while let Some(dir) = left.pop() {
        for entry in std::fs::read_dir(dir).into_iter().flatten().flatten() {
            if entry.file_type().is_ok_and(|t| t.is_dir()) {
                found += 1;
                if found > limit {
                    return true;
                }
                left.push(entry.path());
            }
        }
    }
    false
}

fn absolute_git_dir(ctx: &RepoCtx) -> Result<PathBuf, String> {
    let p = ctx.git_dir()?;
    Ok(p.canonicalize().unwrap_or_else(|_| p.to_path_buf()))
}

impl RepoWatcher {
    /// Starts watching the repository, replacing any earlier one, and says how much of it is
    /// watched. An error (not even the git directory can be watched) leaves the app reloading on
    /// focus only.
    pub fn start(&self, ctx: &RepoCtx, on_change: impl Fn(Change) + Send + 'static) -> Result<Watched, String> {
        let folders = if WATCH_PER_FOLDER { MAX_FOLDERS } else { usize::MAX };
        self.start_within(folders, ctx, on_change)
    }

    /// [`start`](Self::start), without the work tree when it has more than `folders` folders.
    fn start_within(
        &self,
        folders: usize,
        ctx: &RepoCtx,
        on_change: impl Fn(Change) + Send + 'static,
    ) -> Result<Watched, String> {
        self.stop();
        let repo = ctx.path().to_string_lossy().into_owned();
        let work = ctx.path().canonicalize().unwrap_or_else(|_| ctx.path().to_path_buf());
        let ctx = ctx.at(&work);
        let git_dir = absolute_git_dir(&ctx)?;

        let (tx, rx) = channel::<notify::Result<Event>>();
        let mut watcher = notify::recommended_watcher(tx.clone()).map_err(|e| e.to_string())?;
        let mut watched = Watched::GitOnly;
        if folders != usize::MAX && more_folders_than(&work, folders) {
            log::info!("{repo} has more than {folders} folders: only its git directory is watched");
        } else if let Err(e) = watcher.watch(&work, RecursiveMode::Recursive) {
            log::warn!("cannot watch the files of {repo}, only its git directory: {e}");
            // A new one: the watches made before the error would stay.
            watcher = notify::recommended_watcher(tx.clone()).map_err(|e| e.to_string())?;
        } else {
            watched = Watched::Everything;
        }
        // The thread below ends when the watcher drops the last sender.
        drop(tx);
        // A linked work tree or a separate git dir lives elsewhere.
        if watched == Watched::GitOnly || !git_dir.starts_with(&work) {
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
                if let Some(change) = summarize(&ctx, &git_dir, &paths) {
                    on_change(change);
                }
            }
        });

        *self.current.lock().unwrap_or_else(|e| e.into_inner()) = Some(watcher);
        Ok(watched)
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
        assert_eq!(classify(Path::new("/r/.git/refs/git-manager/timeline/main/1"), work, g), None);
        assert_eq!(classify(Path::new("/r/.git/refs/git-manager"), work, g), None);
        assert_eq!(classify(Path::new("/r/.git/refs/git-manager/archive/branch/1/x"), work, g), Some(Kind::Refs));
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
        assert_eq!(summarize(&RepoCtx::open(&work), &g, &only_ignored), None);
        let mixed = [work.join("target/debug/app"), work.join("src/lib.rs")];
        let c = summarize(&RepoCtx::open(&work), &g, &mixed).unwrap();
        assert!(c.worktree && !c.refs);
        let refs = [g.join("refs/heads/main")];
        assert!(summarize(&RepoCtx::open(&work), &g, &refs).unwrap().refs);
    }

    #[test]
    fn a_work_tree_with_too_many_folders_is_left_to_the_focus() {
        let work = repo("many");
        std::fs::create_dir_all(work.join("a/b/c")).unwrap();
        // The three above and those of .git.
        assert!(more_folders_than(&work, 3));
        assert!(!more_folders_than(&work.join("a"), 2));
        assert!(more_folders_than(&work.join("a"), 1));

        let (tx, rx) = channel();
        let watcher = RepoWatcher::default();
        let ctx = RepoCtx::open(&work);
        let watched = watcher
            .start_within(3, &ctx, move |c| {
                let _ = tx.send(c);
            })
            .unwrap();
        assert_eq!(watched, Watched::GitOnly);
        std::fs::write(work.join("a/b/new.txt"), "hi").unwrap();
        assert!(rx.recv_timeout(Duration::from_millis(800)).is_err(), "files are not watched");
        std::fs::write(work.join(".git/refs/heads/x"), "0").unwrap();
        assert!(rx.recv_timeout(Duration::from_secs(5)).expect("a change").refs);
        watcher.stop();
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
