//! Repository health (M44): how big a repository is and what makes it so, whether git keeps the
//! files that make it fast, and `git maintenance`, run now or on a schedule, with what it changed.
//!
//! "Run now" leaves out git's `gc` task: gc deletes commits nothing points at once they are old,
//! and Undo and the Archive may still offer some of them.

use std::collections::HashMap;
use std::path::Path;
use std::time::{Duration, Instant};

use serde::Serialize;

use crate::core::repo_ctx::RepoCtx;
use crate::services::repositories::cloning;

/// This many of the largest files and folders are listed.
const LISTED: usize = 5;
/// Past these, git itself would tidy up (`gc.auto`, `gc.autoPackLimit`).
const MANY_LOOSE: u64 = 6700;
const MANY_PACKS: u64 = 50;
/// Each read is timed this often; the fastest counts.
const RUNS: usize = 3;
/// What Run now does, in this order. None of them deletes an object that is not kept elsewhere.
const TASKS: [&str; 4] = ["loose-objects", "incremental-repack", "pack-refs", "commit-graph"];

/// The size and shape of a repository, and what keeps it fast.
#[derive(Serialize, Debug, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct Health {
    /// The object store, in bytes.
    pub size: u64,
    /// Objects in files of their own.
    pub loose: u64,
    /// Pack files.
    pub packs: u64,
    /// Local branches.
    pub branches: usize,
    /// Remote-tracking branches.
    pub remote_branches: usize,
    /// Tags.
    pub tags: usize,
    /// Files in the checked-out commit.
    pub files: usize,
    /// The largest of them.
    pub largest_files: Vec<Weight>,
    /// The largest top-level folders.
    pub largest_folders: Vec<Weight>,
    /// Files whose size is not known: this clone has not downloaded them.
    pub unknown: usize,
    /// There is a commit-graph file.
    pub commit_graph: bool,
    /// git watches the files, so that status does not look at each (`core.fsmonitor`).
    pub fsmonitor: bool,
    /// `git maintenance` runs on a schedule here.
    pub scheduled: bool,
    /// So many loose objects or packs that running maintenance pays off.
    pub untidy: bool,
    /// What the clone leaves out.
    pub clone: cloning::CloneState,
}

/// A file or folder of the checked-out commit and its size in bytes.
#[derive(Serialize, Debug, PartialEq)]
pub struct Weight {
    pub path: String,
    pub bytes: u64,
}

/// How long a read the app makes all the time takes.
#[derive(Serialize, Debug, PartialEq)]
pub struct Timing {
    /// `status`, `history` or `branches`.
    pub read: &'static str,
    pub ms: u64,
}

/// What maintenance changed.
#[derive(Serialize, Debug)]
pub struct Maintained {
    pub before: Vec<Timing>,
    pub after: Vec<Timing>,
}

/// Look at the repository's size, shape and upkeep.
pub fn health(ctx: &RepoCtx) -> Result<Health, String> {
    let counted = ctx.run(&["count-objects", "-v"])?;
    let counted = numbers(&counted);
    let count = |key: &str| counted.get(key).copied().unwrap_or(0);
    let refs = ctx.run(&["for-each-ref", "--format=%(refname)"])?;
    let under = |prefix: &str| refs.lines().filter(|r| r.starts_with(prefix)).count();
    let files = files(ctx);
    let (loose, packs) = (count("count"), count("packs"));
    Ok(Health {
        size: (count("size") + count("size-pack")) * 1024,
        loose,
        packs,
        branches: under("refs/heads/"),
        remote_branches: refs
            .lines()
            .filter(|r| r.starts_with("refs/remotes/") && !r.ends_with("/HEAD"))
            .count(),
        tags: under("refs/tags/"),
        files: files.len(),
        unknown: files.iter().filter(|(_, size)| size.is_none()).count(),
        largest_folders: largest(folders(&files)),
        largest_files: largest(files.into_iter().filter_map(|(p, size)| Some((p, size?)))),
        commit_graph: has_commit_graph(ctx),
        fsmonitor: ctx
            .try_run(&["config", "--get", "core.fsmonitor"])
            .is_some_and(|v| !matches!(v.trim(), "" | "false" | "no" | "off" | "0")),
        scheduled: scheduled(ctx),
        untidy: loose > MANY_LOOSE || packs > MANY_PACKS,
        clone: cloning::state(ctx),
    })
}

