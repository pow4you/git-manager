//! Worktrees: more than one checked-out folder of the same repository (`git worktree`).
//!
//! The sidebar lists them from `git worktree list --porcelain`, with the number of uncommitted
//! changes in each. New ones go next to the main folder as `<repo>-<branch>` unless another
//! folder is picked. Removing one with changes is refused until the caller has shown the changes
//! and asked (`force`). The main worktree and the one open in the app are never removed.

use std::path::{Path, PathBuf};

use serde::Serialize;

use crate::core::repo_ctx::RepoCtx;
use crate::core::repo_state::kind_in_progress;
use crate::services::runs;
use crate::services::branches::names;
use crate::services::undo::timeline::keep_left_behind;

/// One worktree of the repository.
#[derive(Serialize, Debug, Clone, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct Worktree {
    /// Its folder, as git prints it.
    pub path: String,
    /// The folder's name, for the list.
    pub name: String,
    /// The checked-out branch, without `refs/heads/`; None when detached or bare.
    pub branch: Option<String>,
    /// The checked-out commit; None for a bare repository or before the first commit.
    pub head: Option<String>,
    /// The repository's own folder (the first entry); it cannot be removed.
    pub main: bool,
    /// The worktree open in the app.
    pub current: bool,
    pub bare: bool,
    /// `git worktree lock` was used; the reason, empty when none was given.
    pub locked: Option<String>,
    /// The folder is gone; `git worktree prune` forgets it.
    pub missing: bool,
    /// Uncommitted changes (`git status` entries); None when the folder could not be read.
    pub changes: Option<usize>,
}

/// One block of `git worktree list --porcelain`, before the changes are counted.
fn parse(out: &str) -> Vec<Worktree> {
    let mut list = Vec::new();
    for block in out.split("\n\n") {
        let mut w = Worktree {
            path: String::new(),
            name: String::new(),
            branch: None,
            head: None,
            main: list.is_empty(),
            current: false,
            bare: false,
            locked: None,
            missing: false,
            changes: None,
        };
        for line in block.lines() {
            let (key, value) = line.split_once(' ').unwrap_or((line, ""));
            match key {
                "worktree" => w.path = value.to_string(),
                "HEAD" => w.head = Some(value.to_string()).filter(|h| h.chars().any(|c| c != '0')),
                "branch" => {
                    w.branch = Some(
                        value
                            .strip_prefix("refs/heads/")
                            .unwrap_or(value)
                            .to_string(),
                    )
                }
                "bare" => w.bare = true,
                "locked" => w.locked = Some(value.to_string()),
                "prunable" => w.missing = true,
                _ => {}
            }
        }
        if w.path.is_empty() {
            continue;
        }
        w.name = Path::new(&w.path)
            .file_name()
            .map(|n| n.to_string_lossy().into_owned())
            .unwrap_or_else(|| w.path.clone());
        list.push(w);
    }
    list
}

/// A path in a form that compares equal however it was spelled (slashes, case on Windows).
fn same_folder(a: &Path, b: &Path) -> bool {
    match (a.canonicalize(), b.canonicalize()) {
        (Ok(a), Ok(b)) => a == b,
        _ => a == b,
    }
}

/// The top folder of the worktree that `repo` is in.
fn toplevel(ctx: &RepoCtx) -> PathBuf {
    ctx.try_run(&["rev-parse", "--show-toplevel"])
        .map(|s| PathBuf::from(s.trim()))
        .unwrap_or_else(|| ctx.path().to_path_buf())
}

/// The `git status` lines of a worktree: what would be lost by removing it. Ignored files and
/// folders come last, marked `!!` (git deletes them with the folder too).
pub fn changes(worktree: &RepoCtx) -> Result<Vec<String>, String> {
    let out = worktree.run(
        &[
            "status",
            "--porcelain=v1",
            "--untracked-files=all",
            "--ignored=matching",
        ],
    )?;
    let (ignored, changed): (Vec<String>, Vec<String>) = out
        .lines()
        .filter(|l| !l.trim().is_empty())
        .map(String::from)
        .partition(|l| l.starts_with("!!"));
    Ok(changed.into_iter().chain(ignored).collect())
}

