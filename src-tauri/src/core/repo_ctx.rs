//! A repository as the services see it (backend rework, step 2): its path, the git runner its
//! commands go through, and its git dir and the app's state folder in it, each looked up once.
//!
//! Services take a [`RepoCtx`] instead of a bare path, so a test can hand them a fake
//! [`GitRunner`]. The repository's lanes (see [`crate::core::lanes`]) hang on it too: an action that
//! changes the repository takes its [`write_lane`](RepoCtx::write_lane), and every git call that
//! reads counts against the repository's read limit. The `git_calls_without_ctx` rule in `layer_rules.rs` keeps modules from
//! calling `git::` with a path.

use std::collections::HashMap;
use std::path::{Path, PathBuf};
use std::sync::atomic::AtomicBool;
use std::sync::{Arc, Mutex};

use crate::core::cpu::Cpu;
use crate::core::git::{self, GitCall, GitCli};
use crate::core::lanes::{AllLanes, Lanes, Turn, shared_git_dir};
use crate::core::telling::{self, Listener, Told};
use crate::core::touched::{self, Touched};
use crate::core::shared::Shared;
use crate::core::store::Db;

/// Runs git. [`GitCli`] runs the real program; tests can record or answer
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

    /// With extra environment variables, passing each line on stderr to `on_line`, which answers
    /// whether it was about progress; those are left out of an error.
    fn run_told(
        &self,
        repo: &Path,
        args: &[&str],
        env: &[(&str, &str)],
        on_line: &mut dyn FnMut(&str) -> bool,
    ) -> Result<String, String> {
        let _ = on_line;
        self.run_env(repo, args, env)
    }

    /// Stdout as text.
    fn run(&self, repo: &Path, args: &[&str]) -> Result<String, String> {
        self.run_raw(repo, args)
            .map(|b| String::from_utf8_lossy(&b).into_owned())
    }

    /// Where the git program is, if there is one.
    fn program(&self) -> Option<PathBuf> {
        None
    }

    /// Look for git again on the next call: after installing or updating it.
    fn forget_program(&self) {}

    /// The last [`git::HISTORY_LEN`] invocations of this session, oldest first, masked.
    fn history(&self) -> Vec<GitCall> {
        Vec::new()
    }

    /// The same runner, but its reads may download what a partial clone is missing (the
    /// Download button on "Not downloaded"). `None` when it makes no difference.
    fn downloading(&self) -> Option<Arc<dyn GitRunner>> {
        None
    }
}

/// One repository: cheap to clone, and clones share what was looked up.
#[derive(Clone)]
pub struct RepoCtx {
    path: PathBuf,
    git: Arc<dyn GitRunner>,
    git_dir: Arc<Mutex<Option<PathBuf>>>,
    lanes: Arc<Mutex<Option<Arc<Lanes>>>>,
    shared: Shared,
    /// See [`RepoCtx::cache`].
    cache: Db,
    /// See [`RepoCtx::interactive`].
    interactive: bool,
    /// See [`RepoCtx::downloading`].
    downloads: bool,
    /// See [`RepoCtx::telling`].
    listener: Option<Listener>,
}

impl RepoCtx {
    /// The repository at `path`, run with the real git, sharing nothing with other contexts.
    /// The app's contexts come from [`Contexts`].
    pub fn open(path: impl Into<PathBuf>) -> Self {
        Self::with_runner(path, Arc::new(GitCli::default()))
    }

