//! Clones that hold less than the whole repository (M27): the clone dialog's options and the
//! "This clone" part of the sidebar that fetches the rest later.
//!
//! The options map one to one onto `git clone` flags ([`Options::args`]): history (`--depth`,
//! `--shallow-since`), file contents when needed (`--filter=blob:none`), one branch
//! (`--single-branch --branch`), picked folders (`--sparse`, then `git sparse-checkout set`)
//! and submodules. What a clone holds is read back from its own config and `.git/shallow`
//! ([`state`]), so clones made elsewhere show the same part.
//!
//! Folders: the plan said `--no-checkout --sparse`. A `--no-checkout` clone has an empty index,
//! so until the folders are picked `git status` would list every file as deleted. `--sparse`
//! alone checks out the top-level files only, which is a whole, working clone at every point,
//! and picking folders afterwards only adds to it.

use std::collections::BTreeMap;
use std::sync::atomic::{AtomicBool, Ordering};

use serde::{Deserialize, Serialize};

use crate::core::repo_ctx::RepoCtx;
use super::hub::{CloneProgress, credential_pin, parse_progress};

/// Set by the Cancel button: stops the clone or fetch that runs (one at a time, the dialogs are
/// modal). Reset when the next one starts.
#[derive(Default)]
struct StopClone(AtomicBool);

/// Stop the clone or fetch that runs now, if any.
pub fn cancel(ctx: &RepoCtx) {
    ctx.shared::<StopClone>().0.store(true, Ordering::Relaxed);
}

/// What the clone dialog's Options part asks for. The default is everything, the same as plain
/// `git clone`.
#[derive(Deserialize, Serialize, Debug, Clone, Default, PartialEq)]
#[serde(rename_all = "camelCase", default)]
pub struct Options {
    /// Only the last N commits of each branch (`--depth`).
    pub depth: Option<u32>,
    /// Only commits since this date, `YYYY-MM-DD` (`--shallow-since`).
    pub since: Option<String>,
    /// File contents are downloaded when needed (`--filter=blob:none`).
    pub blobless: bool,
    /// Only this branch (`--single-branch --branch`).
    pub branch: Option<String>,
    /// Only the top-level files at first; folders are picked next (`--sparse`).
    pub sparse: bool,
    /// Clone the submodules too (`--recurse-submodules`).
    pub submodules: bool,
}

/// Whether `s` is a date as `YYYY-MM-DD`.
fn is_date(s: &str) -> bool {
    let b = s.as_bytes();
    b.len() == 10
        && b[4] == b'-'
        && b[7] == b'-'
        && b.iter()
            .enumerate()
            .all(|(i, c)| i == 4 || i == 7 || c.is_ascii_digit())
}

/// Whether `name` can be passed to git as a branch name: what `git ls-remote --heads` lists,
/// never an option.
fn plain_branch(name: &str) -> bool {
    !name.is_empty()
        && !name.starts_with('-')
        && !name.contains("..")
        && !name
            .chars()
            .any(|c| c.is_whitespace() || c.is_control() || "~^:?*[\\".contains(c))
}

impl Options {
    /// The `git clone` flags for these options, in the order the dialog shows them.
    pub fn args(&self) -> Result<Vec<String>, String> {
        let mut out = Vec::new();
        let limited = match (self.depth, &self.since) {
            (Some(_), Some(_)) => return Err("Pick either a number of commits or a date.".into()),
            (Some(0), _) => return Err("Keep at least one commit.".into()),
            (Some(n), _) => {
                out.push(format!("--depth={n}"));
                true
            }
            (_, Some(d)) if is_date(d) => {
                out.push(format!("--shallow-since={d}"));
                true
            }
            (_, Some(d)) => return Err(format!("\"{d}\" is not a date (YYYY-MM-DD).")),
            (None, None) => false,
        };
        if self.blobless {
            out.push("--filter=blob:none".into());
        }
        match &self.branch {
            Some(b) if plain_branch(b) => {
                out.extend(["--single-branch".into(), "--branch".into(), b.clone()]);
            }
            Some(b) => return Err(format!("\"{b}\" is not a branch name.")),
            // A shallow clone takes one branch unless told otherwise.
            None if limited => out.push("--no-single-branch".into()),
            None => {}
        }
        if self.sparse {
            out.push("--sparse".into());
        }
        if self.submodules {
            out.push("--recurse-submodules".into());
            if limited {
                out.push("--shallow-submodules".into());
            }
            if self.blobless {
                out.push("--also-filter-submodules".into());
            }
        }
        Ok(out)
    }
}