/// `key: number` lines, as `git count-objects -v` prints.
fn numbers(out: &str) -> HashMap<&str, u64> {
    out.lines()
        .filter_map(|l| {
            let (key, value) = l.split_once(':')?;
            Some((key.trim(), value.trim().parse().ok()?))
        })
        .collect()
}

/// The files of HEAD with their sizes, `None` for contents a partial clone does not have. Empty
/// without commits.
fn files(ctx: &RepoCtx) -> Vec<(String, Option<u64>)> {
    let listed = ctx.try_run(&["ls-tree", "-r", "-z", "HEAD"]).unwrap_or_default();
    // "mode type id\tpath"; submodules have no contents here.
    let files: Vec<(&str, &str)> = listed
        .split('\0')
        .filter_map(|l| {
            let (about, path) = l.split_once('\t')?;
            let mut about = about.split(' ').skip(1);
            (about.next()? == "blob").then_some(())?;
            Some((about.next()?, path))
        })
        .collect();
    let input: String = files.iter().map(|(id, _)| format!("{id}\n")).collect();
    let sizes = ctx
        .run_with_input_raw(&["cat-file", "--batch-check=%(objectsize)"], input.as_bytes())
        .unwrap_or_default();
    let sizes = String::from_utf8_lossy(&sizes);
    let mut sizes = sizes.lines().map(|l| l.parse().ok());
    files
        .into_iter()
        .map(|(_, path)| (path.to_string(), sizes.next().flatten()))
        .collect()
}

/// The top-level folders of `files` with the sizes of what is in them.
fn folders(files: &[(String, Option<u64>)]) -> HashMap<String, u64> {
    let mut out = HashMap::new();
    for (path, size) in files {
        if let (Some((top, _)), Some(size)) = (path.split_once('/'), size) {
            *out.entry(top.to_string()).or_default() += size;
        }
    }
    out
}

fn largest(sizes: impl IntoIterator<Item = (String, u64)>) -> Vec<Weight> {
    let mut all: Vec<Weight> = sizes
        .into_iter()
        .map(|(path, bytes)| Weight { path, bytes })
        .collect();
    all.sort_by(|a, b| b.bytes.cmp(&a.bytes).then_with(|| a.path.cmp(&b.path)));
    all.truncate(LISTED);
    all
}

/// Whether there is a commit-graph file, whole or in parts.
fn has_commit_graph(ctx: &RepoCtx) -> bool {
    let info = ctx
        .try_run(&["rev-parse", "--git-path", "objects/info"])
        .map(|p| ctx.path().join(p.trim()));
    info.is_some_and(|i| i.join("commit-graph").exists() || i.join("commit-graphs").exists())
}

/// Whether the user's git config lists this repository for scheduled maintenance.
fn scheduled(ctx: &RepoCtx) -> bool {
    let listed = ctx
        .try_run(&["config", "--get-all", "maintenance.repo"])
        .unwrap_or_default();
    lists(&listed, ctx.path())
}

/// Whether one of these lines is the folder `repo`, however it is written.
fn lists(listed: &str, repo: &Path) -> bool {
    let same = |p: &Path| p.canonicalize().unwrap_or_else(|_| p.to_path_buf());
    let repo = same(repo);
    listed.lines().any(|l| !l.trim().is_empty() && same(Path::new(l.trim())) == repo)
}

/// How long [`maintain`] waits for a maintenance git started itself.
const BACKGROUND_WAIT: Duration = Duration::from_secs(60);

/// Wait until no other maintenance runs here. Git starts one in the background after a commit or a
/// fetch, and while it runs `git maintenance run` does nothing and still exits with 0.
fn wait_for_background(ctx: &RepoCtx, at_most: Duration) -> Result<(), String> {
    let args = ["rev-parse", "--path-format=absolute", "--git-path", "objects/maintenance.lock"];
    let lock = ctx.run(&args)?;
    let lock = Path::new(lock.trim());
    let start = Instant::now();
    while lock.exists() {
        if start.elapsed() >= at_most {
            return Err("Git is already tidying up this repository in the background. Try again when it is done.".into());
        }
        std::thread::sleep(Duration::from_millis(50));
    }
    Ok(())
}

