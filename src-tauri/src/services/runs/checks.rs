//! How a command went on each commit, kept in `cache.db`, so that a commit is checked once. A
//! result holds for the commit, the command and what else decides it: the commit's lock files and
//! the versions of the tools they are for (node, cargo, ...). With another version it counts as
//! untested.

use std::collections::{BTreeSet, HashMap};
use std::sync::atomic::{AtomicBool, AtomicUsize, Ordering};
use std::sync::Mutex;
use std::time::{Duration, Instant};

use rusqlite::{OptionalExtension, Row};
use serde::Serialize;

use super::{MOST_AT_ONCE, NO_COMMAND, Session, execute, run_in};
use crate::core::git::CANCELLED;
use crate::core::repo_ctx::RepoCtx;
use crate::core::repo_state::now;
use crate::services::changes::engine::id_of;

/// How long a tool's version is taken as known.
const VERSION_HOLDS: Duration = Duration::from_secs(300);
/// How long results are kept, in seconds.
const KEPT_FOR: i64 = 180 * 86_400;
/// The exit code that says a commit cannot be judged, as for `git bisect run`.
pub const SKIP: i32 = 125;

/// Files that name what a command is run with, and the tools they are for.
const FILES: &[(&str, &[&str])] = &[
    ("package.json", &["node"]),
    ("package-lock.json", &["npm"]),
    ("npm-shrinkwrap.json", &["npm"]),
    ("pnpm-lock.yaml", &["pnpm"]),
    ("yarn.lock", &["yarn"]),
    ("bun.lock", &["bun"]),
    ("bun.lockb", &["bun"]),
    ("deno.lock", &["deno"]),
    ("Cargo.toml", &["cargo", "rustc"]),
    ("Cargo.lock", &[]),
    ("rust-toolchain", &[]),
    ("rust-toolchain.toml", &[]),
    ("go.mod", &["go"]),
    ("go.sum", &[]),
    ("pyproject.toml", &["python"]),
    ("requirements.txt", &["python"]),
    ("poetry.lock", &[]),
    ("uv.lock", &["uv"]),
    ("Pipfile.lock", &[]),
    ("Gemfile.lock", &["ruby"]),
    ("composer.lock", &["php"]),
    ("pom.xml", &["java"]),
    ("build.gradle", &["java"]),
    ("build.gradle.kts", &["java"]),
    ("gradle.lockfile", &[]),
    ("global.json", &["dotnet"]),
    ("packages.lock.json", &["dotnet"]),
];

/// How a command went on a commit.
#[derive(Serialize, Debug, Clone, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct CommitCheck {
    /// The full hash.
    pub hash: String,
    /// `passed`, `failed`, or `skipped` (exit code 125).
    pub state: &'static str,
    pub command: String,
    /// The exit code; None when a signal ended it.
    pub code: Option<i32>,
    pub seconds: f64,
    /// When it ran, unix seconds.
    pub at: i64,
    /// The end of what it printed; empty in lists of many commits.
    pub output: String,
    /// It ran earlier, and nothing that counts has changed since.
    pub cached: bool,
}

/// What a check tells the window while it runs, as `commit-check` events.
#[derive(Serialize, Debug, Clone)]
#[serde(rename_all = "camelCase", tag = "type")]
pub enum Told {
    /// The command started on this commit.
    Started { hash: String },
    /// It printed something.
    Printed { hash: String, text: String },
    /// It is over.
    Done { check: CommitCheck },
}

pub(super) type Tell<'a> = &'a (dyn Fn(Told) + Sync);

/// The versions of tools asked for lately.
#[derive(Default)]
struct Versions(Mutex<HashMap<String, (Instant, String)>>);

/// What `tool` says its version is; empty when it is not there.
fn version(ctx: &RepoCtx, tool: &str) -> String {
    let known = ctx.shared::<Versions>();
    let mut known = known.0.lock().unwrap_or_else(|e| e.into_inner());
    if let Some((at, v)) = known.get(tool)
        && at.elapsed() < VERSION_HOLDS
    {
        return v.clone();
    }
    let ask = if matches!(tool, "go") { format!("{tool} version") } else { format!("{tool} --version") };
    let mut said = String::new();
    // In the temp folder: there, no file of the repository picks another version.
    let ended = execute(&ask, &std::env::temp_dir(), &AtomicBool::new(false), &mut |text| said.push_str(&text));
    let v = match ended {
        Ok(Some(0)) => said.lines().find(|l| !l.trim().is_empty()).unwrap_or_default().trim().to_string(),
        _ => String::new(),
    };
    known.insert(tool.to_string(), (Instant::now(), v.clone()));
    v
}