// ----- branches before cloning -----

/// The branches of a repository not cloned yet, for the Branches option.
#[derive(Serialize, Debug, Default, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct RemoteHeads {
    /// What the remote's HEAD points to: the branch a clone checks out.
    pub default: Option<String>,
    /// Every branch, the default first, then by name.
    pub branches: Vec<String>,
}

/// Reads `git ls-remote --symref <url> HEAD refs/heads/*`.
pub fn parse_heads(out: &str) -> RemoteHeads {
    let mut heads = RemoteHeads::default();
    for line in out.lines() {
        if let Some(rest) = line.strip_prefix("ref: ") {
            if let Some((target, "HEAD")) = rest.split_once('\t') {
                heads.default = target.strip_prefix("refs/heads/").map(str::to_string);
            }
        } else if let Some((_, r)) = line.split_once('\t')
            && let Some(b) = r.strip_prefix("refs/heads/")
        {
            heads.branches.push(b.to_string());
        }
    }
    let default = heads.default.clone();
    heads
        .branches
        .sort_by_key(|b| (Some(b) != default.as_ref(), b.to_lowercase()));
    heads
}

/// The branches of `url`, signing in as `login` the way the clone will.
pub fn remote_heads(ctx: &RepoCtx, url: &str, login: Option<&str>) -> Result<RemoteHeads, String> {
    let pin = login.map(|l| credential_pin(url, l));
    let url = url.trim();
    if url.is_empty() || url.starts_with('-') {
        return Err(format!("\"{url}\" is not a URL."));
    }
    let mut args: Vec<&str> = Vec::new();
    if let Some(p) = &pin {
        args.extend(["-c", p]);
    }
    args.extend(["ls-remote", "--symref", url, "HEAD", "refs/heads/*"]);
    Ok(parse_heads(&ctx.run(&args)?))
}

// ----- folders -----

/// One top-level folder and how many files it holds.
#[derive(Serialize, Debug, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct Folder {
    /// Its name.
    pub name: String,
    /// Files in it, all the way down.
    pub files: usize,
}

/// The folders step: top-level folders with their file counts, and which are checked out now.
#[derive(Serialize, Debug, Default, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct Folders {
    /// Files at the top level, always checked out.
    pub root_files: usize,
    /// Top-level folders, by name.
    pub folders: Vec<Folder>,
    /// Picked folders checked out now; None when every folder is (no sparse checkout).
    pub chosen: Option<Vec<String>>,
}

/// Counts the paths of `git ls-tree -r --name-only` by their first folder.
pub fn count_folders<'a>(paths: impl Iterator<Item = &'a str>) -> Folders {
    let mut root_files = 0;
    let mut counts: BTreeMap<&str, usize> = BTreeMap::new();
    for p in paths.filter(|p| !p.is_empty()) {
        match p.split_once('/') {
            Some((dir, _)) => *counts.entry(dir).or_default() += 1,
            None => root_files += 1,
        }
    }
    Folders {
        root_files,
        folders: counts
            .into_iter()
            .map(|(name, files)| Folder {
                name: name.to_string(),
                files,
            })
            .collect(),
        chosen: None,
    }
}

/// The top-level folders of HEAD with file counts (trees are always downloaded, also in a
/// partial clone), and the folders a sparse checkout holds now.
pub fn folders(ctx: &RepoCtx) -> Result<Folders, String> {
    let out = ctx.run(&["ls-tree", "-r", "-z", "--name-only", "HEAD"])?;
    let mut f = count_folders(out.split('\0'));
    if sparse_on(ctx) {
        let list = ctx.run(&["sparse-checkout", "list"]).unwrap_or_default();
        f.chosen = Some(
            list.lines()
                .map(|l| l.trim().trim_end_matches('/').to_string())
                .filter(|l| !l.is_empty())
                .collect(),
        );
    }
    Ok(f)
}

