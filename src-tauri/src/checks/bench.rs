//! `--bench`: time what the app asks git for when it opens a repository (M24 step 1).
//!
//! Run as `git-manager --bench <repo>...` or `scripts/bench <repo>...`. Each step calls the same
//! function its IPC command calls, a few times, and prints the fastest and the median run in
//! milliseconds, followed by the git calls that step made (from `GitRunner::history`), so a
//! slow step shows whether git or the app's own work is the cost.

use std::path::Path;
use std::time::Instant;

use crate::core::repo_ctx::RepoCtx;
use crate::services::changes::engine;
use crate::services::{branches, changes, sync, tags, worktrees};
use crate::services::history::graph;
use crate::services::rewrite::reshape;

/// How often each step runs; the first run warms the disk cache.
const RUNS: usize = 5;

/// One timed step: its name and what it does when called.
type Step<'a> = (&'a str, Box<dyn Fn() -> Result<String, String> + 'a>);

/// Time every step on each repository given on the command line and print a table.
pub fn run(args: &[String]) {
    let repos: Vec<&String> = args.iter().filter(|a| !a.starts_with("--")).collect();
    if repos.is_empty() {
        eprintln!("usage: git-manager --bench <repo>...");
        return;
    }
    for repo in repos {
        report(Path::new(repo));
    }
}

/// Time the steps on one repository.
fn report(repo: &Path) {
    let ctx = &RepoCtx::open(repo);
    let commits = ctx.try_run(&["rev-list", "--all", "--count"])
        .map(|s| s.trim().to_string())
        .unwrap_or_else(|| "?".into());
    let graph_file = repo.join(".git/objects/info/commit-graph").exists()
        || repo.join(".git/objects/info/commit-graphs").exists();
    println!(
        "\n{} ({} commits, commit-graph file: {})",
        repo.display(),
        commits,
        if graph_file { "yes" } else { "no" }
    );
    println!("{:<34} {:>9} {:>9}  notes", "step", "min ms", "median ms");

    let head = ctx.try_run(&["rev-parse", "HEAD"]).map(|s| s.trim().to_string());
    let page = graph::PAGE;
    let steps: Vec<Step> = vec![
        (
            "branches (list_branches)",
            Box::new(|| branches::list(ctx).map(|b| format!("{} branches", b.branches.len()))),
        ),
        (
            "status (working_status)",
            Box::new(|| changes::status(ctx).map(|f| format!("{} files", f.len()))),
        ),
        (
            "operation state",
            Box::new(|| reshape::state(ctx).map(|s| s.kind)),
        ),
        (
            "stash list",
            Box::new(|| sync::stash_list(ctx).map(|s| format!("{} stashes", s.len()))),
        ),
        (
            "graph, first page, cold walk",
            Box::new(move || {
                graph::forget(ctx);
                graph_page(ctx, page)
            }),
        ),
        (
            "graph, refresh, no ref moved",
            Box::new(move || next_page(ctx, page, 0)),
        ),
        (
            "graph, next page while scrolling",
            Box::new(move || {
                graph::forget(ctx);
                next_page(ctx, page, graph::PAGE)
            }),
        ),
        (
            "graph, 5 pages, cold walk",
            Box::new(move || {
                graph::forget(ctx);
                graph_page(ctx, page * 5)
            }),
        ),
        (
            "commit detail of HEAD (numstat)",
            Box::new(|| match &head {
                Some(h) => graph::detail(ctx, h).map(|d| format!("{} files", d.files.len())),
                None => Ok("no HEAD".into()),
            }),
        ),
        (
            "all of it at once, as on opening",
            Box::new(|| {
                graph::forget(ctx);
                Ok(format!("{} reads", at_once(ctx, head.as_deref())))
            }),
        ),
        (
            "commit plan of the changes",
            Box::new(|| {
                let plan = engine::propose(ctx, &engine::Options::default())?;
                Ok(format!("{} units, {} commits", plan.units.len(), plan.commits.len()))
            }),
        ),
    ];
    for (name, step) in &steps {
        let mut times = Vec::with_capacity(RUNS);
        let mut note = String::new();
        let mut calls = Vec::new();
        for i in 0..RUNS {
            let since = crate::core::logging::now_millis() as u64;
            let started = Instant::now();
            match step() {
                Ok(n) => note = n,
                Err(e) => note = format!("error: {e}"),
            }
            times.push(started.elapsed().as_secs_f64() * 1000.0);
            if i == RUNS - 1 {
                calls = ctx
                    .git()
                    .history()
                    .into_iter()
                    .filter(|c| c.started_ms >= since)
                    .collect();
            }
        }
        times.sort_by(|a, b| a.total_cmp(b));
        println!(
            "{:<34} {:>9.0} {:>9.0}  {}",
            name,
            times[0],
            times[RUNS / 2],
            note
        );
        for c in calls.iter().filter(|c| c.duration_ms >= 5) {
            let args: String = c.args.chars().take(70).collect();
            println!("{:<34} {:>9} {:>9}    git {}", "", "", c.duration_ms, args);
        }
    }
}

/// What the window asks for when it opens a repository, all at the same time. Gives how many
/// reads that were.
fn at_once(ctx: &RepoCtx, head: Option<&str>) -> usize {
    let reads: Vec<Box<dyn Fn() + Send + Sync + '_>> = vec![
        Box::new(|| drop(branches::list(ctx))),
        Box::new(|| drop(changes::status(ctx))),
        Box::new(|| drop(reshape::state(ctx))),
        Box::new(|| drop(sync::stash_list(ctx))),
        Box::new(|| drop(graph_page(ctx, graph::PAGE))),
        Box::new(|| drop(worktrees::list(ctx))),
        Box::new(|| drop(tags::remote_tags(ctx))),
        Box::new(move || drop(head.map(|h| graph::detail(ctx, h)))),
    ];
    std::thread::scope(|s| {
        for read in &reads {
            s.spawn(read);
        }
    });
    reads.len()
}

/// Load `have` rows, then ask again holding them and wanting `more` rows on top: `more` 0 is a
/// refresh, [`graph::PAGE`] is scrolling near the end. The note gives the second request's
/// time; the step's time includes both.
fn next_page(ctx: &RepoCtx, have: usize, more: usize) -> Result<String, String> {
    let first = graph::page(
        ctx,
        &graph::Request {
            have: None,
            want: have,
            until: Vec::new(),
        },
        &graph::Options::default(),
    )?;
    let started = Instant::now();
    let next = graph::page(
        ctx,
        &graph::Request {
            have: Some((first.key, first.rows.len())),
            want: first.rows.len() + more,
            until: Vec::new(),
        },
        &graph::Options::default(),
    )?;
    Ok(format!(
        "{} new rows from row {} in {:.0} ms",
        next.rows.len(),
        next.from,
        started.elapsed().as_secs_f64() * 1000.0
    ))
}

/// Load `limit` rows of the graph and say how many rows and how much JSON it sends over IPC.
fn graph_page(ctx: &RepoCtx, limit: usize) -> Result<String, String> {
    let g = graph::load_with(ctx, limit, &graph::Options::default())?;
    let started = Instant::now();
    let json = serde_json::to_vec(&g).map_err(|e| e.to_string())?;
    Ok(format!(
        "{} rows, {} KB JSON ({:.0} ms to encode)",
        g.rows.len(),
        json.len() / 1024,
        started.elapsed().as_secs_f64() * 1000.0
    ))
}
