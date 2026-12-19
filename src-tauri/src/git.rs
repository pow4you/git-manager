//! Thin wrapper around the git CLI. Every repository operation goes through here.
//!
//! Each function builds the same base command (see [`command`]): `git -C <repo>` with fixed
//! `-c` options that keep output stable to parse, and terminal prompts turned off.
//!
//! Every invocation is observed (see [`observe`]): it is logged with its duration and exit
//! code, its output goes to the `trace` level, and it is kept in a short in-memory history
//! ([`history`]) for a future "Git log" panel. Arguments and output are masked with
//! [`crate::redact`] before they are logged or kept, so tokens in URLs or credential output
//! never reach a log file.

use std::collections::VecDeque;
use std::io::Write;
use std::path::{Path, PathBuf};
use std::process::{Command, Output, Stdio};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Mutex, OnceLock};
use std::time::{Duration, Instant};

use serde::Serialize;

use crate::redact;

/// How many finished git invocations [`history`] keeps.
pub const HISTORY_LEN: usize = 1000;

/// How much of a command's output a log record or history entry keeps.
const OUTPUT_KEEP: usize = 4 * 1024;

/// Commands slower than this are logged at `info` even when they only read.
const SLOW: Duration = Duration::from_secs(5);

/// One finished git invocation, as the log and the in-memory history record it. Arguments and
/// output are already masked.
#[derive(Serialize, Clone, Debug, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct GitCall {
    /// When the command started, in milliseconds since the Unix epoch.
    pub started_ms: u64,
    /// How long it ran, in milliseconds.
    pub duration_ms: u64,
    /// The folder it ran in (`git -C`).
    pub repo: String,
    /// The arguments after `git -C <repo> -c …`, joined and masked.
    pub args: String,
    /// The exit code; `None` when git could not be started or was killed by a signal.
    pub exit_code: Option<i32>,
    /// Whether the command changes refs, the index, the work tree or config (see
    /// [`only_reads`]), so the Git log panel can hide plain reads.
    pub changes: bool,
    /// Stderr (and the start of stdout for failures), masked and cut to a few KB.
    pub output: String,
}

/// The history buffer, created on first use.
fn history_store() -> &'static Mutex<VecDeque<GitCall>> {
    static STORE: OnceLock<Mutex<VecDeque<GitCall>>> = OnceLock::new();
    STORE.get_or_init(|| Mutex::new(VecDeque::with_capacity(HISTORY_LEN)))
}

/// The last [`HISTORY_LEN`] git invocations of this session, oldest first.
pub fn history() -> Vec<GitCall> {
    history_store()
        .lock()
        .map(|h| h.iter().cloned().collect())
        .unwrap_or_default()
}

/// The subcommand of an argument list, skipping leading `-c key=value` pairs.
fn subcommand<'a>(args: &[&'a str]) -> &'a str {
    let mut i = 0;
    while i < args.len() && args[i] == "-c" {
        i += 2;
    }
    args.get(i).copied().unwrap_or("")
}

/// Whether a command only reads (logged at `debug`) rather than changes refs, the index, the
/// working tree or config (logged at `info`). Plumbing that writes only objects or a temporary
/// index counts as reading: it changes nothing a user can see.
pub fn only_reads(args: &[&str]) -> bool {
    let has = |flag: &str| args.contains(&flag);
    match subcommand(args) {
        "log" | "show" | "rev-parse" | "rev-list" | "for-each-ref" | "status" | "diff"
        | "diff-tree" | "diff-index" | "cat-file" | "ls-files" | "ls-tree" | "ls-remote"
        | "merge-base" | "merge-tree" | "show-ref" | "describe" | "blame" | "grep"
        | "name-rev" | "shortlog" | "var" | "check-ref-format" | "check-ignore"
        | "count-objects" | "--version" | "version" | "stripspace" | "hash-object"
        | "write-tree" | "read-tree" | "update-index" | "commit-tree" | "mktree" | "credential" => {
            true
        }
        // `symbolic-ref HEAD` reads; `symbolic-ref HEAD refs/heads/x` writes.
        "symbolic-ref" => {
            args.iter()
                .skip_while(|a| **a != "symbolic-ref")
                .skip(1)
                .filter(|a| !a.starts_with('-'))
                .count()
                <= 1
        }
        "worktree" => has("list"),
        "config" => {
            has("--get") || has("--get-all") || has("--get-regexp") || has("--list") || has("-l")
        }
        "remote" => args.len() <= 2 || has("get-url") || has("-v"),
        "branch" => has("--show-current") || has("--list") || has("--format"),
        "stash" => has("list") || has("show"),
        _ => false,
    }
}

