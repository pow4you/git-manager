//! Thin wrapper around the git CLI. Every repository operation goes through here.
//!
//! [`GitCli`] runs it. Each of its methods builds the same base command (`GitCli::command`): `git -C <repo>` with fixed
//! `-c` options that keep output stable to parse, and terminal prompts turned off.
//!
//! Git translates its messages into the user's language, so read ids, exit codes and
//! `--porcelain` output where git has them. The few things it only says in words (the clone's
//! progress, why a push or a lock was refused) are matched in English, which `GitCli::command`
//! asks for.
//!
//! Every invocation is observed (`GitCli::observe`): it is logged with its duration and exit
//! code, its output goes to the `trace` level, and it is kept in a short in-memory history
//! ([`GitRunner::history`]) for the Git log panel. Arguments and output are masked with
//! [`crate::core::redact`] before they are logged or kept, so tokens in URLs or credential output
//! never reach a log file.

use std::collections::VecDeque;
use std::io::Write;
use std::path::{Path, PathBuf};
use std::process::{Command, Output, Stdio};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};

use serde::Serialize;

use crate::core::redact;
use crate::core::repo_ctx::{GitRunner, RepoCtx};

/// How many finished git invocations [`GitRunner::history`] keeps.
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

/// The subcommand of an argument list, skipping leading `-c key=value` pairs.
pub(crate) fn subcommand<'a>(args: &[&'a str]) -> &'a str {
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
        | "diff-tree" | "diff-index" | "range-diff" | "cat-file" | "ls-files" | "ls-tree"
        | "ls-remote"
        | "merge-base" | "merge-tree" | "merge-file" | "show-ref" | "describe" | "blame" | "grep"
        | "name-rev" | "shortlog" | "var" | "check-ref-format" | "check-ignore"
        | "patch-id" | "count-objects" | "fsck" | "--version" | "version" | "stripspace" | "hash-object"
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
        "config" => reads_config(args),
        "sparse-checkout" => has("list"),
        "remote" => args.len() <= 2 || has("get-url") || has("-v"),
        "branch" => has("--show-current") || has("--list") || has("--format"),
        "stash" => has("list") || has("show"),
        _ => false,
    }
}

/// What a git call does to its repository, for its lanes (see [`crate::core::lanes`]).
#[derive(Debug, Clone, Copy, PartialEq)]
pub enum Kind {
    /// Reads it.
    Read,
    /// Changes its refs, index, work tree or config.
    Change,
    /// Talks to a remote, makes a repository, or keeps caches git may write at any time: runs
    /// next to the others.
    Beside,
}

/// Which [`Kind`] of call this is.
pub fn kind(args: &[&str]) -> Kind {
    match subcommand(args) {
        "fetch" | "push" | "ls-remote" | "clone" | "init" | "credential"
        | "credential-manager" | "commit-graph" | "--version" => Kind::Beside,
        _ if only_reads(args) => Kind::Read,
        _ => Kind::Change,
    }
}

/// Whether this [`Kind::Beside`] call may move refs: a fetch or a push.
pub fn moves_refs(args: &[&str]) -> bool {
    matches!(subcommand(args), "fetch" | "push")
}

/// Whether this call signs in to a remote.
pub fn talks_to_remote(args: &[&str]) -> bool {
    matches!(subcommand(args), "fetch" | "push" | "ls-remote" | "clone")
}

type Before = fn(&RepoCtx, &[&str]);

#[derive(Default)]
struct BeforeNetwork(Mutex<Option<Before>>);

/// Call `before` ahead of every call that talks to a remote, from here on.
pub fn before_network(ctx: &RepoCtx, before: Before) {
    *ctx.shared::<BeforeNetwork>().0.lock().unwrap_or_else(|e| e.into_inner()) = Some(before);
}