/// Whether a sparse checkout is on.
fn sparse_on(ctx: &RepoCtx) -> bool {
    ctx.try_run(&["config", "--bool", "core.sparseCheckout"])
        .is_some_and(|v| v.trim() == "true")
}

/// The `git sparse-checkout` arguments that check out `folders` (top-level folders of HEAD,
/// `known`), or every folder when None.
pub fn folder_args(folders: Option<&[String]>, known: &Folders) -> Result<Vec<String>, String> {
    let Some(folders) = folders else {
        return Ok(vec!["sparse-checkout".into(), "disable".into()]);
    };
    let mut out = vec!["sparse-checkout".into(), "set".into(), "--cone".into()];
    for f in folders {
        if !known.folders.iter().any(|k| &k.name == f) {
            return Err(format!(
                "\"{f}\" is not a top-level folder of this repository."
            ));
        }
        if f.starts_with('-') {
            return Err(format!(
                "\"{f}\" starts with a dash, which git would read as an option. Pick it in a terminal."
            ));
        }
        out.push(f.clone());
    }
    Ok(out)
}

/// Check out `folders` (or every folder when None). In a partial clone git downloads their
/// files now; progress lines go to `on_progress`.
pub fn set_folders(
    ctx: &RepoCtx,
    folders: Option<&[String]>,
    on_progress: &mut dyn FnMut(CloneProgress),
) -> Result<(), String> {
    let _lane = ctx.write_lane();
    let args = folder_args(folders, &self::folders(ctx)?)?;
    let args: Vec<&str> = args.iter().map(String::as_str).collect();
    run(ctx, &args, on_progress)
}

// ----- this clone -----

/// What a clone holds less of than the whole repository; the "This clone" part of the sidebar.
#[derive(Serialize, Debug, Default, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct CloneState {
    /// The remote it was cloned from (the partial clone's promisor, else `origin`).
    pub remote: String,
    /// History stops: the date (`YYYY-MM-DD`) of the newest commit whose parents are missing.
    pub shallow_since: Option<String>,
    /// File contents are downloaded when needed (`blob:none` or another filter).
    pub filter: Option<String>,
    /// Only this branch is fetched.
    pub single_branch: Option<String>,
    /// Picked folders are checked out; None when every folder is.
    pub folders: Option<Vec<String>>,
}

/// The branch of a single-branch fetch refspec, `+refs/heads/main:refs/remotes/origin/main`.
pub fn single_branch(refspecs: &[&str]) -> Option<String> {
    if refspecs.is_empty() || refspecs.iter().any(|r| r.contains('*')) {
        return None;
    }
    let names: Vec<&str> = refspecs
        .iter()
        .filter_map(|r| {
            r.trim_start_matches('+')
                .split(':')
                .next()?
                .strip_prefix("refs/heads/")
        })
        .collect();
    (names.len() == 1).then(|| names[0].to_string())
}

/// The remote a clone came from: the one with `promisor` set, else `origin`, else the first.
fn clone_remote(ctx: &RepoCtx) -> Option<String> {
    let remotes = ctx.try_run(&["remote"])?;
    let names: Vec<&str> = remotes
        .lines()
        .map(str::trim)
        .filter(|l| !l.is_empty())
        .collect();
    names
        .iter()
        .find(|r| {
            ctx.try_run(&["config", "--bool", &format!("remote.{r}.promisor")])
                .is_some_and(|v| v.trim() == "true")
        })
        .or_else(|| names.iter().find(|r| **r == "origin"))
        .or(names.first())
        .map(|r| r.to_string())
}