    /// The repository at `path`, run with `git`.
    pub fn with_runner(path: impl Into<PathBuf>, git: Arc<dyn GitRunner>) -> Self {
        Self {
            path: path.into(),
            git,
            git_dir: Arc::default(),
            lanes: Arc::default(),
            shared: Shared::default(),
            cache: Db::default(),
            interactive: false,
            downloads: false,
            listener: None,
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

    /// This repository for something the user asked to download: with `allow`, reads may fetch
    /// the contents a partial clone is missing. Git batches those of one command into one fetch.
    pub fn downloading(&self, allow: bool) -> Self {
        let mut ctx = self.clone();
        if let Some(git) = self.git.downloading().filter(|_| allow) {
            ctx.git = git;
            ctx.downloads = true;
        }
        ctx
    }

    /// Whether reads may download what a partial clone is missing.
    pub fn is_downloading(&self) -> bool {
        self.downloads
    }

    /// This repository for work the user waits for: `listener` hears how far along it is (see
    /// [`telling`]).
    pub fn telling(&self, listener: Listener) -> Self {
        Self {
            listener: Some(listener),
            ..self.clone()
        }
    }

    /// Say how far along the work is, if someone listens.
    pub fn tell(&self, told: Told) {
        if let Some(listener) = &self.listener {
            listener(told);
        }
    }

    /// The work is at this part (see [`Told::Part`]).
    pub fn tell_part(&self, part: &'static str) {
        self.tell(Told::Part { part, percent: None });
    }

    /// Run a fetch, push or rebase while telling its progress; `None` for other commands and when
    /// nobody listens.
    fn run_telling(&self, args: &[&str], env: &[(&str, &str)]) -> Option<Result<String, String>> {
        self.listener.as_ref()?;
        let command = git::subcommand(args);
        let mut args = args.to_vec();
        match command {
            // Git only shows it in a terminal unless asked.
            "fetch" | "push" => args.insert(args.iter().position(|a| *a == command)? + 1, "--progress"),
            "rebase" => {}
            _ => return None,
        }
        let mut last = None;
        Some(self.git.run_told(&self.path, &args, env, &mut |line| {
            let Some(told) = telling::read(command, line) else {
                return false;
            };
            if last.as_ref() != Some(&told) {
                last = Some(told.clone());
                self.tell(told);
            }
            true
        }))
    }

    /// The runner: where git is, and what it ran.
    pub fn git(&self) -> &dyn GitRunner {
        &*self.git
    }

    /// The same runner and shared state in another folder: a linked worktree, or a repository
    /// just made. It looks up its own git dir and state folder.
    pub fn at(&self, folder: impl Into<PathBuf>) -> Self {
        Self {
            shared: self.shared.clone(),
            cache: self.cache.clone(),
            interactive: self.interactive,
            downloads: self.downloads,
            listener: self.listener.clone(),
            ..Self::with_runner(folder, self.git.clone())
        }
    }

    /// The service state of type `T`, the same one for every context of the app (see
    /// [`Shared`]).
    pub fn shared<T: Default + Send + Sync + 'static>(&self) -> Arc<T> {
        self.shared.get()
    }

    /// Run heavy computing on the app's few threads for it (see [`crate::core::cpu`]). Not for
    /// work that runs git or waits for the network.
    pub fn compute<T: Send>(&self, work: impl FnOnce() -> T + Send) -> T {
        self.shared::<Cpu>().run(work)
    }

    /// The app's `cache.db`: what git, the forges and the remotes last said. A context made on its own
    /// ([`RepoCtx::open`]) has one in memory.
    pub fn cache(&self) -> &Db {
        &self.cache
    }

    /// The work tree (or bare repository) folder.
    pub fn path(&self) -> &Path {
        &self.path
    }

    /// This repository's lanes, which its linked worktrees share.
    fn lanes(&self) -> Arc<Lanes> {
        let mut known = self.lanes.lock().unwrap_or_else(|e| e.into_inner());
        if let Some(lanes) = &*known {
            return lanes.clone();
        }
        let all = self.shared::<AllLanes>();
        match shared_git_dir(&self.path) {
            Some(dir) => known.insert(all.of(dir)).clone(),
            // Not a repository yet; looked up again on the next call.
            None => all.of(self.path.clone()),
        }
    }

    /// Wait for this repository's turn to change something, and keep it until the result is
    /// dropped. Every action that changes refs, the index, the work tree or the config takes it
    /// on its first line; it may call others that do. Not for fetches and pushes: they take
    /// long, so an action takes it after its fetch. When the action is over, what the window
    /// shows is looked at again (see [`touched`]).
    pub fn write_lane(&self) -> Turn {
        let ctx = self.clone();
        let over = move || touched::tell(&ctx, Touched::Changed);
        self.lanes().writes.enter().then(over)
    }

    /// The turn to change something if nothing is changing now: for clean-up that can wait
    /// until next time. Reads do this, so nothing is looked at again after it.
    pub fn try_write_lane(&self) -> Option<Turn> {
        self.lanes().writes.try_enter()
    }

    /// Wait for this repository's turn to fetch, and keep it until the result is dropped.
    pub fn fetch_lane(&self) -> Turn {
        let lanes = self.lanes();
        debug_assert!(
            lanes.fetches.is_mine() || !lanes.writes.is_mine(),
            "take the fetch lane before the write lane, or two threads could wait for each other"
        );
        lanes.fetches.enter()
    }

    /// The turn to fetch if nothing is fetching now.
    pub fn try_fetch_lane(&self) -> Option<Turn> {
        self.lanes().fetches.try_enter()
    }

    /// Run one git call where it belongs: a read counts against the read limit, and a change
    /// needs the write lane. In tests a change outside it fails, so that no action forgets it.
    fn in_lane<T>(&self, args: &[&str], call: impl FnOnce() -> T) -> T {
        let lanes = self.lanes();
        match git::kind(args) {
            git::Kind::Read if !self.downloads => {
                let _place = lanes.reads.enter();
                call()
            }
            git::Kind::Change if !lanes.writes.is_mine() => {
                let shown = crate::core::redact::args(args);
                if cfg!(test) {
                    panic!("git {shown} changes the repository outside its write lane");
                }
                log::warn!("git {shown} ran outside the write lane");
                call()
            }
            git::Kind::Beside if git::talks_to_remote(args) => {
                git::tell_before_network(self, args);
                let done = call();
                if git::moves_refs(args) {
                    touched::tell(self, Touched::Synced);
                }
                done
            }
            _ => call(),
        }
    }

    /// Whether `other` is this repository or one of its worktrees: they share their refs.
    pub fn same_repository(&self, other: &RepoCtx) -> bool {
        Arc::ptr_eq(&self.lanes(), &other.lanes())
    }

    /// `git <args>` in this repository: stdout as text.
    pub fn run(&self, args: &[&str]) -> Result<String, String> {
        self.in_lane(args, || {
            self.run_telling(args, &[]).unwrap_or_else(|| self.git.run(&self.path, args))
        })
    }

    /// Raw stdout.
    pub fn run_raw(&self, args: &[&str]) -> Result<Vec<u8>, String> {
        self.in_lane(args, || self.git.run_raw(&self.path, args))
    }

    /// With extra environment variables.
    pub fn run_env(&self, args: &[&str], env: &[(&str, &str)]) -> Result<String, String> {
        self.in_lane(args, || {
            self.run_telling(args, env).unwrap_or_else(|| self.git.run_env(&self.path, args, env))
        })
    }

    /// With `input` on stdin.
    pub fn run_with_input(&self, args: &[&str], input: &[u8]) -> Result<String, String> {
        self.in_lane(args, || self.git.run_with_input(&self.path, args, input))
    }

    /// With `input` on stdin: raw stdout (`git cat-file --batch`).
    pub fn run_with_input_raw(&self, args: &[&str], input: &[u8]) -> Result<Vec<u8>, String> {
        self.in_lane(args, || self.git.run_with_input_raw(&self.path, args, input))
    }

    /// With `input` on stdin and extra environment variables (author identity for
    /// `git commit-tree`).
    pub fn run_with_input_env(
        &self,
        args: &[&str],
        input: &[u8],
        env: &[(&str, &str)],
    ) -> Result<String, String> {
        self.in_lane(args, || {
            self.git
                .run_with_input_env(&self.path, args, input, env)
        })
    }

    /// Passing each progress line to `on_line` (clones, fetches); stops when `cancel` becomes
    /// true, failing with [`git::CANCELLED`].
    pub fn run_progress_cancel(
        &self,
        args: &[&str],
        on_line: &mut dyn FnMut(&str),
        cancel: &AtomicBool,
    ) -> Result<(), String> {
        self.in_lane(args, || {
            self.git
                .run_progress_cancel(&self.path, args, on_line, cancel)
        })
    }

    /// `(exit code, stdout)`, where exit code 1 is not an error.
    pub fn run_status(&self, args: &[&str]) -> Result<(i32, String), String> {
        self.in_lane(args, || self.git.run_status(&self.path, args))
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
    git: Arc<GitCli>,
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
            ..RepoCtx::with_runner(path, self.git.clone())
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
        // The temp folder may be a link, as on macOS; git gives the real path.
        let real = |p: PathBuf| p.canonicalize().unwrap();
        assert!(ctx.state_dir().unwrap().is_dir());
        assert_eq!(real(ctx.state_dir().unwrap()), real(dir.join(".git/git-manager")));
        assert_eq!(real(ctx.git_dir().unwrap()), real(dir.join(".git")));
        let _ = std::fs::remove_dir_all(&dir);
    }
}