/// What one invocation produced, for [`observe`].
struct Observed<'a> {
    /// The exit code, as in [`GitCall::exit_code`].
    exit_code: Option<i32>,
    /// Everything git wrote to stdout.
    stdout: &'a [u8],
    /// Everything git wrote to stderr.
    stderr: &'a [u8],
    /// Set when git could not be started or waited on.
    error: Option<&'a str>,
}

/// Log a finished invocation and add it to the history.
///
/// - spawn failures at `error`;
/// - commands that change something, and slow ones, at `info`; reads at `debug`;
/// - stderr of a failing command with its record; stdout and stderr at `trace`.
fn observe(repo: &Path, args: &[&str], started: (u128, Instant), seen: Observed) {
    let elapsed = started.1.elapsed();
    let ms = elapsed.as_millis();
    let shown = redact::args(args);
    let repo_shown = repo.to_string_lossy();
    let stderr = redact::secrets(String::from_utf8_lossy(seen.stderr).trim());
    let failed = seen.exit_code != Some(0);
    let mut output = redact::truncate(&stderr, OUTPUT_KEEP);
    if let Some(err) = seen.error {
        output = redact::secrets(err);
        log::error!("git {shown} (in {repo_shown}) could not run after {ms} ms: {output}");
    } else {
        let code = seen
            .exit_code
            .map_or_else(|| "signal".to_string(), |c| c.to_string());
        let level = if !only_reads(args) || elapsed >= SLOW {
            log::Level::Info
        } else {
            log::Level::Debug
        };
        if failed && !stderr.is_empty() {
            log::log!(
                level,
                "git {shown} (in {repo_shown}) exit {code} in {ms} ms: {}",
                redact::truncate(&stderr, OUTPUT_KEEP)
            );
        } else {
            log::log!(level, "git {shown} (in {repo_shown}) exit {code} in {ms} ms");
        }
        if log::log_enabled!(log::Level::Trace) {
            let stdout = redact::secrets(&String::from_utf8_lossy(seen.stdout));
            log::trace!(
                "git {shown} stdout ({} bytes): {}",
                seen.stdout.len(),
                redact::truncate(stdout.trim_end(), OUTPUT_KEEP)
            );
            if !stderr.is_empty() && !failed {
                log::trace!("git {shown} stderr: {}", redact::truncate(&stderr, OUTPUT_KEEP));
            }
        }
    }
    let call = GitCall {
        started_ms: started.0 as u64,
        duration_ms: ms as u64,
        repo: repo_shown.into_owned(),
        args: shown,
        exit_code: seen.exit_code,
        changes: !only_reads(args),
        output,
    };
    if let Ok(mut h) = history_store().lock() {
        if h.len() == HISTORY_LEN {
            h.pop_front();
        }
        h.push_back(call);
    }
}

/// The start of an invocation, for [`observe`]: wall clock for the record, monotonic clock for
/// the duration.
fn start() -> (u128, Instant) {
    (crate::logging::now_millis(), Instant::now())
}

/// Observe a finished `output()`/`wait_with_output()` call.
fn observe_output(repo: &Path, args: &[&str], started: (u128, Instant), out: &std::process::Output) {
    observe(
        repo,
        args,
        started,
        Observed {
            exit_code: out.status.code(),
            stdout: &out.stdout,
            stderr: &out.stderr,
            error: None,
        },
    );
}

/// Observe an invocation that failed before git produced a result, and pass the error on.
fn observe_error(repo: &Path, args: &[&str], started: (u128, Instant), error: String) -> String {
    observe(
        repo,
        args,
        started,
        Observed {
            exit_code: None,
            stdout: &[],
            stderr: &[],
            error: Some(&error),
        },
    );
    error
}

// ----- finding git -----

/// The git program found last; a miss is not kept, so Git installed while the app runs is found
/// on the next call.
static PROGRAM: Mutex<Option<PathBuf>> = Mutex::new(None);

/// The file name of the git program.
const GIT_EXE: &str = if cfg!(windows) { "git.exe" } else { "git" };

