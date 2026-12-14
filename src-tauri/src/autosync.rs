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
use std::path::Path;
use std::sync::Mutex;

use crate::git;
use crate::reshape::{git_path, kind_in_progress};

/// Held by every fetch the app runs, so two never write the same refs at once. Fetches the user
/// asked for wait for it; background fetches skip when it is taken.
static FETCH: Mutex<()> = Mutex::new(());

/// Runs a fetch the user asked for (Sync, Pull), after any background fetch has finished.
pub fn exclusive<T>(f: impl FnOnce() -> T) -> T {
    let _guard = FETCH.lock().unwrap_or_else(|e| e.into_inner());
    f()
}

/// Environment for git calls nobody asked for: the credential manager may answer from its store
/// but must not open a sign-in window.
const QUIET: &[(&str, &str)] = &[("GCM_INTERACTIVE", "never")];

fn remotes(repo: &Path) -> Vec<String> {
    git::try_run(repo, &["remote"])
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
fn remote_heads(repo: &Path, remote: &str) -> Result<BTreeMap<String, String>, String> {
    let out = git::run_env(repo, &["ls-remote", "--heads", remote], QUIET)?;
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
fn tracking(repo: &Path, remote: &str) -> BTreeMap<String, String> {
    let prefix = format!("refs/remotes/{remote}/");
    git::try_run(
        repo,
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
fn remote_moved(repo: &Path, remote: &str) -> bool {
    match remote_heads(repo, remote) {
        Ok(theirs) => theirs != tracking(repo, remote),
        Err(_) => false,
    }
}

/// Everything under `refs/remotes`, to tell whether a fetch changed anything.
fn all_tracking(repo: &Path) -> String {
    git::try_run(
        repo,
        &[
            "for-each-ref",
            "--format=%(refname) %(objectname)",
            "refs/remotes/",
        ],
    )
    .unwrap_or_default()
}

/// Why a background fetch should not run now, if it should not.
fn busy(repo: &Path) -> Option<&'static str> {
    match kind_in_progress(repo) {
        Ok("none") => {}
        Ok(_) => return Some("an operation is in progress"),
        Err(_) => return Some("not a repository"),
    }
    if git_path(repo, "index.lock")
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
pub fn background_fetch(repo: &Path, full: bool) -> Result<bool, String> {
    let Ok(_guard) = FETCH.try_lock() else {
        return Ok(false);
    };
    if busy(repo).is_some() {
        return Ok(false);
    }
    let targets: Vec<String> = remotes(repo)
        .into_iter()
        .filter(|r| full || remote_moved(repo, r))
        .collect();
    if targets.is_empty() {
        return Ok(false);
    }
    let before = all_tracking(repo);
    let mut errors = Vec::new();
    for remote in &targets {
        // Something may have started since the check; leave it alone.
        if busy(repo).is_some() {
            break;
        }
        if let Err(e) = git::run_env(repo, &fetch_args(remote), QUIET) {
            errors.push(format!("{remote}: {e}"));
        }
    }
    let changed = all_tracking(repo) != before;
    if !changed && errors.len() == targets.len() {
        return Err(errors.join("\n"));
    }
    Ok(changed)
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::path::PathBuf;
    use std::process::Command;

    /// The fetch lock is global; tests that take it must not overlap.
    static SERIAL: Mutex<()> = Mutex::new(());
    fn serial() -> std::sync::MutexGuard<'static, ()> {
        SERIAL.lock().unwrap_or_else(|e| e.into_inner())
    }

    fn sh(dir: &Path, args: &[&str]) -> String {
        let out = Command::new("git")
            .arg("-C")
            .arg(dir)
            .args(args)
            .output()
            .expect("git");
        assert!(
            out.status.success(),
            "git {args:?}: {}",
            String::from_utf8_lossy(&out.stderr)
        );
        String::from_utf8_lossy(&out.stdout).trim().to_string()
    }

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
        let _serial = serial();
        let (_hub, other, work) = setup("moved");
        assert!(!background_fetch(&work, false).unwrap(), "nothing new yet");

        commit(&other, "merged on GitHub");
        sh(&other, &["push", "-q", "origin", "main"]);
        assert!(background_fetch(&work, false).unwrap());
        assert_eq!(
            sh(&work, &["rev-parse", "origin/main"]),
            sh(&other, &["rev-parse", "HEAD"])
        );
        // No FETCH_HEAD from a background fetch.
        assert!(!git_path(&work, "FETCH_HEAD").unwrap().exists());
        assert!(!background_fetch(&work, false).unwrap());
    }

    #[test]
    fn a_deleted_remote_branch_counts_as_a_change() {
        let _serial = serial();
        let (_hub, other, work) = setup("deleted");
        sh(&other, &["push", "-q", "origin", "main:feature"]);
        assert!(background_fetch(&work, false).unwrap());
        sh(&other, &["push", "-q", "origin", "--delete", "feature"]);
        assert!(background_fetch(&work, false).unwrap());
        assert_eq!(sh(&work, &["branch", "-r", "--list", "origin/feature"]), "");
    }

    #[test]
    fn skips_while_an_operation_or_a_lock_is_in_the_way() {
        let _serial = serial();
        let (_hub, other, work) = setup("busy");
        commit(&other, "new");
        sh(&other, &["push", "-q", "origin", "main"]);

        let lock = git_path(&work, "index.lock").unwrap();
        std::fs::write(&lock, "").unwrap();
        assert!(!background_fetch(&work, true).unwrap());
        std::fs::remove_file(&lock).unwrap();

        let merge_head = git_path(&work, "MERGE_HEAD").unwrap();
        std::fs::write(&merge_head, sh(&work, &["rev-parse", "HEAD"])).unwrap();
        assert!(!background_fetch(&work, true).unwrap());
        std::fs::remove_file(&merge_head).unwrap();

        assert!(background_fetch(&work, true).unwrap());
    }

    #[test]
    fn skips_while_another_fetch_runs() {
        let _serial = serial();
        let (_hub, other, work) = setup("concurrent");
        commit(&other, "new");
        sh(&other, &["push", "-q", "origin", "main"]);
        let skipped = exclusive(|| background_fetch(&work, true).unwrap());
        assert!(!skipped);
        assert!(background_fetch(&work, true).unwrap());
    }
}