/// Uncommitted changes among `changes` lines, without ignored files.
fn changed_count(lines: &[String]) -> usize {
    lines.iter().filter(|l| !l.starts_with("!!")).count()
}

/// Every worktree of the repository, the main one first, with its changes counted.
pub fn list(ctx: &RepoCtx) -> Result<Vec<Worktree>, String> {
    let out = ctx.run(&["worktree", "list", "--porcelain"])?;
    let here = toplevel(ctx);
    let mut list = parse(&out);
    // Where commands run on commits is the app's own business.
    list.retain(|w| !runs::is_managed(ctx, &w.path));
    for w in &mut list {
        let folder = Path::new(&w.path);
        w.current = same_folder(folder, &here);
        if !w.bare && !w.missing && !folder.exists() {
            w.missing = true;
        }
        if !w.bare && !w.missing {
            w.changes = ctx
                .at(folder)
                .run(&["status", "--porcelain=v1", "--untracked-files=all"])
            .ok()
            .map(|out| out.lines().filter(|l| !l.trim().is_empty()).count());
        }
    }
    Ok(list)
}

/// The other worktrees when this is the repository's main one, else none. Their changes are not
/// counted.
pub fn linked(ctx: &RepoCtx) -> Vec<Worktree> {
    let out = ctx.try_run(&["worktree", "list", "--porcelain"]);
    let mut list = parse(&out.unwrap_or_default()).into_iter();
    match list.next() {
        Some(main) if same_folder(Path::new(&main.path), ctx.path()) => list.filter(|w| !runs::is_managed(ctx, &w.path)).collect(),
        _ => Vec::new(),
    }
}

/// The worktree other than this one that has `branch` checked out, if any.
pub fn checked_out_elsewhere(ctx: &RepoCtx, branch: &str) -> Option<Worktree> {
    list(ctx)
        .ok()?
        .into_iter()
        .find(|w| !w.current && w.branch.as_deref() == Some(branch))
}

/// A folder name from a branch name: `feat/login` → `feat-login`.
fn folder_part(name: &str) -> String {
    let s: String = name
        .chars()
        .map(|c| {
            if c.is_alphanumeric() || c == '-' || c == '_' || c == '.' {
                c
            } else {
                '-'
            }
        })
        .collect();
    let s = s.trim_matches('-').to_string();
    if s.is_empty() { "worktree".into() } else { s }
}

/// Where a new worktree for `name` goes by default: next to the main folder, as
/// `<repo>-<name>`, with `-2`, `-3`... when that folder exists.
pub fn default_path(ctx: &RepoCtx, name: &str) -> Result<String, String> {
    let all = list(ctx)?;
    // A missing worktree keeps its path registered until it is pruned; git refuses to reuse it.
    let registered = |p: &Path| all.iter().any(|w| Path::new(&w.path) == p);
    let main = all
        .first()
        .cloned()
        .map(|w| PathBuf::from(w.path))
        .unwrap_or_else(|| toplevel(ctx));
    let parent = main
        .parent()
        .ok_or("The repository has no parent folder.")?;
    let base = format!(
        "{}-{}",
        main.file_name()
            .map(|n| n.to_string_lossy().into_owned())
            .unwrap_or_default(),
        folder_part(name)
    );
    let mut candidate = parent.join(&base);
    let mut n = 2;
    while candidate.exists() || registered(&candidate) {
        candidate = parent.join(format!("{base}-{n}"));
        n += 1;
    }
    Ok(candidate.to_string_lossy().into_owned())
}

