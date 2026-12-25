//! Running the repository's own test or build command on a commit (M47), without touching the
//! work tree: the commit is checked out in a folder the app manages, one per repository, and the
//! command runs there. The folder stays, so installed packages and build results are there the next
//! time. [`checks`] keeps how a command went per commit, and [`bisect`] finds the first commit it
//! fails on.
//!
//! A command with `{test}` in it runs once for every test file, and what each one ran is kept as
//! evidence for the commit split (see [`coverage`]). [`guard`] looks at every command first.

pub mod bisect;
pub mod checks;
pub mod coverage;
pub mod guard;
mod lcov;

use std::collections::HashMap;
use std::io::Read;
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::mpsc::{RecvTimeoutError, channel};
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};

use serde::Serialize;

use crate::core::git;
use crate::core::repo_ctx::RepoCtx;
use crate::core::store::repo_key;
use crate::services::changes::reading::is_test;
use crate::services::changes::symbols;

/// Stands for a test file in a command.
const TEST: &str = "{test}";
/// Output kept for the answer, in bytes; the end says what went wrong.
const KEPT: usize = 64 * 1024;
/// Output is passed on this often.
const EVERY: Duration = Duration::from_millis(100);
/// The folder with the managed worktrees, in the app's cache folder.
const FOLDER: &str = "runs";
/// At most this many folders per repository, for commits checked next to each other.
pub const MOST_AT_ONCE: usize = 4;

/// How a command on a commit went.
#[derive(Serialize, Debug, Clone, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct Outcome {
    /// It ended with exit code 0; with `{test}`, every time.
    pub passed: bool,
    /// The exit code of the last command that failed, else 0; None when a signal ended it.
    pub code: Option<i32>,
    /// How long it took.
    pub seconds: f64,
    /// The end of what it printed.
    pub output: String,
    /// The test files that failed, for a command with `{test}`.
    pub failed: Vec<String>,
    /// Test files whose coverage was read.
    pub covered: usize,
}

/// What a running command tells the window.
#[derive(Serialize, Debug, Clone, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct Progress {
    /// What it printed since the last time.
    pub text: String,
    /// The test file it is on, counted from 1, and how many there are; 0 without `{test}`.
    pub test: usize,
    /// See `test`.
    pub tests: usize,
}

/// The commands that run now: a flag per repository that stops its command.
#[derive(Default)]
struct Running(Mutex<HashMap<String, Arc<AtomicBool>>>);

/// Takes a repository off [`Running`] when its command is over.
struct Slot {
    all: Arc<Running>,
    key: String,
    stop: Arc<AtomicBool>,
}

impl Slot {
    fn take(ctx: &RepoCtx, key: &str) -> Result<Slot, String> {
        let all = ctx.shared::<Running>();
        let stop = Arc::new(AtomicBool::new(false));
        {
            let mut running = all.0.lock().unwrap_or_else(|e| e.into_inner());
            if running.contains_key(key) {
                return Err("A command is already running on a commit of this repository.".into());
            }
            running.insert(key.to_string(), stop.clone());
        }
        Ok(Slot { all, key: key.to_string(), stop })
    }
}

impl Drop for Slot {
    fn drop(&mut self) {
        self.all.0.lock().unwrap_or_else(|e| e.into_inner()).remove(&self.key);
    }
}

/// How a repository is named here: by its shared git dir, the same from all its worktrees.
pub(crate) fn key(ctx: &RepoCtx) -> Result<String, String> {
    let dir = ctx.run(&["rev-parse", "--path-format=absolute", "--git-common-dir"])?;
    Ok(repo_key(Path::new(dir.trim())))
}

/// The managed folder of the repository `key`; `place` counts from 0, for running at the same time.
fn folder(ctx: &RepoCtx, key: &str, place: usize) -> PathBuf {
    let name: String = key
        .trim_end_matches("/.git")
        .rsplit('/')
        .next()
        .unwrap_or("repository")
        .chars()
        .map(|c| if c.is_alphanumeric() || "-_.".contains(c) { c } else { '-' })
        .collect();
    let id = crate::services::changes::engine::id_of(&[key]);
    let base = ctx.cache().folder().unwrap_or_else(|| std::env::temp_dir().join("git-manager"));
    let more = if place == 0 { String::new() } else { format!("-{}", place + 1) };
    base.join(FOLDER).join(format!("{name}-{id}{more}"))
}

