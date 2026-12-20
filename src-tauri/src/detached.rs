//! Work on a detached HEAD that cannot be lost: commits that no branch, tag or remote has are
//! kept under `refs/git-manager/detached/<sha>`, so switching away (or git's gc) never loses
//! them. Checked whenever the branches are read, so commits made outside the app count too.

use std::path::Path;

use crate::git;

/// Where kept detached work lives.
pub const PREFIX: &str = "refs/git-manager/detached/";

/// Commits reachable from `tip` that no branch, tag or remote has.
pub fn unsaved(repo: &Path, tip: &str) -> usize {
    git::try_run(repo, &["rev-list", "--count", tip, "--not", "--branches", "--tags", "--remotes"])
        .and_then(|n| n.trim().parse().ok())
        .unwrap_or(0)
}

/// On a detached HEAD with commits on no branch: keeps them under a hidden ref (replacing kept
/// refs that are now part of it) and returns how many there are. Kept refs whose commits a
/// branch, tag or remote has by now are pruned. Quiet during a rebase or merge, whose HEAD is
/// detached on purpose.
pub fn guard(repo: &Path) -> usize {
    prune(repo);
    if git::try_run(repo, &["symbolic-ref", "-q", "HEAD"]).is_some() {
        return 0;
    }
    if crate::repo_state::kind_in_progress(repo).map(|k| k != "none").unwrap_or(true) {
        return 0;
    }
    let Some(head) = git::rev(repo, "HEAD") else {
        return 0;
    };
    let count = unsaved(repo, &head);
    if count == 0 {
        return 0;
    }
    let name = format!("{PREFIX}{head}");
    if git::rev(repo, &name).is_none() {
        let _ = git::run(repo, &["update-ref", "-m", "git-manager: keep detached work", &name, &head]);
        // Earlier kept tips that this one contains are kept through it now.
        for (r, sha) in kept(repo) {
            if sha != head && git::is_ancestor(repo, &sha, &head).unwrap_or(false) {
                let _ = git::run(repo, &["update-ref", "-d", &r]);
            }
        }
    }
    count
}

/// Kept detached tips: (ref, commit).
pub fn kept(repo: &Path) -> Vec<(String, String)> {
    git::try_run(repo, &["for-each-ref", "--format=%(refname) %(objectname)", PREFIX])
        .unwrap_or_default()
        .lines()
        .filter_map(|l| l.split_once(' ').map(|(r, s)| (r.to_string(), s.to_string())))
        .collect()
}

/// Drop kept tips whose commits are all on a branch, tag or remote now.
fn prune(repo: &Path) {
    for (r, sha) in kept(repo) {
        if unsaved(repo, &sha) == 0 {
            let _ = git::run(repo, &["update-ref", "-d", &r]);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::test_git::sh;

    fn repo(name: &str) -> std::path::PathBuf {
        let dir = std::env::temp_dir().join(format!("git-manager-detached-{}-{name}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).unwrap();
        sh(&dir, &["init", "-q", "-b", "main"]);
        sh(&dir, &["commit", "-q", "--allow-empty", "-m", "first"]);
        dir
    }

    #[test]
    fn commits_on_a_detached_head_are_kept_after_switching_away() {
        let dir = repo("keep");
        sh(&dir, &["switch", "-q", "--detach"]);
        assert_eq!(guard(&dir), 0, "nothing new yet");
        sh(&dir, &["commit", "-q", "--allow-empty", "-m", "a"]);
        sh(&dir, &["commit", "-q", "--allow-empty", "-m", "b"]);
        let b = sh(&dir, &["rev-parse", "HEAD"]);
        assert_eq!(guard(&dir), 2);
        assert_eq!(kept(&dir).len(), 1);
        sh(&dir, &["switch", "-q", "main"]);
        sh(&dir, &["reflog", "expire", "--expire=now", "--all"]);
        sh(&dir, &["gc", "-q", "--prune=now"]);
        assert_eq!(sh(&dir, &["cat-file", "-t", &b]), "commit");
        assert_eq!(guard(&dir), 0, "on a branch now");
        assert_eq!(kept(&dir), vec![(format!("{PREFIX}{b}"), b)], "still kept");
    }

    #[test]
    fn a_kept_tip_goes_once_a_branch_has_it() {
        let dir = repo("prune");
        sh(&dir, &["switch", "-q", "--detach"]);
        sh(&dir, &["commit", "-q", "--allow-empty", "-m", "a"]);
        guard(&dir);
        sh(&dir, &["commit", "-q", "--allow-empty", "-m", "b"]);
        guard(&dir);
        assert_eq!(kept(&dir).len(), 1, "the newer tip replaces the older one");
        sh(&dir, &["switch", "-q", "-c", "saved"]);
        assert_eq!(guard(&dir), 0);
        assert!(kept(&dir).is_empty());
    }
}