/// The newest commit date of the shallow boundary, Unix seconds, from `.git/shallow`.
fn shallow_boundary(ctx: &RepoCtx) -> Option<i64> {
    let file = ctx.run(&["rev-parse", "--git-path", "shallow"]).ok()?;
    let file = ctx.path().join(file.trim());
    let list = std::fs::read_to_string(file).ok()?;
    let hashes: Vec<&str> = list
        .lines()
        .map(str::trim)
        .filter(|l| !l.is_empty())
        .collect();
    if hashes.is_empty() {
        return None;
    }
    let mut args = vec!["show", "-s", "--format=%ct"];
    args.extend(hashes.iter().copied());
    let out = ctx.run(&args).ok()?;
    out.lines().filter_map(|l| l.trim().parse().ok()).max()
}

/// What `repo` holds less of than the whole repository; all None for a full clone.
pub fn state(ctx: &RepoCtx) -> CloneState {
    let Some(remote) = clone_remote(ctx) else {
        return CloneState::default();
    };
    let shallow_since = shallow_boundary(ctx).map(day);
    let filter = ctx.try_run(
        &["config", &format!("remote.{remote}.partialclonefilter")],
    )
    .filter(|f| !f.trim().is_empty())
    .map(|f| f.trim().to_string());
    let refspecs = ctx.try_run(
        &["config", "--get-all", &format!("remote.{remote}.fetch")],
    )
    .unwrap_or_default();
    let refspecs: Vec<&str> = refspecs.lines().map(str::trim).collect();
    let folders = sparse_on(ctx).then(|| {
        ctx.run(&["sparse-checkout", "list"])
            .unwrap_or_default()
            .lines()
            .map(|l| l.trim().trim_end_matches('/').to_string())
            .filter(|l| !l.is_empty())
            .collect()
    });
    CloneState {
        single_branch: single_branch(&refspecs),
        remote,
        shallow_since,
        filter,
        folders,
    }
}

/// `YYYY-MM-DD` (UTC) of Unix seconds.
pub fn day(t: i64) -> String {
    // Civil from days, after Howard Hinnant's algorithm.
    let z = t.div_euclid(86_400) + 719_468;
    let era = z.div_euclid(146_097);
    let doe = z - era * 146_097;
    let yoe = (doe - doe / 1460 + doe / 36_524 - doe / 146_096) / 365;
    let doy = doe - (365 * yoe + yoe / 4 - yoe / 100);
    let mp = (5 * doy + 2) / 153;
    let d = doy - (153 * mp + 2) / 5 + 1;
    let m = if mp < 10 { mp + 3 } else { mp - 9 };
    let y = yoe + era * 400 + i64::from(m <= 2);
    format!("{y:04}-{m:02}-{d:02}")
}

/// The same day a year earlier, `YYYY-MM-DD` (29 February becomes the 28th).
pub fn year_before(day: &str) -> String {
    let (y, rest) = day.split_at(4);
    let y: i64 = y.parse().unwrap_or(1970) - 1;
    let rest = if rest == "-02-29" { "-02-28" } else { rest };
    format!("{y:04}{rest}")
}

/// How much more history to fetch.
#[derive(Deserialize, Serialize, Debug, Clone, Copy, PartialEq)]
#[serde(rename_all = "camelCase")]
pub enum More {
    /// A year further back than the commits held now.
    Year,
    /// 1,000 more commits on each branch.
    Commits,
    /// All of it (`--unshallow`).
    All,
}

/// The `git fetch` arguments for more history; `boundary` is the newest shallow commit's date
/// (Unix seconds).
pub fn more_args(remote: &str, more: More, boundary: Option<i64>) -> Vec<String> {
    let how = match (more, boundary) {
        (More::Year, Some(t)) => format!("--shallow-since={}", year_before(&day(t))),
        (More::Commits, _) | (More::Year, None) => "--deepen=1000".into(),
        (More::All, _) => "--unshallow".into(),
    };
    vec!["fetch".into(), "--progress".into(), how, remote.into()]
}

/// Fetch more history of a shallow clone.
pub fn fetch_more(
    ctx: &RepoCtx,
    more: More,
    on_progress: &mut dyn FnMut(CloneProgress),
) -> Result<(), String> {
    let remote = clone_remote(ctx).ok_or("This repository has no remote.")?;
    let args = more_args(&remote, more, shallow_boundary(ctx));
    let args: Vec<&str> = args.iter().map(String::as_str).collect();
    run(ctx, &args, on_progress)
}

