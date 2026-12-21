//! Work on a detached HEAD that cannot be lost: commits that no branch, tag or remote has are
//! kept under `refs/git-manager/detached/<sha>`, so switching away (or git's gc) never loses
//! them. Checked whenever the branches are read, so commits made outside the app count too.


use crate::core::repo_ctx::RepoCtx;

/// Where kept detached work lives.
pub const PREFIX: &str = "refs/git-manager/detached/";

/// Commits reachable from `tip` that no branch, tag or remote has.
pub fn unsaved(ctx: &RepoCtx, tip: &str) -> usize {
    ctx.try_run(&["rev-list", "--count", tip, "--not", "--branches", "--tags", "--remotes"])
        .and_then(|n| n.trim().parse().ok())
        .unwrap_or(0)
}

/// On a detached HEAD with commits on no branch: keeps them under a hidden ref (replacing kept
/// refs that are now part of it) and returns how many there are. Kept refs whose commits a
/// branch, tag or remote has by now are pruned. Quiet during a rebase or merge, whose HEAD is
/// detached on purpose. While something is changing it only counts; the next look keeps them.
pub fn guard(ctx: &RepoCtx) -> usize {
    let lane = ctx.try_write_lane();
    if lane.is_some() {
        prune(ctx);
    }
    if ctx.try_run(&["symbolic-ref", "-q", "HEAD"]).is_some() {
        return 0;
    }
    if crate::core::repo_state::kind_in_progress(ctx).map(|k| k != "none").unwrap_or(true) {
        return 0;
    }
    let Some(head) = ctx.rev("HEAD") else {
        return 0;
    };
    let count = unsaved(ctx, &head);
    if count == 0 {
        return 0;
    }
    let name = format!("{PREFIX}{head}");
    if lane.is_some() && ctx.rev(&name).is_none() {
        let _ = ctx.run(&["update-ref", "-m", "git-manager: keep detached work", &name, &head]);
        // Earlier kept tips that this one contains are kept through it now.
        for (r, sha) in kept(ctx) {
            if sha != head && ctx.is_ancestor(&sha, &head).unwrap_or(false) {
                let _ = ctx.run(&["update-ref", "-d", &r]);
            }
        }
    }
    count
}

/// Kept detached tips: (ref, commit).
pub fn kept(ctx: &RepoCtx) -> Vec<(String, String)> {
    ctx.try_run(&["for-each-ref", "--format=%(refname) %(objectname)", PREFIX])
        .unwrap_or_default()
        .lines()
        .filter_map(|l| l.split_once(' ').map(|(r, s)| (r.to_string(), s.to_string())))
        .collect()
}

/// Drop kept tips whose commits are all on a branch, tag or remote now.
fn prune(ctx: &RepoCtx) {
    for (r, sha) in kept(ctx) {
        if unsaved(ctx, &sha) == 0 {
            let _ = ctx.run(&["update-ref", "-d", &r]);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::checks::test_git::sh;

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
        let ctx = RepoCtx::open(&dir);
        sh(&dir, &["switch", "-q", "--detach"]);
        assert_eq!(guard(&ctx), 0, "nothing new yet");
        sh(&dir, &["commit", "-q", "--allow-empty", "-m", "a"]);
        sh(&dir, &["commit", "-q", "--allow-empty", "-m", "b"]);
        let b = sh(&dir, &["rev-parse", "HEAD"]);
        assert_eq!(guard(&ctx), 2);
        assert_eq!(kept(&ctx).len(), 1);
        sh(&dir, &["switch", "-q", "main"]);
        sh(&dir, &["reflog", "expire", "--expire=now", "--all"]);
        sh(&dir, &["gc", "-q", "--prune=now"]);
        assert_eq!(sh(&dir, &["cat-file", "-t", &b]), "commit");
        assert_eq!(guard(&ctx), 0, "on a branch now");
        assert_eq!(kept(&ctx), vec![(format!("{PREFIX}{b}"), b)], "still kept");
    }

    #[test]
    fn a_kept_tip_goes_once_a_branch_has_it() {
        let dir = repo("prune");
        let ctx = RepoCtx::open(&dir);
        sh(&dir, &["switch", "-q", "--detach"]);
        sh(&dir, &["commit", "-q", "--allow-empty", "-m", "a"]);
        guard(&ctx);
        sh(&dir, &["commit", "-q", "--allow-empty", "-m", "b"]);
        guard(&ctx);
        assert_eq!(kept(&ctx).len(), 1, "the newer tip replaces the older one");
        sh(&dir, &["switch", "-q", "-c", "saved"]);
        assert_eq!(guard(&ctx), 0);
        assert!(kept(&ctx).is_empty());
    }
}