/// The git program: `git` on PATH, else a usual install that is not on PATH. Apps started from
/// the Start menu, Finder or a desktop launcher often have a shorter PATH than a terminal, and
/// people coming from GitHub Desktop may only have the copy it ships for itself.
pub fn program() -> Option<PathBuf> {
    let mut found = PROGRAM.lock().unwrap_or_else(|e| e.into_inner());
    if found.as_ref().is_none_or(|p| !p.is_file()) {
        *found = find_program();
        if let Some(p) = &*found {
            log::info!("using git at {}", p.display());
        }
    }
    found.clone()
}

/// Look for git again on the next call: after installing or updating it.
pub fn forget_program() {
    *PROGRAM.lock().unwrap_or_else(|e| e.into_inner()) = None;
}

/// Where git is, searched in order: PATH, then the usual install places.
fn find_program() -> Option<PathBuf> {
    let on_path = std::env::var_os("PATH")
        .map(|p| std::env::split_paths(&p).map(|d| d.join(GIT_EXE)).collect::<Vec<_>>())
        .unwrap_or_default();
    on_path
        .into_iter()
        .chain(known_places())
        .find(|p| p.is_file())
}

/// Usual install places of git that may not be on PATH.
#[cfg(windows)]
fn known_places() -> Vec<PathBuf> {
    let env = |k: &str| std::env::var_os(k).map(PathBuf::from);
    let mut out = Vec::new();
    // Git for Windows: for all users, then for this user only.
    for k in ["ProgramFiles", "ProgramW6432", "ProgramFiles(x86)"] {
        if let Some(d) = env(k) {
            out.push(d.join(r"Git\cmd\git.exe"));
        }
    }
    if let Some(local) = env("LOCALAPPDATA") {
        out.push(local.join(r"Programs\Git\cmd\git.exe"));
        // Scoop.
        if let Some(home) = env("USERPROFILE") {
            out.push(home.join(r"scoop\apps\git\current\cmd\git.exe"));
        }
        // GitHub Desktop's own copy, newest version first: app-3.4.9\resources\app\git.
        let desktop = local.join("GitHubDesktop");
        let mut versions: Vec<(Vec<u32>, PathBuf)> = std::fs::read_dir(&desktop)
            .into_iter()
            .flatten()
            .flatten()
            .filter_map(|e| {
                let name = e.file_name().to_string_lossy().into_owned();
                let version = name.strip_prefix("app-")?;
                let parts = version.split('.').map(|n| n.parse().unwrap_or(0)).collect();
                Some((parts, e.path().join(r"resources\app\git\cmd\git.exe")))
            })
            .collect();
        versions.sort_by(|a, b| b.0.cmp(&a.0));
        out.extend(versions.into_iter().map(|(_, p)| p));
    }
    out
}

/// Usual install places of git that may not be on PATH (Homebrew, the system, Nix).
#[cfg(not(windows))]
fn known_places() -> Vec<PathBuf> {
    [
        "/opt/homebrew/bin/git",
        "/usr/local/bin/git",
        "/usr/bin/git",
        "/run/current-system/sw/bin/git",
    ]
    .into_iter()
    .map(PathBuf::from)
    .collect()
}

/// The error when git cannot be started: for a missing git, what to do about it.
fn spawn_error(e: std::io::Error) -> String {
    if e.kind() == std::io::ErrorKind::NotFound {
        NOT_INSTALLED.to_string()
    } else {
        format!("Could not run git: {e}")
    }
}

/// The error when no git is found; the frontend offers the download page on it.
pub const NOT_INSTALLED: &str =
    "Git is not installed, or Git Manager cannot find it. Install it from https://git-scm.com/downloads, then try again.";

/// Whether `err` says git could not be started at all, as opposed to git saying no.
pub fn not_started(err: &str) -> bool {
    err == NOT_INSTALLED || err.starts_with("Could not run git:")
}

