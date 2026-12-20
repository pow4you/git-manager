//! A repository as the services see it (backend rework, step 2): its path, the git runner its
//! commands go through, and its git dir and the app's state folder in it, each looked up once.
//!
//! Services take a [`RepoCtx`] instead of a bare path, so a test can hand them a fake
//! [`GitRunner`], and later steps can hang the repository's write lane, read limit and refs
//! fingerprint on it. Modules move over one group at a time in step 3; the `git_calls_without_ctx`
//! rule in `layer_rules.rs` counts the ones still calling `git::` with a path.

// Nothing uses most of it until the services do (step 3); this turns into a warning once they
// all do, which says to remove it.
#![expect(
    dead_code,
    reason = "the services adopt RepoCtx in step 3 of the backend rework"
)]

use std::path::{Path, PathBuf};
use std::sync::{Arc, OnceLock};

use crate::git;

/// Runs git. [`GitCli`] runs the real program through `git.rs`; tests can record or answer
/// calls instead.
pub trait GitRunner: Send + Sync {
    /// `git -C <repo> <args>`: raw stdout, or stderr as the error.
    fn run_raw(&self, repo: &Path, args: &[&str]) -> Result<Vec<u8>, String>;

    /// With extra environment variables. Stdout and stderr together on failure.
    fn run_env(&self, repo: &Path, args: &[&str], env: &[(&str, &str)]) -> Result<String, String>;

    /// With `input` on stdin.
    fn run_with_input(&self, repo: &Path, args: &[&str], input: &[u8]) -> Result<String, String>;

    /// `(exit code, stdout)`, where exit code 1 is not an error.
    fn run_status(&self, repo: &Path, args: &[&str]) -> Result<(i32, String), String>;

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

    fn run_status(&self, repo: &Path, args: &[&str]) -> Result<(i32, String), String> {
        git::run_status(repo, args)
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
    git_dir: Arc<OnceLock<PathBuf>>,
    state_dir: Arc<OnceLock<PathBuf>>,
}

impl RepoCtx {
    /// The repository at `path`, run with the real git.
    pub fn open(path: impl Into<PathBuf>) -> Self {
        Self::with_runner(path, Arc::new(GitCli))
    }

    /// The repository at `path`, run with `git`.
    pub fn with_runner(path: impl Into<PathBuf>, git: Arc<dyn GitRunner>) -> Self {
        Self {
            path: path.into(),
            git,
            git_dir: Arc::default(),
            state_dir: Arc::default(),
        }
    }

    /// Another folder of the same repository (a linked worktree), run with the same git runner.
    /// It looks up its own git dir and state folder.
    pub fn at(&self, folder: impl Into<PathBuf>) -> Self {
        Self::with_runner(folder, self.git.clone())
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

    /// `(exit code, stdout)`, where exit code 1 is not an error.
    pub fn run_status(&self, args: &[&str]) -> Result<(i32, String), String> {
        self.git.run_status(&self.path, args)
    }

    /// Like [`run`](Self::run), but a failing command yields `None`.
    pub fn try_run(&self, args: &[&str]) -> Option<String> {
        self.run(args).ok()
    }

    /// The repository's own git dir, absolute (a linked worktree's, not the shared one).
    /// Asked once.
    pub fn git_dir(&self) -> Result<&Path, String> {
        if let Some(dir) = self.git_dir.get() {
            return Ok(dir);
        }
        let dir = PathBuf::from(self.run(&["rev-parse", "--absolute-git-dir"])?.trim());
        Ok(self.git_dir.get_or_init(|| dir))
    }

    /// `<git dir>/git-manager`, where undo, the archive and a pending operation live; created if
    /// needed, as [`crate::repo_state::state_dir`] does. Where it is is asked once; that it
    /// exists is made sure on every call, in case it was deleted.
    pub fn state_dir(&self) -> Result<&Path, String> {
        let dir = match self.state_dir.get() {
            Some(dir) => dir,
            None => {
                let p = PathBuf::from(
                    self.run(&["rev-parse", "--git-path", "git-manager"])?
                        .trim(),
                );
                let dir = if p.is_absolute() {
                    p
                } else {
                    self.path.join(p)
                };
                self.state_dir.get_or_init(|| dir)
            }
        };
        std::fs::create_dir_all(dir).map_err(|e| e.to_string())?;
        Ok(dir)
    }

    /// The full hash `what` resolves to; `None` when it does not resolve.
    pub fn rev(&self, what: &str) -> Option<String> {
        self.try_run(&["rev-parse", "--verify", "--quiet", what])
            .map(|s| s.trim().to_string())
    }

    /// Whether `other` is a clone of this context, sharing what it looked up.
    pub fn shares_lookups_with(&self, other: &RepoCtx) -> bool {
        Arc::ptr_eq(&self.git_dir, &other.git_dir)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::test_git::sh;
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
        let git = Recorder::new("/work/repo/.git\n");
        let ctx = RepoCtx::with_runner("/work/repo", git.clone());
        let copy = ctx.clone();
        assert_eq!(ctx.git_dir().unwrap(), Path::new("/work/repo/.git"));
        assert_eq!(copy.git_dir().unwrap(), Path::new("/work/repo/.git"));
        assert_eq!(git.calls().len(), 1);
    }

    #[test]
    fn the_state_dir_is_the_one_repo_state_uses() {
        let dir = std::env::temp_dir().join(format!("git-manager-repo-ctx-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).unwrap();
        sh(&dir, &["init", "-q", "-b", "main"]);
        let ctx = RepoCtx::open(&dir);
        let expected = crate::repo_state::state_dir(&dir).unwrap();
        assert_eq!(ctx.state_dir().unwrap(), expected);
        assert!(expected.is_dir());
        assert_eq!(ctx.git_dir().unwrap(), crate::git::git_dir(&dir).unwrap());
        let _ = std::fs::remove_dir_all(&dir);
    }
}