/// Download every file's contents of a partial clone: drop the filter and fetch again as a
/// full clone would (`git fetch --refetch`, git 2.36 and later). The filter is put back if the
/// fetch fails or is stopped, so the clone stays what it was.
pub fn download_all(ctx: &RepoCtx, on_progress: &mut dyn FnMut(CloneProgress)) -> Result<(), String> {
    let remote = clone_remote(ctx).ok_or("This repository has no remote.")?;
    let key = format!("remote.{remote}.partialclonefilter");
    let filter = ctx.try_run(&["config", &key]).unwrap_or_default();
    if filter.trim().is_empty() {
        return Ok(());
    }
    // Only around the config: the download takes long.
    let set = |args: &[&str]| {
        let _lane = ctx.write_lane();
        ctx.run(args)
    };
    set(&["config", "--unset", &key])?;
    let out = run(
        ctx,
        &["fetch", "--progress", "--refetch", &remote],
        on_progress,
    );
    if out.is_err() {
        let _ = set(&["config", &key, filter.trim()]);
    }
    out
}

/// Fetch every branch of a single-branch clone from now on (`git remote set-branches`).
pub fn fetch_every_branch(
    ctx: &RepoCtx,
    on_progress: &mut dyn FnMut(CloneProgress),
) -> Result<(), String> {
    let remote = clone_remote(ctx).ok_or("This repository has no remote.")?;
    {
        let _lane = ctx.write_lane();
        ctx.run(&["remote", "set-branches", &remote, "*"])?;
    }
    run(ctx, &["fetch", "--progress", &remote], on_progress)
}

/// About how much "Download all files" fetches, in bytes: the repository's size on the forge
/// less what the clone already holds. None when the forge does not say.
#[derive(Serialize, Debug, Default, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct SizeEstimate {
    /// The whole repository, from the forge.
    pub full: Option<u64>,
    /// What this clone's object store holds now.
    pub local: u64,
}

/// The objects this clone holds, in bytes, from `git count-objects -v`.
pub fn local_size(ctx: &RepoCtx) -> u64 {
    let out = ctx.try_run(&["count-objects", "-v"]).unwrap_or_default();
    out.lines()
        .filter_map(|l| {
            let (k, v) = l.split_once(':')?;
            matches!(k.trim(), "size" | "size-pack")
                .then(|| v.trim().parse::<u64>().ok())
                .flatten()
        })
        .sum::<u64>()
        * 1024
}

/// See [`SizeEstimate`].
pub fn estimate(ctx: &RepoCtx) -> SizeEstimate {
    SizeEstimate {
        full: crate::services::forge::repo_size(ctx),
        local: local_size(ctx),
    }
}

/// What Complete fetches of a partial clone.
pub fn complete(
    ctx: &RepoCtx,
    action: &str,
    more: Option<More>,
    on_progress: &mut dyn FnMut(CloneProgress),
) -> Result<(), String> {
    match action {
        "history" => fetch_more(ctx, more.unwrap_or(More::All), on_progress),
        "files" => download_all(ctx, on_progress),
        "branches" => fetch_every_branch(ctx, on_progress),
        other => Err(format!("Unknown action {other}.")),
    }
}

/// Run a git command that reports progress, stopped by [`cancel`].
pub(super) fn run(
    ctx: &RepoCtx,
    args: &[&str],
    on_progress: &mut dyn FnMut(CloneProgress),
) -> Result<(), String> {
    let stop = ctx.shared::<StopClone>();
    stop.0.store(false, Ordering::Relaxed);
    ctx.run_progress_cancel(
        args,
        &mut |line| {
            if let Some(p) = parse_progress(line) {
                on_progress(p);
            }
        },
        &stop.0,
    )
}

#[cfg(test)]
mod tests {
    use super::*;