/// The base command: `git -C <repo>` with stable-output `-c` options, no terminal prompts and,
/// on Windows, no console window.
fn command(repo: &Path, args: &[&str]) -> Command {
    let mut cmd = Command::new(program().unwrap_or_else(|| PathBuf::from("git")));
    cmd.arg("-C")
        .arg(repo)
        .args([
            "-c",
            "core.quotepath=false",
            "-c",
            "color.ui=never",
            "-c",
            "diff.noprefix=false",
            "-c",
            "diff.mnemonicPrefix=false",
        ])
        .args(args)
        // Never block on a terminal prompt; credential helpers with a GUI still work.
        .env("GIT_TERMINAL_PROMPT", "0")
        // Reads such as `git status` skip the optional index refresh, so they never take
        // `index.lock` from under the IDE or a terminal, and never wake the file watcher.
        .env("GIT_OPTIONAL_LOCKS", "0");
    if browses(args) && !DOWNLOADS.with(|d| d.get()) {
        cmd.env("GIT_NO_LAZY_FETCH", "1");
    }
    #[cfg(windows)]
    {
        use std::os::windows::process::CommandExt;
        const CREATE_NO_WINDOW: u32 = 0x0800_0000;
        cmd.creation_flags(CREATE_NO_WINDOW);
    }
    cmd
}

/// Turn a finished command into stdout, or stderr (else a generic message) as the error.
fn finish(args: &[&str], out: std::process::Output) -> Result<Vec<u8>, String> {
    if out.status.success() {
        Ok(out.stdout)
    } else {
        let err = String::from_utf8_lossy(&out.stderr).trim().to_string();
        Err(if err.is_empty() {
            format!("git {} failed", args.join(" "))
        } else if err.contains(LAZY_FETCH_OFF) {
            format!("{NOT_DOWNLOADED}: {err}")
        } else {
            err
        })
    }
}

/// What git (2.44 and later) says when a read needs an object a partial clone has not
/// downloaded and `GIT_NO_LAZY_FETCH` keeps it from fetching.
const LAZY_FETCH_OFF: &str = "lazy fetching disabled";

/// The start of the error of a read that needs file contents this partial clone has not
/// downloaded; the frontend offers Download (see [`with_downloads`]).
pub const NOT_DOWNLOADED: &str = "not-downloaded";

/// Whether `err` is the error of a read that needs contents not downloaded yet.
pub fn not_downloaded(err: &str) -> bool {
    err.starts_with(NOT_DOWNLOADED)
}

thread_local! {
    /// Set while [`with_downloads`] runs: reads may fetch missing objects.
    static DOWNLOADS: std::cell::Cell<bool> = const { std::cell::Cell::new(false) };
}

/// Run `f` with reads allowed to download what a partial clone is missing (the Download button
/// on "Not downloaded"). Git batches the missing objects of one command into one fetch.
pub fn with_downloads<T>(f: impl FnOnce() -> T) -> T {
    DOWNLOADS.with(|d| d.set(true));
    let out = f();
    DOWNLOADS.with(|d| d.set(false));
    out
}

/// Reads that show history or contents. In a partial clone (`--filter=blob:none`) they run
/// with `GIT_NO_LAZY_FETCH=1`, so browsing never downloads file contents one file at a time
/// behind the user's back (M24 step 6); operations that need contents, such as an in-memory
/// merge, still fetch them.
fn browses(args: &[&str]) -> bool {
    matches!(
        subcommand(args),
        "log" | "show" | "diff" | "diff-tree" | "diff-index" | "cat-file" | "blame" | "grep"
            | "ls-tree" | "rev-list" | "for-each-ref" | "status" | "ls-files" | "name-rev"
            | "shortlog" | "describe"
    )
}

/// How long a command waits for a lock file another program holds: an IDE's or a terminal's
/// `git status` holds `index.lock` for a moment, a fetch holds a ref's lock while it writes it.
const LOCK_WAIT: Duration = Duration::from_secs(5);

/// The start of the line that names a lock file left behind by a git program that stopped
/// (crashed or was killed); the frontend offers to remove it (see [`remove_lock`]).
pub const LOCKED: &str = "locked: ";

/// The lock file of git's "Unable to create '<path>': File exists." error.
fn held_lock(stderr: &str) -> Option<PathBuf> {
    const BEFORE: &str = "Unable to create '";
    let start = stderr.find(BEFORE)? + BEFORE.len();
    let len = stderr[start..].find("': File exists")?;
    let path = &stderr[start..start + len];
    path.ends_with(".lock").then(|| PathBuf::from(path))
}

/// Whether `lock` is gone by `deadline`.
fn released(lock: &Path, deadline: Instant) -> bool {
    while lock.exists() {
        if Instant::now() >= deadline {
            return false;
        }
        std::thread::sleep(Duration::from_millis(50));
    }
    true
}