/// What decides a result besides the commit and the command.
struct Fingerprint {
    locks: String,
    /// `name=version` per line.
    tools: String,
}

impl Fingerprint {
    fn of(ctx: &RepoCtx, commit: &str) -> Result<Self, String> {
        let listed = ctx.run(&["ls-tree", "-r", "-z", commit])?;
        let mut locks: Vec<&str> = Vec::new();
        let mut tools: BTreeSet<&str> = BTreeSet::new();
        for entry in listed.split('\0') {
            let Some((_, path)) = entry.split_once('\t') else { continue };
            let name = path.rsplit('/').next().unwrap_or(path);
            if let Some((_, needs)) = FILES.iter().find(|(file, _)| *file == name) {
                locks.push(entry);
                tools.extend(*needs);
            }
        }
        let tools: Vec<String> = tools.into_iter().map(|t| format!("{t}={}", version(ctx, t))).collect();
        Ok(Self { locks: id_of(&locks), tools: tools.join("\n") })
    }

    /// Whether these tools still have these versions.
    fn holds(ctx: &RepoCtx, tools: &str) -> bool {
        tools.lines().filter_map(|l| l.split_once('=')).all(|(tool, v)| version(ctx, tool) == v)
    }
}

/// Whole statements, so that nothing is ever put into one but through a `?`. The first six columns
/// are the ones [`from_row`] reads.
const ONE: &str = "SELECT commit_hash, passed, command, code, seconds, at, output FROM commit_check
    WHERE repo = ?1 AND commit_hash = ?2 AND command = ?3 AND locks = ?4 AND tools = ?5";
const ALL: &str = "SELECT commit_hash, passed, command, code, seconds, at, tools FROM commit_check
    WHERE repo = ?1 ORDER BY at, rowid";

fn from_row(r: &Row) -> rusqlite::Result<CommitCheck> {
    Ok(CommitCheck {
        hash: r.get(0)?,
        state: if r.get(1)? { "passed" } else { "failed" },
        command: r.get(2)?,
        code: r.get(3)?,
        seconds: r.get(4)?,
        at: r.get(5)?,
        output: String::new(),
        cached: true,
    })
}

/// The kept result of `command` on `commit`, while its fingerprint is the same.
fn kept(ctx: &RepoCtx, repo: &str, commit: &str, command: &str, now: &Fingerprint) -> Option<CommitCheck> {
    ctx.cache()
        .read(|c| {
            let found = c.query_row(ONE, (repo, commit, command, &now.locks, &now.tools), |r| {
                Ok(CommitCheck { output: r.get(6)?, ..from_row(r)? })
            });
            Ok(found.optional()?)
        })
        .ok()
        .flatten()
}

fn keep(ctx: &RepoCtx, repo: &str, check: &CommitCheck, with: &Fingerprint) -> Result<(), String> {
    ctx.cache().change(|tx| {
        tx.execute("DELETE FROM commit_check WHERE at < ?1", [check.at - KEPT_FOR])?;
        tx.execute(
            "INSERT OR REPLACE INTO commit_check
             (repo, commit_hash, command, passed, code, seconds, output, locks, tools, at)
             VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9, ?10)",
            (
                repo,
                &check.hash,
                &check.command,
                check.state == "passed",
                check.code,
                check.seconds,
                &check.output,
                &with.locks,
                &with.tools,
                check.at,
            ),
        )?;
        Ok(())
    })
}

/// The newest result of every commit that has one, by hash, with the tools it ran with.
fn newest(ctx: &RepoCtx) -> HashMap<String, (CommitCheck, String)> {
    let Ok(repo) = super::key(ctx) else { return HashMap::new() };
    ctx.cache()
        .read(|c| {
            // Later rows replace earlier ones of the same commit.
            let mut q = c.prepare(ALL)?;
            let rows = q.query_map([&repo], |r| Ok((from_row(r)?, r.get(6)?)))?;
            let mut out = HashMap::new();
            for row in rows {
                let (check, tools): (CommitCheck, String) = row?;
                out.insert(check.hash.clone(), (check, tools));
            }
            Ok(out)
        })
        .unwrap_or_default()
}

