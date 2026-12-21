//! Keeping remote-tracking branches current without a click.
//!
//! The app fetches in the background (on focus, on a timer, see the `fetchMinutes` setting) so a
//! pull request merged on GitHub shows up without pressing anything. A quick check comes first:
//! `git ls-remote --heads` asks each remote for its branch tips, which is one small request, and
//! only remotes whose tips differ from `refs/remotes/<remote>/*` are fetched.
//!
//! A background fetch never gets in the way: it is skipped while a rebase, merge, cherry-pick or
//! revert is in progress, while `index.lock` is held, and while another fetch runs. It writes no
//! `FETCH_HEAD`, starts no auto-maintenance, and never opens a credential prompt.

use std::collections::BTreeMap;
use std::sync::Mutex;

use crate::core::repo_ctx::RepoCtx;
use crate::core::repo_state::{git_path, kind_in_progress};
use crate::services::tags;

/// Held by every fetch the app runs, whatever the repository, so two never write the same refs at
/// once. Fetches the user asked for wait for it; background fetches skip when it is taken.
#[derive(Default)]
struct Fetching(Mutex<()>);

/// Runs a fetch the user asked for (Sync, Pull), after any background fetch has finished.
pub fn exclusive<T>(ctx: &RepoCtx, f: impl FnOnce() -> T) -> T {
    let fetching = ctx.shared::<Fetching>();
    let _guard = fetching.0.lock().unwrap_or_else(|e| e.into_inner());
    f()
}

/// Fetches every remote (Sync) and asks them for their tags.
pub fn fetch_all(ctx: &RepoCtx) -> Result<String, String> {
    let out = exclusive(ctx, || ctx.run(&["fetch", "--all", "--prune"]))?;
    tags::refresh(ctx);
    Ok(out)
}

/// The check nobody asked for (focus, timer): [`background_fetch`], and with `full` also the
/// remotes' tags. True when a remote-tracking branch moved.
pub fn check(ctx: &RepoCtx, full: bool) -> Result<bool, String> {
    let changed = background_fetch(ctx, full)?;
    if full {
        tags::refresh(ctx);
    }
    Ok(changed)
}

/// Environment for git calls nobody asked for: the credential manager may answer from its store
/// but must not open a sign-in window.
const QUIET: &[(&str, &str)] = &[("GCM_INTERACTIVE", "never")];

fn remotes(ctx: &RepoCtx) -> Vec<String> {
    ctx.try_run(&["remote"])
        .map(|s| {
            s.lines()
                .map(str::trim)
                .filter(|l| !l.is_empty())
                .map(String::from)
                .collect()
        })
        .unwrap_or_default()
}

/// Branch tips as `refs/remotes/<remote>/...` would hold them, from `git ls-remote --heads`.
fn remote_heads(ctx: &RepoCtx, remote: &str) -> Result<BTreeMap<String, String>, String> {
    let out = ctx.run_env(&["ls-remote", "--heads", remote], QUIET)?;
    Ok(out
        .lines()
        .filter_map(|l| {
            let (hash, name) = l.split_once('\t')?;
            let branch = name.trim().strip_prefix("refs/heads/")?;
            Some((
                format!("refs/remotes/{remote}/{branch}"),
                hash.trim().to_string(),
            ))
        })
        .collect())
}

/// What `refs/remotes/<remote>/*` holds now, without the symbolic `HEAD`.
fn tracking(ctx: &RepoCtx, remote: &str) -> BTreeMap<String, String> {
    let prefix = format!("refs/remotes/{remote}/");
    ctx.try_run(
        &["for-each-ref", "--format=%(refname) %(objectname)", &prefix],
    )
    .unwrap_or_default()
    .lines()
    .filter_map(|l| l.split_once(' '))
    .filter(|(name, _)| *name != format!("{prefix}HEAD"))
    .map(|(n, h)| (n.to_string(), h.to_string()))
    .collect()
}

/// True when a fetch of `remote` would change its remote-tracking branches. A remote that cannot
/// be reached counts as unchanged; the next check tries again.
fn remote_moved(ctx: &RepoCtx, remote: &str) -> bool {
    match remote_heads(ctx, remote) {
        Ok(theirs) => theirs != tracking(ctx, remote),
        Err(_) => false,
    }
}

/// Everything under `refs/remotes`, to tell whether a fetch changed anything.
fn all_tracking(ctx: &RepoCtx) -> String {
    ctx.try_run(
        &[
            "for-each-ref",
            "--format=%(refname) %(objectname)",
            "refs/remotes/",
        ],
    )
    .unwrap_or_default()
}

/// Why a background fetch should not run now, if it should not.
fn busy(ctx: &RepoCtx) -> Option<&'static str> {
    match kind_in_progress(ctx) {
        Ok("none") => {}
        Ok(_) => return Some("an operation is in progress"),
        Err(_) => return Some("not a repository"),
    }
    if git_path(ctx, "index.lock")
        .map(|p| p.exists())
        .unwrap_or(true)
    {
        return Some("index.lock is held");
    }
    None
}

/// The arguments of a fetch nobody watches: no `FETCH_HEAD`, no auto-maintenance.
fn fetch_args(remote: &str) -> [&str; 6] {
    [
        "fetch",
        "--prune",
        "--quiet",
        "--no-write-fetch-head",
        "--no-auto-maintenance",
        remote,
    ]
}