/// The error for a lock file still there after [`LOCK_WAIT`].
fn left_behind(lock: &Path) -> String {
    format!(
        "Git cannot change this repository: a git program that stopped left its lock file behind.\n{LOCKED}{}",
        lock.display()
    )
}

/// Run one git invocation (`attempt`) and, while it fails on a lock file another program
/// holds, run it again once that program lets go. git takes its locks before it changes
/// anything, so a failed attempt left nothing to undo. A lock still there after [`LOCK_WAIT`]
/// was left by a git program that stopped: the error then says so and names it.
fn waiting_for_locks(attempt: impl Fn() -> Result<Output, String>) -> Result<Output, String> {
    let deadline = Instant::now() + LOCK_WAIT;
    for _ in 0..100 {
        let out = attempt()?;
        if out.status.success() {
            return Ok(out);
        }
        let Some(lock) = held_lock(&String::from_utf8_lossy(&out.stderr)) else {
            return Ok(out);
        };
        if !released(&lock, deadline) {
            return Ok(Output { stderr: left_behind(&lock).into_bytes(), ..out });
        }
    }
    attempt()
}

/// Remove a lock file a git program that stopped left behind (Remove lock file, on an error
/// with [`LOCKED`]). Only a `.lock` file in this repository's git directories, and not one
/// written in the last few seconds: that one belongs to a program still running.
pub fn remove_lock(repo: &Path, lock: &Path) -> Result<(), String> {
    let dirs = run(repo, &["rev-parse", "--path-format=absolute", "--git-dir", "--git-common-dir"])?;
    let inside = |dir: &str| {
        let dir = std::fs::canonicalize(dir.trim()).ok();
        let lock = std::fs::canonicalize(lock).ok();
        matches!((dir, lock), (Some(d), Some(l)) if l.starts_with(&d))
    };
    if lock.extension().is_none_or(|e| e != "lock") || !dirs.lines().any(inside) {
        return Err(format!("{} is not a lock file of this repository.", lock.display()));
    }
    let age = std::fs::metadata(lock)
        .and_then(|m| m.modified())
        .ok()
        .and_then(|t| t.elapsed().ok())
        .unwrap_or_default();
    if age < Duration::from_secs(3) {
        return Err("A git program is using the repository right now. Try again in a moment.".into());
    }
    std::fs::remove_file(lock).map_err(|e| format!("Could not remove {}: {e}", lock.display()))?;
    log::warn!("removed the lock file {} that a git program left behind", lock.display());
    Ok(())
}

/// Run `git -C <repo> <args>` and return raw stdout, or stderr as the error.
pub fn run_raw(repo: &Path, args: &[&str]) -> Result<Vec<u8>, String> {
    let out = waiting_for_locks(|| {
        let started = start();
        let out = command(repo, args)
            .output()
            .map_err(|e| observe_error(repo, args, started, spawn_error(e)))?;
        observe_output(repo, args, started, &out);
        Ok(out)
    })?;
    finish(args, out)
}

/// Run `git -C <repo> <args>` and return stdout as text, or stderr as the error.
pub fn run(repo: &Path, args: &[&str]) -> Result<String, String> {
    run_raw(repo, args).map(|b| String::from_utf8_lossy(&b).into_owned())
}

/// Run git with extra environment variables (editors for `git rebase -i`). Rebase reports
/// conflicts on stdout, so the error carries stdout and stderr together.
pub fn run_env(repo: &Path, args: &[&str], env: &[(&str, &str)]) -> Result<String, String> {
    let out = waiting_for_locks(|| {
        let started = start();
        let out = command(repo, args)
            .envs(env.iter().copied())
            .output()
            .map_err(|e| observe_error(repo, args, started, spawn_error(e)))?;
        observe_output(repo, args, started, &out);
        Ok(out)
    })?;
    let stdout = String::from_utf8_lossy(&out.stdout).into_owned();
    if out.status.success() {
        Ok(stdout)
    } else {
        let stderr = String::from_utf8_lossy(&out.stderr);
        Err(format!("{}\n{}", stdout.trim(), stderr.trim())
            .trim()
            .to_string())
    }
}

/// Run git with `input` on stdin (patches for `git apply`, messages for `git commit -F -`).
pub fn run_with_input(repo: &Path, args: &[&str], input: &[u8]) -> Result<String, String> {
    run_with_input_env(repo, args, input, &[])
}

