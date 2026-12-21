//! Running git in tests that set up real repositories.

use std::path::Path;
use std::process::Command;

/// Runs git in `dir` as the test author and returns its output, trimmed. Panics with git's
/// message when it fails.
pub fn sh(dir: &Path, args: &[&str]) -> String {
    sh_env(dir, args, &[])
}

/// [`sh`] with extra environment variables.
pub fn sh_env(dir: &Path, args: &[&str], env: &[(&str, &str)]) -> String {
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