    fn args(o: Options) -> String {
        o.args()
            .map(|a| a.join(" "))
            .unwrap_or_else(|e| format!("error: {e}"))
    }

    #[test]
    fn everything_adds_no_flags() {
        assert_eq!(args(Options::default()), "");
    }

    #[test]
    fn options_map_to_clone_flags() {
        let o = Options {
            depth: Some(50),
            blobless: true,
            branch: Some("main".into()),
            sparse: true,
            submodules: true,
            ..Default::default()
        };
        assert_eq!(
            args(o),
            "--depth=50 --filter=blob:none --single-branch --branch main --sparse \
             --recurse-submodules --shallow-submodules --also-filter-submodules"
        );
    }

    #[test]
    fn shallow_history_keeps_every_branch_unless_one_is_picked() {
        let o = Options {
            since: Some("2025-12-14".into()),
            ..Default::default()
        };
        assert_eq!(args(o), "--shallow-since=2025-12-14 --no-single-branch");
    }

    #[test]
    fn bad_options_are_refused() {
        let both = Options {
            depth: Some(1),
            since: Some("2025-01-01".into()),
            ..Default::default()
        };
        assert!(args(both).starts_with("error"));
        let date = Options {
            since: Some("last year".into()),
            ..Default::default()
        };
        assert!(args(date).starts_with("error"));
        let branch = Options {
            branch: Some("--upload-pack=x".into()),
            ..Default::default()
        };
        assert!(args(branch).starts_with("error"));
        let zero = Options {
            depth: Some(0),
            ..Default::default()
        };
        assert!(args(zero).starts_with("error"));
    }

    #[test]
    fn heads_put_the_default_first() {
        let out = "ref: refs/heads/main\tHEAD\nabc\tHEAD\nabc\trefs/heads/dev\nabc\trefs/heads/main\nabc\trefs/heads/Docs\n";
        let h = parse_heads(out);
        assert_eq!(h.default.as_deref(), Some("main"));
        assert_eq!(h.branches, ["main", "dev", "Docs"]);
    }

    #[test]
    fn folders_are_counted_from_paths() {
        let f = count_folders(["README", "a/x/1", "a/2", "b/3", ""].into_iter());
        assert_eq!(f.root_files, 1);
        assert_eq!(
            f.folders,
            [
                Folder {
                    name: "a".into(),
                    files: 2
                },
                Folder {
                    name: "b".into(),
                    files: 1
                }
            ]
        );
    }

    #[test]
    fn only_known_folders_are_checked_out() {
        let known = count_folders(["a/1", "-x/2"].into_iter());
        assert_eq!(
            folder_args(Some(&["a".into()]), &known).unwrap(),
            ["sparse-checkout", "set", "--cone", "a"]
        );
        assert!(folder_args(Some(&["c".into()]), &known).is_err());
        assert!(folder_args(Some(&["-x".into()]), &known).is_err());
        assert_eq!(
            folder_args(None, &known).unwrap(),
            ["sparse-checkout", "disable"]
        );
    }

    #[test]
    fn single_branch_is_read_from_refspecs() {
        assert_eq!(
            single_branch(&["+refs/heads/main:refs/remotes/origin/main"]).as_deref(),
            Some("main")
        );
        assert_eq!(
            single_branch(&["+refs/heads/*:refs/remotes/origin/*"]),
            None
        );
        assert_eq!(single_branch(&[]), None);
    }

    #[test]
    fn more_history_goes_a_year_past_the_boundary() {
        // 2025-06-15 12:00 UTC
        let t = 1_749_988_800;
        assert_eq!(day(t), "2025-06-15");
        assert_eq!(
            more_args("origin", More::Year, Some(t)).join(" "),
            "fetch --progress --shallow-since=2024-06-15 origin"
        );
        assert_eq!(year_before("2024-02-29"), "2023-02-28");
        assert_eq!(
            more_args("origin", More::Commits, Some(t)).join(" "),
            "fetch --progress --deepen=1000 origin"
        );
        assert_eq!(
            more_args("origin", More::All, None).join(" "),
            "fetch --progress --unshallow origin"
        );
    }
}