pub(super) fn tell_before_network(ctx: &RepoCtx, args: &[&str]) {
    let before = *ctx.shared::<BeforeNetwork>().0.lock().unwrap_or_else(|e| e.into_inner());
    if let Some(before) = before {
        before(ctx, args);
    }
}

/// Whether `git config` with these arguments only reads: asked to, or given only a name.
fn reads_config(args: &[&str]) -> bool {
    let asks = |a: &&str| a.starts_with("--get") || matches!(*a, "--list" | "-l");
    let changes = |a: &&str| {
        a.starts_with("--unset") || matches!(*a, "--add" | "--replace-all" | "--edit" | "-e")
    };
    let names = args
        .iter()
        .skip_while(|a| **a != "config")
        .skip(1)
        .filter(|a| !a.starts_with('-'))
        .count();
    args.iter().any(asks) || (names == 1 && !args.iter().any(changes))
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

/// The start of an invocation, for [`observe`]: wall clock for the record, monotonic clock for
/// the duration.
fn start() -> (u128, Instant) {
    (crate::core::logging::now_millis(), Instant::now())
}

// ----- finding git -----

/// The file name of the git program.
const GIT_EXE: &str = if cfg!(windows) { "git.exe" } else { "git" };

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

/// Stdout as text, or stdout and stderr together as the error.
fn text_or_both(out: Output) -> Result<String, String> {
    let stdout = String::from_utf8_lossy(&out.stdout).into_owned();
    if out.status.success() {
        return Ok(stdout);
    }
    let stderr = String::from_utf8_lossy(&out.stderr);
    Err(format!("{}\n{}", stdout.trim(), stderr.trim()).trim().to_string())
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
/// downloaded; the frontend offers Download (see [`GitRunner::downloading`]).
pub const NOT_DOWNLOADED: &str = "not-downloaded";

/// Whether `err` is the error of a read that needs contents not downloaded yet.
pub fn not_downloaded(err: &str) -> bool {
    err.starts_with(NOT_DOWNLOADED)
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

/// A commit's hash as shown: its first 7 characters, as the window's `shortSha`.
pub fn short_sha(hash: &str) -> &str {
    &hash[..hash.len().min(7)]
}

/// The commits of a `git log` whose format is `N` fields that each end with `%x00`. NUL is the one
/// character that no message and no name can hold, so what is in them cannot pass for a field or a
/// commit of its own.
pub fn records<const N: usize>(out: &str) -> impl Iterator<Item = [&str; N]> {
    let mut fields = out.split('\0');
    std::iter::from_fn(move || {
        let mut rec = [""; N];
        for f in &mut rec {
            *f = fields.next()?;
        }
        // Git ends each commit with a newline, which lands before the next one.
        rec[0] = rec[0].trim_start_matches('\n');
        (!rec[0].is_empty()).then_some(rec)
    })
}

/// The error of a command stopped through the `cancel` flag of [`run_progress_cancel`].
pub const CANCELLED: &str = "Stopped.";

/// Stop git and the helpers it started (`git-remote-https`, `index-pack`), which hold its
/// stderr open and would keep the progress reader waiting: the process group on Unix, the
/// process tree on Windows.
pub(crate) fn kill_tree(child: &mut std::process::Child) {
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

/// The git program, as a [`GitRunner`]. Clones share the history and where git is.
#[derive(Clone, Default)]
pub struct GitCli {
    session: Arc<Session>,
    /// Reads may fetch what a partial clone is missing (see [`GitRunner::downloading`]).
    downloads: bool,
}

/// What a [`GitCli`] remembers.
#[derive(Default)]
struct Session {
    /// The last [`HISTORY_LEN`] invocations, oldest first.
    history: Mutex<VecDeque<GitCall>>,
    /// The git program found last; a miss is not kept, so Git installed while the app runs is
    /// found on the next call.
    program: Mutex<Option<PathBuf>>,
}

impl GitCli {
    /// Log a finished invocation and add it to the history.
    ///
    /// - spawn failures at `error`;
    /// - commands that change something, and slow ones, at `info`; reads at `debug`;
    /// - stderr of a failing command with its record; stdout and stderr at `trace`.
    fn observe(&self, repo: &Path, args: &[&str], started: (u128, Instant), seen: Observed) {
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
        if let Ok(mut h) = self.session.history.lock() {
            if h.len() == HISTORY_LEN {
                h.pop_front();
            }
            h.push_back(call);
        }
    }

    /// Observe a finished `output()`/`wait_with_output()` call.
    fn observe_output(&self, repo: &Path, args: &[&str], started: (u128, Instant), out: &std::process::Output) {
        self.observe(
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
    fn observe_error(&self, repo: &Path, args: &[&str], started: (u128, Instant), error: String) -> String {
        self.observe(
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

    /// The base command: `git -C <repo>` with stable-output `-c` options, no terminal prompts and,
    /// on Windows, no console window.
    fn command(&self, repo: &Path, args: &[&str]) -> Command {
        let mut cmd = Command::new(self.program().unwrap_or_else(|| PathBuf::from("git")));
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
                // Conflict resolutions are recorded and used again (services/rewrite/recordings.rs);
                // each still has to be looked at before it is staged.
                "-c",
                "rerere.enabled=true",
                "-c",
                "rerere.autoUpdate=false",
                // A line that starts with `#` is part of a message ("#12 is fixed"), not a comment;
                // git's own notes about conflicts go under a scissors line instead.
                "-c",
                "commit.cleanup=scissors",
            ])
            .args(args)
            // Never block on a terminal prompt; credential helpers with a GUI still work.
            .env("GIT_TERMINAL_PROMPT", "0")
            // Messages in English on every system: some are matched below and in services/. Not
            // `LC_ALL=C`, which would also take UTF-8 away from the hooks git runs.
            .env("LANGUAGE", "en")
            // Reads such as `git status` skip the optional index refresh, so they never take
            // `index.lock` from under the IDE or a terminal, and never wake the file watcher.
            .env("GIT_OPTIONAL_LOCKS", "0");
        // Asking what is here (`cat-file --batch-check`) is no reason to download it.
        let asks = args.iter().any(|a| a.starts_with("--batch-check"));
        if browses(args) && (!self.downloads || asks) {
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

    /// One run of [`run_progress_cancel`].
    fn run_progress_once(
        &self,
        dir: &Path,
        args: &[&str],
        on_line: &mut dyn FnMut(&str),
        cancel: &AtomicBool,
    ) -> Result<(), String> {
        let started = start();
        let mut cmd = self.command(dir, args);
        // Its own process group, so Cancel stops git's helpers too (see `kill_tree`).
        #[cfg(unix)]
        std::os::unix::process::CommandExt::process_group(&mut cmd, 0);
        let mut child = cmd
            .stdin(Stdio::null())
            .stdout(Stdio::null())
            .stderr(Stdio::piped())
            .spawn()
            .map_err(|e| self.observe_error(dir, args, started, spawn_error(e)))?;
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
            let out = self.read_progress(dir, args, started, &mut stderr, on_line, &child);
            done.store(true, Ordering::Relaxed);
            match out {
                Err(_) if stopped.load(Ordering::Relaxed) => Err(CANCELLED.to_string()),
                out => out,
            }
        })
    }

    /// The reading half of [`run_progress_cancel`]: stderr line by line, then the exit status.
    fn read_progress(
        &self,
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
                .map_err(|e| self.observe_error(dir, args, started, e.to_string()))?;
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
            .map_err(|e| self.observe_error(dir, args, started, e.to_string()))?;
        self.observe(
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
}

impl GitRunner for GitCli {
    /// Run `git -C <repo> <args>` and return raw stdout, or stderr as the error.
    fn run_raw(&self, repo: &Path, args: &[&str]) -> Result<Vec<u8>, String> {
        let out = waiting_for_locks(|| {
            let started = start();
            let out = self.command(repo, args)
                .output()
                .map_err(|e| self.observe_error(repo, args, started, spawn_error(e)))?;
            self.observe_output(repo, args, started, &out);
            Ok(out)
        })?;
        finish(args, out)
    }

    /// Run `git -C <repo> <args>` and return stdout as text, or stderr as the error.
    fn run(&self, repo: &Path, args: &[&str]) -> Result<String, String> {
        self.run_raw(repo, args).map(|b| String::from_utf8_lossy(&b).into_owned())
    }

    /// Run git with extra environment variables (editors for `git rebase -i`). Rebase reports
    /// conflicts on stdout, so the error carries stdout and stderr together.
    fn run_env(&self, repo: &Path, args: &[&str], env: &[(&str, &str)]) -> Result<String, String> {
        let out = waiting_for_locks(|| {
            let started = start();
            let out = self.command(repo, args)
                .envs(env.iter().copied())
                .output()
                .map_err(|e| self.observe_error(repo, args, started, spawn_error(e)))?;
            self.observe_output(repo, args, started, &out);
            Ok(out)
        })?;
        text_or_both(out)
    }

    /// `run_env`, passing each line on stderr (split on `\r` and `\n`) to `on_line` as it comes.
    fn run_told(
        &self,
        repo: &Path,
        args: &[&str],
        env: &[(&str, &str)],
        on_line: &mut dyn FnMut(&str) -> bool,
    ) -> Result<String, String> {
        use std::io::{BufReader, Read};
        let on_line = std::cell::RefCell::new(on_line);
        let out = waiting_for_locks(|| {
            let started = start();
            let failed = |e: std::io::Error| self.observe_error(repo, args, started, e.to_string());
            let mut child = self.command(repo, args)
                .envs(env.iter().copied())
                .stdin(Stdio::null())
                .stdout(Stdio::piped())
                .stderr(Stdio::piped())
                .spawn()
                .map_err(|e| self.observe_error(repo, args, started, spawn_error(e)))?;
            let mut stdout = child.stdout.take().ok_or("no stdout")?;
            let stderr = child.stderr.take().ok_or("no stderr")?;
            // Read beside stderr: a full pipe would stop git.
            let printed = std::thread::spawn(move || {
                let mut all = Vec::new();
                stdout.read_to_end(&mut all).map(|_| all)
            });
            let (mut line, mut kept) = (Vec::new(), Vec::new());
            let mut end_line = |line: &mut Vec<u8>| {
                if !(on_line.borrow_mut())(String::from_utf8_lossy(line).trim()) {
                    kept.append(line);
                    kept.push(b'\n');
                }
                line.clear();
            };
            for b in BufReader::new(stderr).bytes() {
                match b.map_err(failed)? {
                    b'\r' | b'\n' => end_line(&mut line),
                    b => line.push(b),
                }
            }
            if !line.is_empty() {
                end_line(&mut line);
            }
            let status = child.wait().map_err(failed)?;
            let stdout = printed.join().map_err(|_| "Could not read what git printed.")?.map_err(failed)?;
            let out = Output { status, stdout, stderr: kept };
            self.observe_output(repo, args, started, &out);
            Ok(out)
        })?;
        text_or_both(out)
    }

    /// Run git with `input` on stdin (patches for `git apply`, messages for `git commit -F -`).
    fn run_with_input(&self, repo: &Path, args: &[&str], input: &[u8]) -> Result<String, String> {
        self.run_with_input_env(repo, args, input, &[])
    }

    /// `run_with_input` returning raw stdout (`git cat-file --batch`).
    fn run_with_input_raw(&self, repo: &Path, args: &[&str], input: &[u8]) -> Result<Vec<u8>, String> {
        let started = start();
        let mut child = self.command(repo, args)
            .stdin(Stdio::piped())
            .stdout(Stdio::piped())
            .stderr(Stdio::piped())
            .spawn()
            .map_err(|e| self.observe_error(repo, args, started, spawn_error(e)))?;
        let mut stdin = child.stdin.take().ok_or("no stdin")?;
        let input = input.to_vec();
        // Write on another thread: cat-file answers while reading, and a full stdout pipe would
        // otherwise block both sides.
        let writer = std::thread::spawn(move || stdin.write_all(&input));
        let out = child
            .wait_with_output()
            .map_err(|e| self.observe_error(repo, args, started, e.to_string()))?;
        let _ = writer.join();
        self.observe_output(repo, args, started, &out);
        finish(args, out)
    }

    /// `run_with_input` with extra environment variables (author identity for `git commit-tree`).
    fn run_with_input_env(
        &self,
        repo: &Path,
        args: &[&str],
        input: &[u8],
        env: &[(&str, &str)],
    ) -> Result<String, String> {
        let out = waiting_for_locks(|| {
            let started = start();
            let mut child = self.command(repo, args)
                .envs(env.iter().copied())
                .stdin(Stdio::piped())
                .stdout(Stdio::piped())
                .stderr(Stdio::piped())
                .spawn()
                .map_err(|e| self.observe_error(repo, args, started, spawn_error(e)))?;
            child
                .stdin
                .take()
                .ok_or("no stdin")?
                .write_all(input)
                .map_err(|e| self.observe_error(repo, args, started, e.to_string()))?;
            let out = child
                .wait_with_output()
                .map_err(|e| self.observe_error(repo, args, started, e.to_string()))?;
            self.observe_output(repo, args, started, &out);
            Ok(out)
        })?;
        finish(args, out).map(|b| String::from_utf8_lossy(&b).into_owned())
    }

    /// Run git and return `(exit code, stdout)` without treating a non-zero exit as an error.
    /// For commands whose exit code carries meaning, like `git merge-tree` (1 = conflicts).
    fn run_status(&self, repo: &Path, args: &[&str]) -> Result<(i32, String), String> {
        let out = waiting_for_locks(|| {
            let started = start();
            let out = self.command(repo, args)
                .output()
                .map_err(|e| self.observe_error(repo, args, started, spawn_error(e)))?;
            self.observe_output(repo, args, started, &out);
            Ok(out)
        })?;
        let code = out.status.code().unwrap_or(-1);
        if code > 1 {
            return finish(args, out).map(|_| (code, String::new()));
        }
        Ok((code, String::from_utf8_lossy(&out.stdout).into_owned()))
    }

    /// Run git and pass each progress line on stderr (split on `\r` and `\n`) to `on_line`, for
    /// `git clone --progress` and fetches. Returns the last stderr lines as the error when git
    /// fails. Stops git when `cancel` becomes true, failing with [`CANCELLED`].
    /// A watcher thread checks the flag every 100 ms and kills the process; the helpers git
    /// started (`git-remote-https`, `index-pack`) end when their pipes close.
    fn run_progress_cancel(
        &self,
        dir: &Path,
        args: &[&str],
        on_line: &mut dyn FnMut(&str),
        cancel: &AtomicBool,
    ) -> Result<(), String> {
        // A fetch that finds a ref's lock held waits for it, as in `waiting_for_locks`.
        let deadline = Instant::now() + LOCK_WAIT;
        for _ in 0..100 {
            match self.run_progress_once(dir, args, on_line, cancel) {
                Err(e) => match held_lock(&e) {
                    Some(lock) if released(&lock, deadline) => continue,
                    Some(lock) => return Err(left_behind(&lock)),
                    None => return Err(e),
                },
                ok => return ok,
            }
        }
        self.run_progress_once(dir, args, on_line, cancel)
    }

    /// The git program: `git` on PATH, else a usual install that is not on PATH. Apps started from
    /// the Start menu, Finder or a desktop launcher often have a shorter PATH than a terminal, and
    /// people coming from GitHub Desktop may only have the copy it ships for itself.
    fn program(&self) -> Option<PathBuf> {
        let mut found = self.session.program.lock().unwrap_or_else(|e| e.into_inner());
        if found.as_ref().is_none_or(|p| !p.is_file()) {
            *found = find_program();
            if let Some(p) = &*found {
                log::info!("using git at {}", p.display());
            }
        }
        found.clone()
    }

    /// Look for git again on the next call: after installing or updating it.
    fn forget_program(&self) {
        *self.session.program.lock().unwrap_or_else(|e| e.into_inner()) = None;
    }

    fn history(&self) -> Vec<GitCall> {
        self.session
            .history
            .lock()
            .map(|h| h.iter().cloned().collect())
            .unwrap_or_default()
    }

    fn downloading(&self) -> Option<Arc<dyn GitRunner>> {
        Some(Arc::new(Self {
            downloads: true,
            ..self.clone()
        }))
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
            let out = GitCli::default().run_progress_cancel(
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
        assert!(only_reads(&["config", "user.name"]));
        assert!(only_reads(&["config", "--bool", "core.sparseCheckout"]));
        assert!(!only_reads(&["config", "user.name", "Me"]));
        assert!(!only_reads(&["config", "--local", "--unset", "user.name"]));
        assert_eq!(kind(&["config", "user.name", "Me"]), Kind::Change);
        assert_eq!(kind(&["status"]), Kind::Read);
        assert_eq!(kind(&["-c", "a=b", "fetch", "origin"]), Kind::Beside);
        assert!(only_reads(&["symbolic-ref", "HEAD"]));
        assert!(only_reads(&["symbolic-ref", "--short", "-q", "HEAD"]));
        assert!(!only_reads(&["symbolic-ref", "HEAD", "refs/heads/x"]));
        assert!(only_reads(&["branch", "--show-current"]));
        assert!(!only_reads(&["branch", "-D", "x"]));
        assert!(!only_reads(&["push", "origin", "main"]));
        assert!(!only_reads(&["commit", "-F", "-"]));
        assert!(only_reads(&["stash", "list"]));
        assert!(only_reads(&["-c", "core.abbrev=40", "range-diff", "a..b", "a..c"]));
    }

    #[test]
    fn git_speaks_english_and_keeps_the_encoding() {
        let cmd = GitCli::default().command(&std::env::temp_dir(), &["status"]);
        let set = |name: &str| cmd.get_envs().find(|(k, _)| *k == name).map(|(_, v)| v);
        assert_eq!(set("LANGUAGE"), Some(Some("en".as_ref())));
        assert_eq!(set("LC_ALL"), None, "hooks keep the user's UTF-8");
    }

    #[test]
    fn finds_the_lock_git_could_not_take() {
        let err = "fatal: Unable to create 'C:/r/.git/index.lock': File exists.\n\nAnother git process seems to be running";
        assert_eq!(held_lock(err), Some(PathBuf::from("C:/r/.git/index.lock")));
        assert_eq!(held_lock("fatal: not a git repository"), None);
    }

    #[test]
    fn keeps_masked_history_of_calls() {
        let (git, dir) = (GitCli::default(), std::env::temp_dir());
        let _ = git.run(&dir, &["--version"]);
        let _ = git.run(&dir, &["ls-remote", "https://me:ghp_abcdefghijkl1234@127.0.0.1:1/x"]);
        let calls = git.history();
        let version = calls.iter().rev().find(|c| c.args == "--version").unwrap();
        assert_eq!(version.exit_code, Some(0));
        let remote = calls.iter().rev().find(|c| c.args.starts_with("ls-remote")).unwrap();
        assert_eq!(remote.args, "ls-remote https://***@127.0.0.1:1/x");
        assert!(!remote.output.contains("ghp_abcdefghijkl1234"));
        assert_ne!(remote.exit_code, Some(0));
    }
}