/// Whether a worktree is one of the managed folders, which the lists of worktrees leave out.
pub fn is_managed(ctx: &RepoCtx, worktree: &str) -> bool {
    let base = ctx.cache().folder().unwrap_or_else(|| std::env::temp_dir().join("git-manager"));
    let folder = base.join(FOLDER);
    let within = |dir: &Path| repo_key(Path::new(worktree)).starts_with(&format!("{}/", repo_key(dir)));
    // Git lists the real path, also when the cache folder is reached through a link.
    within(&folder) || folder.canonicalize().is_ok_and(|real| within(&real))
}

/// Check `commit` out in the managed folder, making it when it is not there. Files git ignores
/// (installed packages, build results) stay from the last time; everything else is as committed.
fn check_out(ctx: &RepoCtx, dir: &Path, commit: &str) -> Result<(), String> {
    let _lane = ctx.write_lane();
    // The repository's own hooks are for its work tree.
    const QUIET: [&str; 2] = ["-c", "core.hooksPath=/dev/null"];
    let here = ctx.at(dir);
    let ours = dir.join(".git").is_file() && key(&here).ok() == key(ctx).ok();
    if ours {
        let mut args = QUIET.to_vec();
        args.extend(["checkout", "--quiet", "--force", "--detach", commit]);
        here.run(&args)?;
        here.run(&["clean", "-ffdq"])?;
        return Ok(());
    }
    if dir.exists() {
        std::fs::remove_dir_all(dir).map_err(|e| format!("Could not empty {}: {e}", dir.display()))?;
    }
    if let Some(parent) = dir.parent() {
        std::fs::create_dir_all(parent).map_err(|e| e.to_string())?;
    }
    let path = dir.to_string_lossy();
    let mut args = QUIET.to_vec();
    // Forced: git may still have the folder on record although it is gone.
    args.extend(["worktree", "add", "--quiet", "--force", "--detach", &path, commit]);
    ctx.run(&args)?;
    Ok(())
}

/// The command through the system's shell, in `dir`.
fn shell(command: &str, dir: &Path) -> Command {
    #[cfg(windows)]
    let mut c = {
        use std::os::windows::process::CommandExt;
        let mut c = Command::new("cmd");
        // As typed: cmd does its own reading of quotes. By itself it would end with 1 for a command
        // that does not exist, like for one that failed; `exit` hands on its 9009.
        c.raw_arg(format!("/D /S /C \"{command} & call exit %^errorlevel%\"")).creation_flags(0x0800_0000);
        c
    };
    #[cfg(unix)]
    let mut c = {
        use std::os::unix::process::CommandExt;
        let mut c = Command::new("sh");
        c.args(["-c", command]).process_group(0);
        c
    };
    c.current_dir(dir)
        // Test tools watch for changes unless they run in CI.
        .env("CI", "1")
        .stdin(Stdio::null())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped());
    // Git variables of the app's own start would point the command at another repository.
    for (name, _) in std::env::vars_os().filter(|(n, _)| n.to_string_lossy().starts_with("GIT_")) {
        c.env_remove(name);
    }
    c
}