/// `run_with_input` returning raw stdout (`git cat-file --batch`).
pub fn run_with_input_raw(repo: &Path, args: &[&str], input: &[u8]) -> Result<Vec<u8>, String> {
    let started = start();
    let mut child = command(repo, args)
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .spawn()
        .map_err(|e| observe_error(repo, args, started, spawn_error(e)))?;
    let mut stdin = child.stdin.take().ok_or("no stdin")?;
    let input = input.to_vec();
    // Write on another thread: cat-file answers while reading, and a full stdout pipe would
    // otherwise block both sides.
    let writer = std::thread::spawn(move || stdin.write_all(&input));
    let out = child
        .wait_with_output()
        .map_err(|e| observe_error(repo, args, started, e.to_string()))?;
    let _ = writer.join();
    observe_output(repo, args, started, &out);
    finish(args, out)
}

/// `run_with_input` with extra environment variables (author identity for `git commit-tree`).
pub fn run_with_input_env(
    repo: &Path,
    args: &[&str],
    input: &[u8],
    env: &[(&str, &str)],
) -> Result<String, String> {
    let out = waiting_for_locks(|| {
        let started = start();
        let mut child = command(repo, args)
            .envs(env.iter().copied())
            .stdin(Stdio::piped())
            .stdout(Stdio::piped())
            .stderr(Stdio::piped())
            .spawn()
            .map_err(|e| observe_error(repo, args, started, spawn_error(e)))?;
        child
            .stdin
            .take()
            .ok_or("no stdin")?
            .write_all(input)
            .map_err(|e| observe_error(repo, args, started, e.to_string()))?;
        let out = child
            .wait_with_output()
            .map_err(|e| observe_error(repo, args, started, e.to_string()))?;
        observe_output(repo, args, started, &out);
        Ok(out)
    })?;
    finish(args, out).map(|b| String::from_utf8_lossy(&b).into_owned())
}

/// Run git and return `(exit code, stdout)` without treating a non-zero exit as an error.
/// For commands whose exit code carries meaning, like `git merge-tree` (1 = conflicts).
pub fn run_status(repo: &Path, args: &[&str]) -> Result<(i32, String), String> {
    let out = waiting_for_locks(|| {
        let started = start();
        let out = command(repo, args)
            .output()
            .map_err(|e| observe_error(repo, args, started, spawn_error(e)))?;
        observe_output(repo, args, started, &out);
        Ok(out)
    })?;
    let code = out.status.code().unwrap_or(-1);
    if code > 1 {
        return finish(args, out).map(|_| (code, String::new()));
    }
    Ok((code, String::from_utf8_lossy(&out.stdout).into_owned()))
}

/// Like `run`, but a failing command yields `None` instead of an error.
pub fn try_run(repo: &Path, args: &[&str]) -> Option<String> {
    run(repo, args).ok()
}

// ----- Small reads every module needs -----

/// The full hash `what` resolves to; None when it does not resolve.
pub fn rev(repo: &Path, what: &str) -> Option<String> {
    try_run(repo, &["rev-parse", "--verify", "--quiet", what]).map(|s| s.trim().to_string())
}

/// The commit `what` names, tags peeled; None when it names no commit.
pub fn commit_of(repo: &Path, what: &str) -> Option<String> {
    rev(repo, &format!("{what}^{{commit}}"))
}

/// The tip of the local branch `name`, or an error naming it.
pub fn branch_tip(repo: &Path, name: &str) -> Result<String, String> {
    rev(repo, &format!("refs/heads/{name}")).ok_or_else(|| format!("{name} is not a local branch."))
}

/// Whether commit `a` is an ancestor of `b`, or the same commit. An error only when git cannot
/// answer (a name that is no commit, git missing).
pub fn is_ancestor(repo: &Path, a: &str, b: &str) -> Result<bool, String> {
    Ok(run_status(repo, &["merge-base", "--is-ancestor", a, b])?.0 == 0)
}

/// A commit's subject line; empty when it cannot be read.
pub fn subject(repo: &Path, hash: &str) -> String {
    try_run(repo, &["log", "-1", "--format=%s", hash])
        .map(|s| s.trim().to_string())
        .unwrap_or_default()
}