/// The arguments of `git worktree add`: a new branch at `start`, the local branch `start`, or
/// `start` detached.
pub fn add_args(ctx: &RepoCtx, path: &str, start: &str, new_branch: Option<&str>) -> Vec<String> {
    let mut args = vec!["worktree".to_string(), "add".to_string()];
    match new_branch.map(str::trim).filter(|b| !b.is_empty()) {
        Some(b) => args.extend(["-b".to_string(), b.to_string()]),
        None if ctx.rev(&format!("refs/heads/{start}")).is_none() => args.push("--detach".into()),
        None => {}
    }
    args.extend([path.to_string(), start.to_string()]);
    args
}

/// Make a worktree. Without a new branch, a local branch is checked out there and anything else
/// (a commit, a tag, a remote branch) is checked out detached. Refuses a branch that is checked
/// out in another worktree, saying which.
pub fn add(
    ctx: &RepoCtx,
    path: &str,
    start: &str,
    new_branch: Option<&str>,
) -> Result<String, String> {
    let _lane = ctx.write_lane();
    let path = path.trim();
    if path.is_empty() {
        return Err("Pick a folder for the worktree.".into());
    }
    if Path::new(path).exists()
        && Path::new(path)
            .read_dir()
            .map(|mut d| d.next().is_some())
            .unwrap_or(true)
    {
        return Err(format!("{path} already exists and is not empty."));
    }
    if new_branch.is_none_or(|b| b.trim().is_empty())
        && let Some(w) = checked_out_elsewhere(ctx, start)
    {
        return Err(format!(
            "{start} is already checked out in {}. Open that worktree, or make a new branch for this one.",
            w.path
        ));
    }
    if let Some(b) = new_branch.map(str::trim).filter(|b| !b.is_empty()) {
        names::check(ctx, b, None)?;
    }
    let args = add_args(ctx, path, start, new_branch);
    let refs: Vec<&str> = args.iter().map(String::as_str).collect();
    ctx.run(&refs)?;
    Ok(format!("Made a worktree in {path}."))
}

/// Remove a worktree's folder and git's record of it. A worktree with uncommitted changes (or
/// ignored files) is removed only with `force`, and only when its `changes` are still exactly
/// `seen`, the list the user was shown and agreed to lose. The main worktree, the one open in the
/// app, a locked one and one in the middle of a rebase, merge or other operation are refused.
pub fn remove(ctx: &RepoCtx, path: &str, force: bool, seen: &[String]) -> Result<String, String> {
    let _lane = ctx.write_lane();
    let all = list(ctx)?;
    let w = all
        .iter()
        .find(|w| same_folder(Path::new(&w.path), Path::new(path)))
        .ok_or_else(|| format!("{path} is not a worktree of this repository."))?;
    if w.main {
        return Err("The repository's own folder cannot be removed as a worktree.".into());
    }
    if w.current {
        return Err("This worktree is open. Switch to another one first.".into());
    }
    if let Some(reason) = &w.locked {
        let why = if reason.is_empty() {
            String::new()
        } else {
            format!(" ({reason})")
        };
        return Err(format!(
            "{} is locked{why}. Unlock it with `git worktree unlock` first.",
            w.name
        ));
    }
    if w.missing {
        ctx.run(&["worktree", "prune", "--expire=now"])?;
        if list(ctx)?.iter().any(|x| x.path == w.path) {
            return Err(format!("git kept {} on the list.", w.name));
        }
        return Ok(format!("Forgot {}, whose folder was gone.", w.name));
    }
    let folder = Path::new(&w.path);
    match kind_in_progress(&ctx.at(folder)) {
        Ok("none") => {}
        Ok(kind) => {
            return Err(format!(
                "{} is in the middle of a {kind}. Finish or abort it there first.",
                w.name
            ));
        }
        Err(e) => return Err(e),
    }
    let now = changes(&ctx.at(folder))?;
    if !now.is_empty() && (!force || now != seen) {
        return Err(if force {
            format!(
                "{} changed since you looked. Look at its changes again.",
                w.name
            )
        } else if changed_count(&now) > 0 {
            format!("{} has uncommitted changes.", w.name)
        } else {
            format!("{} has ignored files that would be deleted.", w.name)
        });
    }
    let mut said = format!("Removed the worktree {}.", w.name);
    if changed_count(&now) > 0 {
        let too_large = keep_left_behind(&ctx.at(folder), &w.name)?;
        said += " Its uncommitted changes are in the Archive";
        said += &match too_large.is_empty() {
            true => ".".to_string(),
            false => format!(", without {}: too large.", too_large.join(", ")),
        };
    }
    let mut args = vec!["worktree", "remove"];
    if !now.is_empty() {
        args.push("--force");
    }
    args.push(&w.path);
    ctx.run(&args)?;
    Ok(said)
}