/// Run one command to its end, passing its output on. Gives its exit code; an error when it could
/// not start or was stopped.
fn execute(command: &str, dir: &Path, stop: &AtomicBool, tell: &mut dyn FnMut(String)) -> Result<Option<i32>, String> {
    let mut child = shell(command, dir).spawn().map_err(|e| format!("The command could not start: {e}"))?;
    let (to, from) = channel::<Vec<u8>>();
    let pipes: [Option<Box<dyn Read + Send>>; 2] = [
        child.stdout.take().map(|p| Box::new(p) as Box<dyn Read + Send>),
        child.stderr.take().map(|p| Box::new(p) as Box<dyn Read + Send>),
    ];
    for mut pipe in pipes.into_iter().flatten() {
        let to = to.clone();
        std::thread::spawn(move || {
            let mut buf = [0u8; 8192];
            while let Ok(n @ 1..) = pipe.read(&mut buf) {
                if to.send(buf[..n].to_vec()).is_err() {
                    break;
                }
            }
        });
    }
    drop(to);
    let mut pending: Vec<u8> = Vec::new();
    let mut told = Instant::now();
    let mut ended: Option<Instant> = None;
    loop {
        let over = match from.recv_timeout(EVERY) {
            Ok(bytes) => {
                pending.extend(bytes);
                false
            }
            Err(RecvTimeoutError::Timeout) => false,
            Err(RecvTimeoutError::Disconnected) => true,
        };
        if stop.load(Ordering::Relaxed) {
            git::kill_tree(&mut child);
            let _ = child.wait();
            return Err(git::CANCELLED.into());
        }
        // Something it started and left running keeps the pipes open; its own end is enough.
        if ended.is_none() && matches!(child.try_wait(), Ok(Some(_))) {
            ended = Some(Instant::now());
        }
        let over = over || ended.is_some_and(|t| t.elapsed() > Duration::from_secs(1));
        if !pending.is_empty() && (over || told.elapsed() >= EVERY) {
            // A character cut in two waits for its other half.
            let whole = match std::str::from_utf8(&pending) {
                Err(e) if e.error_len().is_none() && !over => e.valid_up_to(),
                _ => pending.len(),
            };
            let text: Vec<u8> = pending.drain(..whole).collect();
            tell(plain(&String::from_utf8_lossy(&text)));
            told = Instant::now();
        }
        if over {
            break;
        }
    }
    child.wait().map(|s| s.code()).map_err(|e| e.to_string())
}

/// Text without the escape codes for colours and the cursor.
fn plain(text: &str) -> String {
    let mut out = String::with_capacity(text.len());
    let mut chars = text.chars();
    while let Some(c) = chars.next() {
        if c != '\u{1b}' {
            out.push(c);
            continue;
        }
        if chars.next() == Some('[') {
            chars.by_ref().find(|c| c.is_ascii_alphabetic());
        }
    }
    out.replace("\r\n", "\n")
}

/// The last `max` bytes of a text, from the start of a line.
fn tail(text: &str, max: usize) -> &str {
    if text.len() <= max {
        return text;
    }
    let from = (text.len() - max..text.len()).find(|&i| text.is_char_boundary(i)).unwrap_or(text.len());
    let rest = &text[from..];
    rest.find('\n').map_or(rest, |i| &rest[i + 1..])
}

/// A path as an argument of the shell.
fn quoted(path: &str) -> String {
    let harmless = |c: char| c.is_alphanumeric() || "/._-+@".contains(c);
    if path.chars().all(harmless) {
        return path.to_string();
    }
    if cfg!(windows) { format!("\"{path}\"") } else { format!("'{}'", path.replace('\'', r"'\''")) }
}

/// Run `command` on `commit` in the managed folder and wait for it; `on_progress` gets what it
/// prints. The checked-out branch, the index and the work tree are not touched.
pub fn run(
    ctx: &RepoCtx,
    commit: &str,
    command: &str,
    on_progress: &mut dyn FnMut(Progress),
) -> Result<Outcome, String> {
    let command = guard::allowed(command)?;
    let hash = ctx.commit_of(commit).ok_or_else(|| format!("{commit} is not a commit."))?;
    run_in(ctx, &Session::open(ctx)?, 0, &hash, command, on_progress)
}

const NO_COMMAND: &str = "Type the command to run.";

/// The repository's turn to run commands on its commits: nobody else runs one until it is dropped,
/// and [`stop`] ends all of it.
pub(crate) struct Session {
    slot: Slot,
}

impl Session {
    pub(crate) fn open(ctx: &RepoCtx) -> Result<Self, String> {
        Ok(Self { slot: Slot::take(ctx, &key(ctx)?)? })
    }

    /// The name of its repository (see [`key`]).
    fn key(&self) -> &str {
        &self.slot.key
    }

    fn stopped(&self) -> bool {
        self.slot.stop.load(Ordering::Relaxed)
    }

    /// End what runs in it.
    fn stop(&self) {
        self.slot.stop.store(true, Ordering::Relaxed);
    }

    /// Check a commit out in the managed folder, for looking at its files; gives the folder.
    fn files(&self, ctx: &RepoCtx, commit: &str) -> Result<PathBuf, String> {
        let dir = folder(ctx, self.key(), 0);
        check_out(ctx, &dir, commit)?;
        Ok(dir)
    }
}