/// Tidy up now, and time the app's most frequent reads before and after.
pub fn maintain(ctx: &RepoCtx) -> Result<Maintained, String> {
    let before = timings(ctx);
    let tasks: Vec<String> = TASKS.iter().map(|t| format!("--task={t}")).collect();
    let mut args = vec!["maintenance", "run", "--quiet"];
    args.extend(tasks.iter().map(String::as_str));
    // It moves no ref, but writes them all to one file: nothing else should be writing refs.
    let lane = ctx.write_lane();
    wait_for_background(ctx, BACKGROUND_WAIT)?;
    ctx.run(&args)?;
    drop(lane);
    Ok(Maintained {
        before,
        after: timings(ctx),
    })
}

/// Have git maintain this repository on a schedule (`git maintenance start`), or no longer.
pub fn schedule(ctx: &RepoCtx, on: bool) -> Result<(), String> {
    let _lane = ctx.write_lane();
    let args: &[&str] = if on {
        &["maintenance", "start"]
    } else {
        &["maintenance", "unregister", "--force"]
    };
    ctx.run(args).map(|_| ())
}

/// The reads the app makes all the time. One that fails (no commits yet) is left out.
fn timings(ctx: &RepoCtx) -> Vec<Timing> {
    let reads: [(&str, &[&str]); 3] = [
        ("status", &["status", "--porcelain=v2", "-z"]),
        (
            "history",
            &["log", "--topo-order", "-n", "2000", "--format=%H %P", "--branches", "--remotes", "HEAD"],
        ),
        (
            "branches",
            &["for-each-ref", "--merged=HEAD", "--format=%(refname)", "refs/heads", "refs/remotes"],
        ),
    ];
    let time = |args: &[&str]| {
        let run = || {
            let start = Instant::now();
            ctx.try_run(args).map(|_| start.elapsed().as_millis() as u64)
        };
        (0..RUNS).filter_map(|_| run()).min()
    };
    reads
        .into_iter()
        .filter_map(|(read, args)| Some(Timing { read, ms: time(args)? }))
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_largest_files_and_folders_come_first() {
        let file = |p: &str, size| (p.to_string(), size);
        let files = [
            file("a/x", Some(5)),
            file("a/deep/y", Some(6)),
            file("b/z", Some(10)),
            file("top", Some(100)),
            file("c/not-here", None),
        ];
        let shown = |list: Vec<Weight>| -> Vec<(String, u64)> {
            list.into_iter().map(|s| (s.path, s.bytes)).collect()
        };
        assert_eq!(
            shown(largest(folders(&files))),
            [("a".to_string(), 11), ("b".to_string(), 10)]
        );
        let many = (0..20).map(|n| (format!("f{n}"), n));
        assert_eq!(largest(many).len(), LISTED);
    }

    #[test]
    fn waits_for_the_maintenance_git_started() {
        let r = crate::commands::testing::TestRepo::new("health-wait");
        let ctx = RepoCtx::open(r.path());
        let lock = r.dir.join(".git/objects/maintenance.lock");
        std::fs::write(&lock, "").unwrap();
        let short = Duration::from_millis(100);
        assert!(wait_for_background(&ctx, short).unwrap_err().contains("already tidying up"));
        std::thread::scope(|s| {
            s.spawn(|| {
                std::thread::sleep(Duration::from_millis(200));
                std::fs::remove_file(&lock).unwrap();
            });
            wait_for_background(&ctx, Duration::from_secs(10)).unwrap();
        });
        assert!(!lock.exists());
    }

    #[test]
    fn a_scheduled_repository_is_found_however_it_is_written() {
        let here = std::env::temp_dir();
        let written = here.to_string_lossy().replace('\\', "/");
        assert!(lists(&format!("/elsewhere\n{written}\n"), &here));
        assert!(!lists("/elsewhere\n\n", &here));
    }
}
