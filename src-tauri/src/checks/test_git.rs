//! Running git in tests that set up real repositories.

use std::io::{Read, Write};
use std::net::{Shutdown, TcpStream};
use std::path::Path;
use std::process::Command;
use std::sync::{Mutex, MutexGuard};
use std::time::Duration;

/// Held by a test while it points github.com or gitlab.com at a stub (`GIT_MANAGER_GITHUB_API`,
/// `GIT_MANAGER_GITLAB_API`), so that no other test sees that stub.
pub fn forge_api() -> MutexGuard<'static, ()> {
    static TURN: Mutex<()> = Mutex::new(());
    TURN.lock().unwrap_or_else(|e| e.into_inner())
}

/// Runs git in `dir` as the test author and returns its output, trimmed. Panics with git's
/// message when it fails.
pub fn sh(dir: &Path, args: &[&str]) -> String {
    sh_env(dir, args, &[])
}

/// [`sh`] with extra environment variables.
pub fn sh_env(dir: &Path, args: &[&str], env: &[(&str, &str)]) -> String {
    let out = Command::new("git")
        .current_dir(dir)
        // Git would tidy up in the background after a commit, while the test goes on.
        .args(["-c", "maintenance.auto=false"])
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

/// Who commits in a test repository when the app does it. Git makes a name up on some computers and
/// refuses to commit on others, such as GitHub's.
pub fn set_author(dir: &Path) {
    sh(dir, &["config", "user.name", "Test"]);
    sh(dir, &["config", "user.email", "test@example.invalid"]);
}

/// Writes commits and refs from a `git fast-import` stream: far quicker than a commit at a time.
pub fn fast_import(dir: &Path, stream: &str) {
    let path = dir.join(".git").join("fast-import-stream");
    std::fs::write(&path, stream).unwrap();
    let out = Command::new("git")
        .current_dir(dir)
        .args(["fast-import", "--quiet", "--force"])
        .stdin(std::fs::File::open(&path).unwrap())
        .output()
        .unwrap();
    assert!(out.status.success(), "{}", String::from_utf8_lossy(&out.stderr));
}

/// Sends a stub's whole answer and lets the app hang up first. On Windows, a stub that hangs up right
/// after its answer can cut off an app that is still reading it.
pub fn answer(mut stream: TcpStream, text: &str) {
    let _ = stream.write_all(text.as_bytes());
    let _ = stream.shutdown(Shutdown::Write);
    let _ = stream.set_read_timeout(Some(Duration::from_secs(2)));
    let mut rest = [0u8; 1024];
    while matches!(stream.read(&mut rest), Ok(n) if n > 0) {}
}

/// The JSON of a request's body; null for none.
pub fn json_of(body: &str) -> serde_json::Value {
    serde_json::from_str(body).unwrap_or_default()
}

/// Whether git can do it: for what is meant to stop, such as a rebase with conflicts.
pub fn works(dir: &Path, args: &[&str]) -> bool {
    Command::new("git").current_dir(dir).args(args).output().expect("git runs").status.success()
}