/// The repository's git directory as an absolute path (a worktree's own, not the shared one).
pub fn git_dir(repo: &Path) -> Result<PathBuf, String> {
    Ok(PathBuf::from(run(repo, &["rev-parse", "--absolute-git-dir"])?.trim()))
}

/// Split git output on a record separator, dropping empty records.
pub fn records(out: &str, sep: char) -> impl Iterator<Item = &str> {
    out.split(sep)
        .map(|r| r.trim_start_matches('\n'))
        .filter(|r| !r.trim().is_empty())
}

/// The error of a command stopped through the `cancel` flag of [`run_progress_cancel`].
pub const CANCELLED: &str = "Stopped.";

/// Run git and pass each progress line on stderr (split on `\r` and `\n`) to `on_line`, for
/// `git clone --progress` and fetches. Returns the last stderr lines as the error when git
/// fails. Stops git when `cancel` becomes true, failing with [`CANCELLED`].
/// A watcher thread checks the flag every 100 ms and kills the process; the helpers git
/// started (`git-remote-https`, `index-pack`) end when their pipes close.
pub fn run_progress_cancel(
    dir: &Path,
    args: &[&str],
    on_line: &mut dyn FnMut(&str),
    cancel: &AtomicBool,
) -> Result<(), String> {
    // A fetch that finds a ref's lock held waits for it, as in `waiting_for_locks`.
    let deadline = Instant::now() + LOCK_WAIT;
    for _ in 0..100 {
        match run_progress_once(dir, args, on_line, cancel) {
            Err(e) => match held_lock(&e) {
                Some(lock) if released(&lock, deadline) => continue,
                Some(lock) => return Err(left_behind(&lock)),
                None => return Err(e),
            },
            ok => return ok,
        }
    }
    run_progress_once(dir, args, on_line, cancel)
}

/// One run of [`run_progress_cancel`].
fn run_progress_once(
    dir: &Path,
    args: &[&str],
    on_line: &mut dyn FnMut(&str),
    cancel: &AtomicBool,
) -> Result<(), String> {
    let started = start();
    let mut cmd = command(dir, args);
    // Its own process group, so Cancel stops git's helpers too (see `kill_tree`).
    #[cfg(unix)]
    std::os::unix::process::CommandExt::process_group(&mut cmd, 0);
    let mut child = cmd
        .stdin(Stdio::null())
        .stdout(Stdio::null())
        .stderr(Stdio::piped())
        .spawn()
        .map_err(|e| observe_error(dir, args, started, spawn_error(e)))?;
    let mut stderr = child.stderr.take().ok_or("no stderr")?;
    let child = Mutex::new(child);
    let done = AtomicBool::new(false);
    let stopped = AtomicBool::new(false);
    std::thread::scope(|scope| {
        scope.spawn(|| {
            while !done.load(Ordering::Relaxed) {
                if cancel.load(Ordering::Relaxed)
                    && !stopped.swap(true, Ordering::Relaxed)
                    && let Ok(mut c) = child.lock()
                {
                    kill_tree(&mut c);
                }
                std::thread::sleep(std::time::Duration::from_millis(100));
            }
        });
        let out = read_progress(dir, args, started, &mut stderr, on_line, &child);
        done.store(true, Ordering::Relaxed);
        match out {
            Err(_) if stopped.load(Ordering::Relaxed) => Err(CANCELLED.to_string()),
            out => out,
        }
    })
}

/// Stop git and the helpers it started (`git-remote-https`, `index-pack`), which hold its
/// stderr open and would keep the progress reader waiting: the process group on Unix, the
/// process tree on Windows.
fn kill_tree(child: &mut std::process::Child) {
    let pid = child.id().to_string();
    #[cfg(unix)]
    let _ = Command::new("kill").args(["-KILL", "--", &format!("-{pid}")]).status();
    #[cfg(windows)]
    {
        use std::os::windows::process::CommandExt;
        let _ = Command::new("taskkill")
            .args(["/T", "/F", "/PID", &pid])
            .creation_flags(0x0800_0000)
            .status();
    }
    let _ = child.kill();
}

