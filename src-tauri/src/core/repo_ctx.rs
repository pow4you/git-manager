//! A repository as the services see it (backend rework, step 2): its path, the git runner its
//! commands go through, and its git dir and the app's state folder in it, each looked up once.
//!
//! Services take a [`RepoCtx`] instead of a bare path, so a test can hand them a fake
//! [`GitRunner`], and later steps can hang the repository's write lane, read limit and refs
//! fingerprint on it. The `git_calls_without_ctx` rule in `layer_rules.rs` keeps modules from
//! calling `git::` with a path.

use std::collections::HashMap;
use std::path::{Path, PathBuf};
use std::sync::atomic::AtomicBool;
use std::sync::{Arc, Mutex};

use crate::core::git;
use crate::core::shared::Shared;
use crate::core::store::Db;

/// Runs git. [`GitCli`] runs the real program through `git.rs`; tests can record or answer
/// calls instead.
pub trait GitRunner: Send + Sync {
    /// `git -C <repo> <args>`: raw stdout, or stderr as the error.
    fn run_raw(&self, repo: &Path, args: &[&str]) -> Result<Vec<u8>, String>;

    /// With extra environment variables. Stdout and stderr together on failure.
    fn run_env(&self, repo: &Path, args: &[&str], env: &[(&str, &str)]) -> Result<String, String>;

    /// With `input` on stdin.
    fn run_with_input(&self, repo: &Path, args: &[&str], input: &[u8]) -> Result<String, String>;

    /// With `input` on stdin: raw stdout.
    fn run_with_input_raw(
        &self,
        repo: &Path,
        args: &[&str],
        input: &[u8],
    ) -> Result<Vec<u8>, String>;

    /// With `input` on stdin and extra environment variables.
    fn run_with_input_env(
        &self,
        repo: &Path,
        args: &[&str],
        input: &[u8],
        env: &[(&str, &str)],
    ) -> Result<String, String>;

    /// `(exit code, stdout)`, where exit code 1 is not an error.
    fn run_status(&self, repo: &Path, args: &[&str]) -> Result<(i32, String), String>;

    /// Passing each progress line to `on_line`; stops when `cancel` becomes true.
    fn run_progress_cancel(
        &self,
        repo: &Path,
        args: &[&str],
        on_line: &mut dyn FnMut(&str),
        cancel: &AtomicBool,
    ) -> Result<(), String>;

    /// Stdout as text.
    fn run(&self, repo: &Path, args: &[&str]) -> Result<String, String> {
        self.run_raw(repo, args)
            .map(|b| String::from_utf8_lossy(&b).into_owned())
    }
}

/// The git program, through `git.rs` (its logging, the Git log panel's history, lock waits).
pub struct GitCli;

impl GitRunner for GitCli {
    fn run_raw(&self, repo: &Path, args: &[&str]) -> Result<Vec<u8>, String> {
        git::run_raw(repo, args)
    }

    fn run_env(&self, repo: &Path, args: &[&str], env: &[(&str, &str)]) -> Result<String, String> {
        git::run_env(repo, args, env)
    }

    fn run_with_input(&self, repo: &Path, args: &[&str], input: &[u8]) -> Result<String, String> {
        git::run_with_input(repo, args, input)
    }

    fn run_with_input_raw(
        &self,
        repo: &Path,
        args: &[&str],
        input: &[u8],
    ) -> Result<Vec<u8>, String> {
        git::run_with_input_raw(repo, args, input)
    }

    fn run_with_input_env(
        &self,
        repo: &Path,
        args: &[&str],
        input: &[u8],
        env: &[(&str, &str)],
    ) -> Result<String, String> {
        git::run_with_input_env(repo, args, input, env)
    }

    fn run_status(&self, repo: &Path, args: &[&str]) -> Result<(i32, String), String> {
        git::run_status(repo, args)
    }

    fn run_progress_cancel(
        &self,
        repo: &Path,
        args: &[&str],
        on_line: &mut dyn FnMut(&str),
        cancel: &AtomicBool,
    ) -> Result<(), String> {
        git::run_progress_cancel(repo, args, on_line, cancel)
    }

    fn run(&self, repo: &Path, args: &[&str]) -> Result<String, String> {
        git::run(repo, args)
    }
}