/// Fetches in the background. With `full`, every remote is fetched; otherwise only remotes whose
/// branch tips moved, after a quick `ls-remote`. Returns true when a remote-tracking branch
/// changed, so the caller reloads. Skips quietly (false) when it would get in the way.
pub fn background_fetch(ctx: &RepoCtx, full: bool) -> Result<bool, String> {
    let fetching = ctx.shared::<Fetching>();
    let Ok(_guard) = fetching.0.try_lock() else {
        return Ok(false);
    };
    if busy(ctx).is_some() {
        return Ok(false);
    }
    let targets: Vec<String> = remotes(ctx)
        .into_iter()
        .filter(|r| full || remote_moved(ctx, r))
        .collect();
    if targets.is_empty() {
        return Ok(false);
    }
    let before = all_tracking(ctx);
    let mut errors = Vec::new();
    for remote in &targets {
        // Something may have started since the check; leave it alone.
        if busy(ctx).is_some() {
            break;
        }
        if let Err(e) = ctx.run_env(&fetch_args(remote), QUIET) {
            errors.push(format!("{remote}: {e}"));
        }
    }
    let changed = all_tracking(ctx) != before;
    if !changed && errors.len() == targets.len() {
        return Err(errors.join("\n"));
    }
    Ok(changed)
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::path::Path;
    use crate::checks::test_git::sh;
    use std::path::PathBuf;

    fn temp(name: &str) -> PathBuf {
        let dir = std::env::temp_dir().join(format!(
            "git-manager-autosync-{}-{name}",
            std::process::id()
        ));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).unwrap();
        dir
    }

    fn commit(dir: &Path, msg: &str) {
        sh(
            dir,
            &[
                "-c",
                "user.name=T",
                "-c",
                "user.email=t@t",
                "commit",
                "--allow-empty",
                "-qm",
                msg,
            ],
        );
    }

    /// A bare "GitHub" repo, a clone of it, and a second clone standing in for a merge on GitHub.
    fn setup(name: &str) -> (PathBuf, PathBuf, PathBuf) {
        let root = temp(name);
        let hub = root.join("hub.git");
        sh(
            &root,
            &["init", "-q", "--bare", "-b", "main", hub.to_str().unwrap()],
        );
        let other = root.join("other");
        sh(
            &root,
            &[
                "clone",
                "-q",
                hub.to_str().unwrap(),
                other.to_str().unwrap(),
            ],
        );
        sh(&other, &["switch", "-q", "-c", "main"]);
        commit(&other, "first");
        sh(&other, &["push", "-q", "origin", "main"]);
        let work = root.join("work");
        sh(
            &root,
            &["clone", "-q", hub.to_str().unwrap(), work.to_str().unwrap()],
        );
        (hub, other, work)
    }

    #[test]
    fn quick_check_fetches_only_when_the_remote_moved() {
        let (_hub, other, work) = setup("moved");
        let ctx = RepoCtx::open(&work);
        assert!(!background_fetch(&ctx, false).unwrap(), "nothing new yet");

        commit(&other, "merged on GitHub");
        sh(&other, &["push", "-q", "origin", "main"]);
        assert!(background_fetch(&ctx, false).unwrap());
        assert_eq!(
            sh(&work, &["rev-parse", "origin/main"]),
            sh(&other, &["rev-parse", "HEAD"])
        );
        // No FETCH_HEAD from a background fetch.
        assert!(!git_path(&ctx, "FETCH_HEAD").unwrap().exists());
        assert!(!background_fetch(&ctx, false).unwrap());
    }

    #[test]
    fn a_deleted_remote_branch_counts_as_a_change() {
        let (_hub, other, work) = setup("deleted");
        let ctx = RepoCtx::open(&work);
        sh(&other, &["push", "-q", "origin", "main:feature"]);
        assert!(background_fetch(&ctx, false).unwrap());
        sh(&other, &["push", "-q", "origin", "--delete", "feature"]);
        assert!(background_fetch(&ctx, false).unwrap());
        assert_eq!(sh(&work, &["branch", "-r", "--list", "origin/feature"]), "");
    }

    #[test]
    fn skips_while_an_operation_or_a_lock_is_in_the_way() {
        let (_hub, other, work) = setup("busy");
        let ctx = RepoCtx::open(&work);
        commit(&other, "new");
        sh(&other, &["push", "-q", "origin", "main"]);

        let lock = git_path(&ctx, "index.lock").unwrap();
        std::fs::write(&lock, "").unwrap();
        assert!(!background_fetch(&ctx, true).unwrap());
        std::fs::remove_file(&lock).unwrap();

        let merge_head = git_path(&ctx, "MERGE_HEAD").unwrap();
        std::fs::write(&merge_head, sh(&work, &["rev-parse", "HEAD"])).unwrap();
        assert!(!background_fetch(&ctx, true).unwrap());
        std::fs::remove_file(&merge_head).unwrap();

        assert!(background_fetch(&ctx, true).unwrap());
    }

    #[test]
    fn skips_while_another_fetch_runs() {
        let (_hub, other, work) = setup("concurrent");
        let ctx = RepoCtx::open(&work);
        commit(&other, "new");
        sh(&other, &["push", "-q", "origin", "main"]);
        let skipped = exclusive(&ctx, || background_fetch(&ctx, true).unwrap());
        assert!(!skipped);
        assert!(background_fetch(&ctx, true).unwrap());
    }
}