/// The newest result of every checked commit that still holds, by hash and without its output.
pub fn known(ctx: &RepoCtx) -> HashMap<String, CommitCheck> {
    let mut all = newest(ctx);
    all.retain(|_, (_, tools)| Fingerprint::holds(ctx, tools));
    all.into_iter().map(|(hash, (check, _))| (hash, check)).collect()
}

/// The commits among `hashes` whose newest result is a failure, also when it was made with other
/// tool versions: a failure stands until the commit is checked again.
pub fn failing<'a>(ctx: &RepoCtx, hashes: impl IntoIterator<Item = &'a str>) -> Vec<String> {
    let all = newest(ctx);
    let failed = |h: &&str| all.get(*h).is_some_and(|(c, _)| c.state == "failed");
    hashes.into_iter().filter(failed).map(str::to_string).collect()
}

/// Check one commit, or take the kept result unless `again`.
pub(super) fn one(
    ctx: &RepoCtx,
    session: &Session,
    place: usize,
    commit: &str,
    command: &str,
    again: bool,
    tell: Tell,
) -> Result<CommitCheck, String> {
    let with = Fingerprint::of(ctx, commit)?;
    if !again && let Some(check) = kept(ctx, session.key(), commit, command, &with) {
        tell(Told::Done { check: check.clone() });
        return Ok(check);
    }
    tell(Told::Started { hash: commit.to_string() });
    let mut printed = |p: super::Progress| tell(Told::Printed { hash: commit.to_string(), text: p.text });
    let out = run_in(ctx, session, place, commit, command, &mut printed)?;
    // The shell did not find the command: that says nothing about the commit.
    if matches!(out.code, Some(127 | 9009)) {
        return Err(format!("The command could not run. {}", out.output.trim()));
    }
    let skipped = out.code == Some(SKIP);
    let check = CommitCheck {
        hash: commit.to_string(),
        state: if skipped { "skipped" } else if out.passed { "passed" } else { "failed" },
        command: command.to_string(),
        code: out.code,
        seconds: out.seconds,
        at: now(),
        output: out.output,
        cached: false,
    };
    if !skipped {
        keep(ctx, session.key(), &check, &with)?;
    }
    tell(Told::Done { check: check.clone() });
    Ok(check)
}

/// Run `command` on each of `commits` (full hashes), up to `at_once` next to each other, each in a
/// folder of its own. A commit with a result that holds is not run, unless `again`. Fails with
/// "Stopped." after [`super::stop`]; the results there were by then are kept.
pub fn check(
    ctx: &RepoCtx,
    commits: &[String],
    command: &str,
    again: bool,
    at_once: usize,
    tell: Tell,
) -> Result<Vec<CommitCheck>, String> {
    let command = command.trim();
    if command.is_empty() {
        return Err(NO_COMMAND.into());
    }
    let session = Session::open(ctx)?;
    let next = AtomicUsize::new(0);
    let work = |place: usize| {
        let mut done = Vec::new();
        while let Some(commit) = commits.get(next.fetch_add(1, Ordering::Relaxed)) {
            if session.stopped() {
                return Err(CANCELLED.to_string());
            }
            // One that cannot run ends the others.
            done.push(one(ctx, &session, place, commit, command, again, tell).inspect_err(|_| session.stop())?);
        }
        Ok::<_, String>(done)
    };
    let places = at_once.clamp(1, MOST_AT_ONCE).min(commits.len());
    let ended: Vec<Result<Vec<CommitCheck>, String>> = std::thread::scope(|s| {
        let work = &work;
        let workers: Vec<_> = (0..places).map(|p| s.spawn(move || work(p))).collect();
        workers.into_iter().map(|w| w.join().unwrap_or_else(|_| Err("The check stopped.".into()))).collect()
    });
    // The reason one stopped says more than that the others were stopped for it.
    let errors: Vec<&String> = ended.iter().filter_map(|r| r.as_ref().err()).collect();
    if let Some(e) = errors.iter().find(|e| **e != CANCELLED).or(errors.first()) {
        return Err(e.to_string());
    }
    let mut checks: Vec<CommitCheck> = ended.into_iter().flatten().flatten().collect();
    checks.sort_by_key(|c| commits.iter().position(|h| *h == c.hash));
    Ok(checks)
}