/// One repository: cheap to clone, and clones share what was looked up.
#[derive(Clone)]
pub struct RepoCtx {
    path: PathBuf,
    git: Arc<dyn GitRunner>,
    git_dir: Arc<Mutex<Option<PathBuf>>>,
    shared: Shared,
    /// See [`RepoCtx::cache`].
    cache: Db,
    /// See [`RepoCtx::interactive`].
    interactive: bool,
}

impl RepoCtx {
    /// The repository at `path`, run with the real git, sharing nothing with other contexts.
    /// The app's contexts come from [`Contexts`].
    pub fn open(path: impl Into<PathBuf>) -> Self {
        Self::with_runner(path, Arc::new(GitCli))
    }

    /// The repository at `path`, run with `git`.
    pub fn with_runner(path: impl Into<PathBuf>, git: Arc<dyn GitRunner>) -> Self {
        Self {
            path: path.into(),
            git,
            git_dir: Arc::default(),
            shared: Shared::default(),
            cache: Db::default(),
            interactive: false,
        }
    }

    /// This repository for the work of something the user clicked: the credential manager may
    /// show its sign-in window. Without it a missing sign-in is only reported.
    pub fn interactive(&self) -> Self {
        Self {
            interactive: true,
            ..self.clone()
        }
    }

    /// Whether a sign-in window may be shown.
    pub fn is_interactive(&self) -> bool {
        self.interactive
    }

    /// The same runner and shared state in another folder: a linked worktree, or a repository
    /// just made. It looks up its own git dir and state folder.
    pub fn at(&self, folder: impl Into<PathBuf>) -> Self {
        Self {
            shared: self.shared.clone(),
            cache: self.cache.clone(),
            interactive: self.interactive,
            ..Self::with_runner(folder, self.git.clone())
        }
    }

    /// The service state of type `T`, the same one for every context of the app (see
    /// [`Shared`]).
    pub fn shared<T: Default + Send + Sync + 'static>(&self) -> Arc<T> {
        self.shared.get()
    }

    /// The app's `cache.db`: what the forges and remotes last said. A context made on its own
    /// ([`RepoCtx::open`]) has one in memory.
    pub fn cache(&self) -> &Db {
        &self.cache
    }

    /// The work tree (or bare repository) folder.
    pub fn path(&self) -> &Path {
        &self.path
    }

    /// `git <args>` in this repository: stdout as text.
    pub fn run(&self, args: &[&str]) -> Result<String, String> {
        self.git.run(&self.path, args)
    }

    /// Raw stdout.
    pub fn run_raw(&self, args: &[&str]) -> Result<Vec<u8>, String> {
        self.git.run_raw(&self.path, args)
    }

    /// With extra environment variables.
    pub fn run_env(&self, args: &[&str], env: &[(&str, &str)]) -> Result<String, String> {
        self.git.run_env(&self.path, args, env)
    }

    /// With `input` on stdin.
    pub fn run_with_input(&self, args: &[&str], input: &[u8]) -> Result<String, String> {
        self.git.run_with_input(&self.path, args, input)
    }

    /// With `input` on stdin: raw stdout (`git cat-file --batch`).
    pub fn run_with_input_raw(&self, args: &[&str], input: &[u8]) -> Result<Vec<u8>, String> {
        self.git.run_with_input_raw(&self.path, args, input)
    }

    /// With `input` on stdin and extra environment variables (author identity for
    /// `git commit-tree`).
    pub fn run_with_input_env(
        &self,
        args: &[&str],
        input: &[u8],
        env: &[(&str, &str)],
    ) -> Result<String, String> {
        self.git.run_with_input_env(&self.path, args, input, env)
    }

    /// Passing each progress line to `on_line` (clones, fetches); stops when `cancel` becomes
    /// true, failing with [`git::CANCELLED`].
    pub fn run_progress_cancel(
        &self,
        args: &[&str],
        on_line: &mut dyn FnMut(&str),
        cancel: &AtomicBool,
    ) -> Result<(), String> {
        self.git
            .run_progress_cancel(&self.path, args, on_line, cancel)
    }

    /// `(exit code, stdout)`, where exit code 1 is not an error.
    pub fn run_status(&self, args: &[&str]) -> Result<(i32, String), String> {
        self.git.run_status(&self.path, args)
    }

    /// Like [`run`](Self::run), but a failing command yields `None`.
    pub fn try_run(&self, args: &[&str]) -> Option<String> {
        self.run(args).ok()
    }

    /// The repository's own git dir, absolute (a linked worktree's, not the shared one).
    /// Asked once, and again when it is gone (the repository was deleted and made again).
    pub fn git_dir(&self) -> Result<PathBuf, String> {
        let known = self.git_dir.lock().unwrap_or_else(|e| e.into_inner()).clone();
        if let Some(dir) = known.filter(|d| d.is_dir()) {
            return Ok(dir);
        }
        let dir = PathBuf::from(self.run(&["rev-parse", "--absolute-git-dir"])?.trim());
        *self.git_dir.lock().unwrap_or_else(|e| e.into_inner()) = Some(dir.clone());
        Ok(dir)
    }

    /// `<git dir>/git-manager`, where undo, the archive and a pending operation live; created if
    /// needed (on every call, in case it was deleted).
    pub fn state_dir(&self) -> Result<PathBuf, String> {
        let dir = self.git_dir()?.join("git-manager");
        std::fs::create_dir_all(&dir).map_err(|e| e.to_string())?;
        Ok(dir)
    }

    /// The full hash `what` resolves to; `None` when it does not resolve.
    pub fn rev(&self, what: &str) -> Option<String> {
        self.try_run(&["rev-parse", "--verify", "--quiet", what])
            .map(|s| s.trim().to_string())
    }

    /// The commit `what` names, tags peeled; `None` when it names no commit.
    pub fn commit_of(&self, what: &str) -> Option<String> {
        self.rev(&format!("{what}^{{commit}}"))
    }

    /// The tip of the local branch `name`, or an error naming it.
    pub fn branch_tip(&self, name: &str) -> Result<String, String> {
        self.rev(&format!("refs/heads/{name}"))
            .ok_or_else(|| format!("{name} is not a local branch."))
    }

    /// Whether commit `a` is an ancestor of `b`, or the same commit. An error only when git
    /// cannot answer (a name that is no commit, git missing).
    pub fn is_ancestor(&self, a: &str, b: &str) -> Result<bool, String> {
        Ok(self.run_status(&["merge-base", "--is-ancestor", a, b])?.0 == 0)
    }

    /// A commit's subject line; empty when it cannot be read.
    pub fn subject(&self, hash: &str) -> String {
        self.try_run(&["log", "-1", "--format=%s", hash])
            .map(|s| s.trim().to_string())
            .unwrap_or_default()
    }
}