/// [`run`] in the managed folder `place`; `hash` is a full hash.
fn run_in(
    ctx: &RepoCtx,
    session: &Session,
    place: usize,
    hash: &str,
    command: &str,
    on_progress: &mut dyn FnMut(Progress),
) -> Result<Outcome, String> {
    let key = session.key();
    let dir = folder(ctx, key, place);
    check_out(ctx, &dir, hash)?;

    let listed = ctx.run(&["-c", "core.quotepath=off", "ls-tree", "-r", "-z", "--name-only", hash])?;
    let files: Vec<String> = listed.split('\0').filter(|p| !p.is_empty()).map(String::from).collect();
    let tests: Vec<Option<&String>> = if command.contains(TEST) {
        let found: Vec<_> = files.iter().filter(|f| is_test(f) && symbols::supported(f)).map(Some).collect();
        if found.is_empty() {
            return Err("This commit has no test files for {test}.".into());
        }
        found
    } else {
        vec![None]
    };

    let started = Instant::now();
    let count = if command.contains(TEST) { tests.len() } else { 0 };
    let mut out = Outcome { passed: true, code: Some(0), seconds: 0.0, output: String::new(), failed: Vec::new(), covered: 0 };
    for (i, test) in tests.into_iter().enumerate() {
        lcov::clear(&dir, &files);
        let line = test.map_or_else(|| command.to_string(), |t| command.replace(TEST, &quoted(t)));
        let mut tell = |text: String| {
            out.output.push_str(&text);
            if out.output.len() > 2 * KEPT {
                out.output = tail(&out.output, KEPT).to_string();
            }
            on_progress(Progress { text, test: if count > 0 { i + 1 } else { 0 }, tests: count });
        };
        if test.is_some() {
            tell(format!("> {line}\n"));
        }
        let code = execute(&line, &dir, &session.slot.stop, &mut tell)?;
        if code != Some(0) {
            out.passed = false;
            out.code = code;
            out.failed.extend(test.cloned());
        }
        if let Some(test) = test
            && let Some(ran) = lcov::read(&dir, &files)
        {
            coverage::save(ctx, key, test, hash, &ran)?;
            out.covered += 1;
        }
    }
    out.seconds = started.elapsed().as_secs_f64();
    out.output = tail(&out.output, KEPT).to_string();
    Ok(out)
}

/// Stop the command that runs on a commit of this repository, if one does.
pub fn stop(ctx: &RepoCtx) -> Result<(), String> {
    let key = key(ctx)?;
    if let Some(flag) = ctx.shared::<Running>().0.lock().unwrap_or_else(|e| e.into_inner()).get(&key) {
        flag.store(true, Ordering::Relaxed);
    }
    Ok(())
}

/// Delete the managed folders with everything installed and built in it. The next run makes it
/// again.
pub fn delete_folder(ctx: &RepoCtx) -> Result<String, String> {
    let key = key(ctx)?;
    let _slot = Slot::take(ctx, &key)?;
    let _lane = ctx.write_lane();
    let mut dirs: Vec<PathBuf> = (0..MOST_AT_ONCE).map(|place| folder(ctx, &key, place)).collect();
    dirs.retain(|d| d.exists());
    if dirs.is_empty() {
        return Ok("There is no folder to delete.".into());
    }
    for dir in &dirs {
        std::fs::remove_dir_all(dir).map_err(|e| format!("Could not delete {}: {e}", dir.display()))?;
    }
    ctx.run(&["worktree", "prune"])?;
    Ok("Deleted the folder commands run in.".into())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn output_is_kept_from_its_end_without_colours() {
        assert_eq!(plain("\u{1b}[32mok\u{1b}[0m 1\r\n"), "ok 1\n");
        assert_eq!(tail("one\ntwo\nthree\n", 9), "three\n");
        assert_eq!(tail("one\n", 9), "one\n");
    }

    #[test]
    fn a_test_file_is_one_argument() {
        assert_eq!(quoted("src/a.test.ts"), "src/a.test.ts");
        assert_eq!(quoted("my tests/a.ts"), if cfg!(windows) { "\"my tests/a.ts\"" } else { "'my tests/a.ts'" });
    }
}