/// Forget worktrees whose folders are gone.
pub fn prune(ctx: &RepoCtx) -> Result<String, String> {
    let _lane = ctx.write_lane();
    ctx.run(&["worktree", "prune", "--expire=now"])?;
    Ok("Forgot worktrees whose folders were gone.".into())
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::checks::test_git::sh;


    fn repo(name: &str) -> PathBuf {
        let root =
            std::env::temp_dir().join(format!("git-manager-wt-{}-{name}", std::process::id()));
        let _ = std::fs::remove_dir_all(&root);
        let dir = root.join("app");
        std::fs::create_dir_all(&dir).unwrap();
        sh(&dir, &["init", "-q", "-b", "main"]);
        sh(&dir, &["config", "user.name", "T"]);
        sh(&dir, &["config", "user.email", "t@example.com"]);
        sh(&dir, &["commit", "-q", "--allow-empty", "-m", "first"]);
        dir
    }

    #[test]
    fn parses_porcelain() {
        let out = "worktree /a/app\nHEAD 1111111111111111111111111111111111111111\nbranch refs/heads/main\n\nworktree /a/app-x\nHEAD 2222222222222222222222222222222222222222\ndetached\nlocked moving\n\nworktree /a/gone\nHEAD 3333333333333333333333333333333333333333\nbranch refs/heads/feat/y\nprunable gitdir file points to non-existent location\n";
        let list = parse(out);
        assert_eq!(list.len(), 3);
        assert!(list[0].main && !list[1].main);
        assert_eq!(list[0].branch.as_deref(), Some("main"));
        assert_eq!(list[1].branch, None);
        assert_eq!(list[1].locked.as_deref(), Some("moving"));
        assert_eq!(list[1].name, "app-x");
        assert_eq!(list[2].branch.as_deref(), Some("feat/y"));
        assert!(list[2].missing);
    }

    #[test]
    fn adds_lists_and_removes() {
        let dir = repo("cycle");
        let ctx = RepoCtx::open(&dir);
        let path = default_path(&ctx, "feat/login").unwrap();
        assert!(path.ends_with("app-feat-login"), "{path}");
        add(&ctx, &path, "main", Some("feat/login")).unwrap();

        let list = list(&ctx).unwrap();
        assert_eq!(list.len(), 2);
        assert!(list[0].current && list[0].main);
        assert_eq!(list[1].branch.as_deref(), Some("feat/login"));
        assert_eq!(list[1].changes, Some(0));

        // The branch is taken; checking it out again is refused with the folder named.
        let err = add(
            &ctx,
            &default_path(&ctx, "again").unwrap(),
            "feat/login",
            None,
        )
        .unwrap_err();
        assert!(err.contains("already checked out"), "{err}");
        assert!(checked_out_elsewhere(&ctx, "feat/login").is_some());

        std::fs::write(Path::new(&path).join("new.txt"), "x").unwrap();
        assert_eq!(changes(&ctx.at(&path)).unwrap().len(), 1);
        assert!(
            remove(&ctx, &path, false, &[])
                .unwrap_err()
                .contains("uncommitted")
        );
        let seen = changes(&ctx.at(&path)).unwrap();
        std::fs::write(Path::new(&path).join("later.txt"), "y").unwrap();
        assert!(
            remove(&ctx, &path, true, &seen)
                .unwrap_err()
                .contains("changed since"),
            "a change the user did not see stops the removal"
        );
        let seen = changes(&ctx.at(&path)).unwrap();
        remove(&ctx, &path, true, &seen).unwrap();
        assert_eq!(super::list(&ctx).unwrap().len(), 1);
        assert!(
            remove(&ctx, dir.to_str().unwrap(), true, &[]).is_err(),
            "main is never removed"
        );
    }

    #[test]
    fn a_commit_is_checked_out_detached() {
        let dir = repo("detached");
        let ctx = RepoCtx::open(&dir);
        let head = sh(&dir, &["rev-parse", "HEAD"]);
        let args = add_args(&ctx, "/x", &head, None);
        assert!(args.contains(&"--detach".to_string()));
        assert!(!add_args(&ctx, "/x", "main", None).contains(&"--detach".to_string()));
    }

    #[test]
    fn a_missing_folder_is_pruned() {
        let dir = repo("missing");
        let ctx = RepoCtx::open(&dir);
        let path = default_path(&ctx, "tmp").unwrap();
        add(&ctx, &path, "main", Some("tmp")).unwrap();
        std::fs::remove_dir_all(&path).unwrap();
        let w = super::list(&ctx).unwrap().into_iter().nth(1).unwrap();
        assert!(w.missing);
        remove(&ctx, &path, false, &[]).unwrap();
        assert_eq!(super::list(&ctx).unwrap().len(), 1);
        // The folder name is free again for the next worktree.
        assert_eq!(default_path(&ctx, "tmp").unwrap(), path);
    }

    #[test]
    fn ignored_files_are_listed_and_need_agreement() {
        let dir = repo("ignored");
        let ctx = RepoCtx::open(&dir);
        std::fs::write(dir.join(".gitignore"), ".env\n").unwrap();
        sh(&dir, &["add", ".gitignore"]);
        sh(&dir, &["commit", "-q", "-m", "ignore"]);
        let path = default_path(&ctx, "env").unwrap();
        add(&ctx, &path, "main", Some("env")).unwrap();
        std::fs::write(Path::new(&path).join(".env"), "SECRET=1").unwrap();
        let seen = changes(&ctx.at(&path)).unwrap();
        assert_eq!(seen, vec!["!! .env".to_string()]);
        assert_eq!(
            super::list(&ctx).unwrap()[1].changes,
            Some(0),
            "ignored files are not changes"
        );
        assert!(
            remove(&ctx, &path, false, &[])
                .unwrap_err()
                .contains("ignored")
        );
        remove(&ctx, &path, true, &seen).unwrap();
    }

    #[test]
    fn a_registered_missing_path_is_not_offered() {
        let dir = repo("registered");
        let ctx = RepoCtx::open(&dir);
        let path = default_path(&ctx, "x").unwrap();
        add(&ctx, &path, "main", Some("x")).unwrap();
        std::fs::remove_dir_all(&path).unwrap();
        assert_ne!(default_path(&ctx, "x").unwrap(), path);
    }

    #[test]
    fn undo_leaves_a_branch_checked_out_elsewhere_alone() {
        let dir = repo("undo");
        let ctx = RepoCtx::open(&dir);
        let first = sh(&dir, &["rev-parse", "HEAD"]);
        sh(&dir, &["branch", "side"]);
        sh(&dir, &["commit", "-q", "--allow-empty", "-m", "second"]);
        let second = sh(&dir, &["rev-parse", "HEAD"]);
        sh(&dir, &["branch", "-f", "side", &second]);
        let lane = ctx.write_lane();
        crate::services::undo::record(
            &ctx,
            "Move side",
            vec![crate::services::undo::RefChange::branch(
                "side",
                Some(first),
                Some(second),
            )],
        )
        .unwrap();
        drop(lane);
        let path = default_path(&ctx, "side").unwrap();
        add(&ctx, &path, "side", None).unwrap();
        let err = crate::services::undo::undo_last(&ctx).unwrap_err();
        assert!(err.contains("checked out in the worktree"), "{err}");
    }
}