/// The app's contexts: one per repository, made the first time and then shared, so what it
/// looked up is looked up once per session. All of them share the services' state. Clones are
/// the same registry; [`AppServices`](crate::services::AppServices) and the queue hold one.
#[derive(Clone, Default)]
pub struct Contexts {
    open: Arc<Mutex<HashMap<PathBuf, RepoCtx>>>,
    shared: Shared,
    cache: Db,
}

impl Contexts {
    /// Contexts that keep copies of what the forges and remotes say in `cache`. The default
    /// ones forget them with the app.
    pub fn new(cache: Db) -> Self {
        Self {
            cache,
            ..Self::default()
        }
    }

    /// The context of the repository at `path`.
    pub fn get(&self, path: impl AsRef<Path>) -> RepoCtx {
        let path = path.as_ref();
        self.open
            .lock()
            .unwrap_or_else(|e| e.into_inner())
            .entry(path.to_path_buf())
            .or_insert_with(|| self.new_at(path))
            .clone()
    }

    /// A context for git calls that need no repository (`git --version`, `git ls-remote <url>`,
    /// `git credential`), in the temp folder.
    pub fn anywhere(&self) -> RepoCtx {
        self.new_at(std::env::temp_dir())
    }

    fn new_at(&self, path: impl Into<PathBuf>) -> RepoCtx {
        RepoCtx {
            shared: self.shared.clone(),
            cache: self.cache.clone(),
            ..RepoCtx::open(path)
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::checks::test_git::sh;
    use std::sync::Mutex;

    /// Answers every command with `answer` and keeps what it was asked.
    struct Recorder {
        answer: String,
        calls: Mutex<Vec<(PathBuf, Vec<String>)>>,
    }

    impl Recorder {
        fn new(answer: &str) -> Arc<Self> {
            Arc::new(Self {
                answer: answer.into(),
                calls: Mutex::default(),
            })
        }

        fn calls(&self) -> Vec<(PathBuf, Vec<String>)> {
            self.calls.lock().unwrap().clone()
        }
    }

    impl GitRunner for Recorder {
        fn run_raw(&self, repo: &Path, args: &[&str]) -> Result<Vec<u8>, String> {
            let args = args.iter().map(|a| a.to_string()).collect();
            self.calls.lock().unwrap().push((repo.to_path_buf(), args));
            Ok(self.answer.clone().into_bytes())
        }

        fn run_env(
            &self,
            repo: &Path,
            args: &[&str],
            _: &[(&str, &str)],
        ) -> Result<String, String> {
            self.run(repo, args)
        }

        fn run_with_input(&self, repo: &Path, args: &[&str], _: &[u8]) -> Result<String, String> {
            self.run(repo, args)
        }

        fn run_status(&self, repo: &Path, args: &[&str]) -> Result<(i32, String), String> {
            self.run(repo, args).map(|out| (0, out))
        }

        fn run_with_input_raw(
            &self,
            repo: &Path,
            args: &[&str],
            _: &[u8],
        ) -> Result<Vec<u8>, String> {
            self.run_raw(repo, args)
        }

        fn run_with_input_env(
            &self,
            repo: &Path,
            args: &[&str],
            _: &[u8],
            _: &[(&str, &str)],
        ) -> Result<String, String> {
            self.run(repo, args)
        }

        fn run_progress_cancel(
            &self,
            repo: &Path,
            args: &[&str],
            _: &mut dyn FnMut(&str),
            _: &AtomicBool,
        ) -> Result<(), String> {
            self.run(repo, args).map(|_| ())
        }
    }

    #[test]
    fn commands_go_to_the_runner_with_the_repository() {
        let git = Recorder::new("main\n");
        let ctx = RepoCtx::with_runner("/work/repo", git.clone());
        assert_eq!(ctx.run(&["branch", "--show-current"]).unwrap(), "main\n");
        assert_eq!(ctx.try_run(&["status"]).as_deref(), Some("main\n"));
        assert_eq!(
            git.calls(),
            vec![
                (
                    PathBuf::from("/work/repo"),
                    vec!["branch".into(), "--show-current".into()]
                ),
                (PathBuf::from("/work/repo"), vec!["status".into()]),
            ]
        );
    }

    #[test]
    fn the_git_dir_is_asked_once_and_shared_by_clones() {
        // Any folder that exists.
        let there = std::env::temp_dir();
        let git = Recorder::new(&format!("{}\n", there.display()));
        let ctx = RepoCtx::with_runner("/work/repo", git.clone());
        let copy = ctx.clone();
        assert_eq!(ctx.git_dir().unwrap(), there);
        assert_eq!(copy.git_dir().unwrap(), there);
        assert_eq!(git.calls().len(), 1);
    }

    #[test]
    fn a_git_dir_that_is_gone_is_asked_for_again() {
        let git = Recorder::new("/work/no-such-repo/.git\n");
        let ctx = RepoCtx::with_runner("/work/no-such-repo", git.clone());
        ctx.git_dir().unwrap();
        ctx.git_dir().unwrap();
        assert_eq!(git.calls().len(), 2);
    }

    #[test]
    fn a_repository_gets_one_context_and_all_share_the_services_state() {
        let contexts = Contexts::default();
        let (a, again) = (contexts.get("/work/a"), contexts.get("/work/a"));
        let b = contexts.clone().get("/work/b");
        assert_eq!(a.path(), again.path());
        assert!(Arc::ptr_eq(&a.git_dir, &again.git_dir));
        assert!(!Arc::ptr_eq(&a.git_dir, &b.git_dir));
        *a.shared::<Mutex<u8>>().lock().unwrap() = 7;
        for ctx in [&b, &a.at("/work/c"), &contexts.anywhere()] {
            assert_eq!(*ctx.shared::<Mutex<u8>>().lock().unwrap(), 7);
        }
        let alone = RepoCtx::open("/work/a");
        assert_eq!(*alone.shared::<Mutex<u8>>().lock().unwrap(), 0);
    }

    #[test]
    fn the_state_dir_is_in_the_git_dir() {
        let dir = std::env::temp_dir().join(format!("git-manager-repo-ctx-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).unwrap();
        sh(&dir, &["init", "-q", "-b", "main"]);
        let ctx = RepoCtx::open(&dir);
        assert_eq!(ctx.state_dir().unwrap(), dir.join(".git/git-manager"));
        assert!(ctx.state_dir().unwrap().is_dir());
        assert_eq!(ctx.git_dir().unwrap(), dir.join(".git"));
        let _ = std::fs::remove_dir_all(&dir);
    }
}