/// The reading half of [`run_progress_cancel`]: stderr line by line, then the exit status.
fn read_progress(
    dir: &Path,
    args: &[&str],
    started: (u128, Instant),
    stderr: &mut std::process::ChildStderr,
    on_line: &mut dyn FnMut(&str),
    child: &Mutex<std::process::Child>,
) -> Result<(), String> {
    use std::io::Read;
    let (mut buf, mut line, mut tail) = ([0u8; 4096], Vec::new(), Vec::<String>::new());
    let mut flush = |line: &mut Vec<u8>, tail: &mut Vec<String>| {
        if line.is_empty() {
            return;
        }
        let text = String::from_utf8_lossy(line).trim().to_string();
        line.clear();
        if text.is_empty() {
            return;
        }
        on_line(&text);
        tail.push(text);
        if tail.len() > 8 {
            tail.remove(0);
        }
    };
    loop {
        let n = stderr
            .read(&mut buf)
            .map_err(|e| observe_error(dir, args, started, e.to_string()))?;
        if n == 0 {
            break;
        }
        for &b in &buf[..n] {
            if b == b'\r' || b == b'\n' {
                flush(&mut line, &mut tail);
            } else {
                line.push(b);
            }
        }
    }
    flush(&mut line, &mut tail);
    let status = child
        .lock()
        .map_err(|e| e.to_string())?
        .wait()
        .map_err(|e| observe_error(dir, args, started, e.to_string()))?;
    observe(
        dir,
        args,
        started,
        Observed {
            exit_code: status.code(),
            stdout: &[],
            stderr: tail.join("\n").as_bytes(),
            error: None,
        },
    );
    if status.success() {
        Ok(())
    } else {
        // Progress lines are noise in an error; keep the rest.
        let lines: Vec<&str> = tail
            .iter()
            .map(String::as_str)
            .filter(|l| !l.contains('%'))
            .collect();
        Err(if lines.is_empty() {
            format!("git {} failed", args.join(" "))
        } else {
            lines.join("\n")
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    #[cfg(unix)]
    fn cancel_stops_git_and_its_children() {
        let cancel = AtomicBool::new(false);
        let started = Instant::now();
        std::thread::scope(|s| {
            s.spawn(|| {
                std::thread::sleep(Duration::from_millis(300));
                cancel.store(true, Ordering::Relaxed);
            });
            let out = run_progress_cancel(
                &std::env::temp_dir(),
                &["-c", "alias.wait=!sleep 20", "wait"],
                &mut |_| {},
                &cancel,
            );
            assert_eq!(out, Err(CANCELLED.to_string()));
        });
        assert!(started.elapsed() < Duration::from_secs(5));
    }

    #[test]
    fn tells_reads_from_writes() {
        assert!(only_reads(&["log", "--oneline"]));
        assert!(only_reads(&["-c", "x=y", "rev-parse", "HEAD"]));
        assert!(only_reads(&["config", "--get", "user.name"]));
        assert!(!only_reads(&["config", "user.name", "Me"]));
        assert!(only_reads(&["symbolic-ref", "HEAD"]));
        assert!(only_reads(&["symbolic-ref", "--short", "-q", "HEAD"]));
        assert!(!only_reads(&["symbolic-ref", "HEAD", "refs/heads/x"]));
        assert!(only_reads(&["branch", "--show-current"]));
        assert!(!only_reads(&["branch", "-D", "x"]));
        assert!(!only_reads(&["push", "origin", "main"]));
        assert!(!only_reads(&["commit", "-F", "-"]));
        assert!(only_reads(&["stash", "list"]));
    }

    #[test]
    fn finds_the_lock_git_could_not_take() {
        let err = "fatal: Unable to create 'C:/r/.git/index.lock': File exists.\n\nAnother git process seems to be running";
        assert_eq!(held_lock(err), Some(PathBuf::from("C:/r/.git/index.lock")));
        assert_eq!(held_lock("fatal: not a git repository"), None);
    }

    #[test]
    fn keeps_masked_history_of_calls() {
        let dir = std::env::temp_dir();
        let _ = run(&dir, &["--version"]);
        let _ = run(&dir, &["ls-remote", "https://me:ghp_abcdefghijkl1234@127.0.0.1:1/x"]);
        let calls = history();
        let version = calls.iter().rev().find(|c| c.args == "--version").unwrap();
        assert_eq!(version.exit_code, Some(0));
        let remote = calls.iter().rev().find(|c| c.args.starts_with("ls-remote")).unwrap();
        assert_eq!(remote.args, "ls-remote https://***@127.0.0.1:1/x");
        assert!(!remote.output.contains("ghp_abcdefghijkl1234"));
        assert_ne!(remote.exit_code, Some(0));
    }
}
