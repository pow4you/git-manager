//! The archive: what deleting would otherwise lose, kept under hidden refs and restorable for a
//! while. Deleted branches (local, or remote ones deleted in Clean up) and dropped or popped
//! stashes live under `refs/git-manager/archive/<kind>/<unix seconds>/<name>`; kept detached work
//! (see [`crate::services::rewrite::detached`]) is listed with them. Entries older than the days the user keeps
//! them are pruned when the archive is read, and so is the timeline.


use serde::Serialize;

use crate::core::git;
use crate::core::repo_ctx::RepoCtx;
use crate::core::repo_state::now;

const PREFIX: &str = "refs/git-manager/archive/";

/// One archived thing.
#[derive(Serialize, Debug, Clone, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct Archived {
    /// `branch`, `remote` (a remote branch deleted from here), `stash` or `detached`.
    pub kind: String,
    /// The branch name (`origin/feat` for a remote one), the stash's message, or the short hash.
    pub name: String,
    /// The hidden ref that keeps it; what Restore and Delete forever take.
    pub ref_name: String,
    /// The commit it points at.
    pub hash: String,
    /// Its tip's subject.
    pub subject: String,
    /// When it was archived (for detached work: when its tip was committed), unix seconds.
    pub time: i64,
}

/// Keep a deleted local branch (`remote` set: a branch deleted on that remote).
pub fn keep_branch(ctx: &RepoCtx, branch: &str, tip: &str, remote: Option<&str>) -> Result<(), String> {
    let (kind, name) = match remote {
        Some(r) => ("remote", format!("{r}/{branch}")),
        None => ("branch", branch.to_string()),
    };
    keep(ctx, kind, &name, tip)
}

/// Keep a stash that is dropped or popped.
pub fn keep_stash(ctx: &RepoCtx, hash: &str) -> Result<(), String> {
    keep(ctx, "stash", &hash[..hash.len().min(12)], hash)
}

/// Take a stash back out of the Archive: it stayed on the stash list after all.
pub fn unkeep_stash(ctx: &RepoCtx, hash: &str) {
    let _lane = ctx.write_lane();
    for line in ctx.try_run(&["for-each-ref", "--format=%(refname) %(objectname)", &format!("{PREFIX}stash/")])
        .unwrap_or_default()
        .lines()
    {
        if let Some((r, sha)) = line.split_once(' ')
            && sha == hash
        {
            let _ = ctx.run(&["update-ref", "-d", r]);
        }
    }
}

fn keep(ctx: &RepoCtx, kind: &str, name: &str, hash: &str) -> Result<(), String> {
    let _lane = ctx.write_lane();
    let r = format!("{PREFIX}{kind}/{}/{name}", now());
    ctx.run(&["update-ref", "-m", &format!("git-manager: archive {name}"), &r, hash]).map(|_| ())
}

/// Everything archived, newest first. Prunes entries older than `keep_days` (0 keeps them all),
/// and branches that are back at the same tip (after Undo, say).
pub fn list(ctx: &RepoCtx, keep_days: u32) -> Vec<Archived> {
    super::timeline::prune(ctx, keep_days);
    let out = ctx.try_run(
        &["for-each-ref", "--format=%(refname)%00%(objectname)%00%(contents:subject)%00%(committerdate:unix)", PREFIX, crate::services::rewrite::detached::PREFIX],
    )
    .unwrap_or_default();
    let oldest = now() - i64::from(keep_days) * 86_400;
    let stashes = ctx.try_run(&["stash", "list", "--format=%H"]).unwrap_or_default();
    // Entries that go are taken off the list either way; while something is changing, their refs
    // stay until the next time.
    let lane = ctx.try_write_lane();
    let mut items = Vec::new();
    for line in out.lines() {
        let f: Vec<&str> = line.split('\0').collect();
        let [ref_name, hash, subject, committed] = f[..] else { continue };
        let Some(item) = parse(ref_name, hash, subject, committed.parse().unwrap_or(0)) else { continue };
        let back = match item.kind.as_str() {
            "branch" => ctx.rev(&format!("refs/heads/{}", item.name)).as_deref() == Some(hash),
            "remote" => ctx.rev(&format!("refs/remotes/{}", item.name)).as_deref() == Some(hash),
            "stash" => stashes.lines().any(|s| s == hash),
            _ => false,
        };
        if back || (keep_days > 0 && item.time < oldest) {
            if lane.is_some() {
                let _ = ctx.run(&["update-ref", "-d", ref_name]);
            }
            continue;
        }
        items.push(item);
    }
    items.sort_by(|a, b| b.time.cmp(&a.time));
    items
}

/// An entry from its ref; None for refs this version does not know.
fn parse(ref_name: &str, hash: &str, subject: &str, committed: i64) -> Option<Archived> {
    let item = |kind: &str, name: String, time: i64| Archived {
        kind: kind.into(),
        name,
        ref_name: ref_name.into(),
        hash: hash.into(),
        subject: subject.into(),
        time,
    };
    if let Some(sha) = ref_name.strip_prefix(crate::services::rewrite::detached::PREFIX) {
        return Some(item("detached", git::short_sha(sha).to_string(), committed));
    }
    let rest = ref_name.strip_prefix(PREFIX)?;
    let (kind, rest) = rest.split_once('/')?;
    let (time, name) = rest.split_once('/')?;
    let time: i64 = time.parse().ok()?;
    match kind {
        "branch" | "remote" => Some(item(kind, name.to_string(), time)),
        // A stash commit's subject is its message ("On main: ..." or "WIP on main: ...").
        "stash" => Some(item(kind, subject.to_string(), time)),
        _ => None,
    }
}

/// Bring an archived branch or stash back: the branch at its tip (a remote one as a local branch
/// of the same name), the stash onto the stash list. Detached work gets a branch through the
/// branch dialog instead.
pub fn restore(ctx: &RepoCtx, ref_name: &str) -> Result<String, String> {
    let _lane = ctx.write_lane();
    let hash = ctx.rev(ref_name).ok_or("It is no longer in the archive.")?;
    let item = parse(ref_name, &hash, "", 0).ok_or("It is no longer in the archive.")?;
    let message = match item.kind.as_str() {
        "branch" | "remote" => {
            let branch = if item.kind == "remote" {
                item.name.split_once('/').map_or(item.name.as_str(), |(_, b)| b)
            } else {
                item.name.as_str()
            };
            if ctx.rev(&format!("refs/heads/{branch}")).is_some() {
                return Err(format!("A branch named {branch} exists. Rename it first."));
            }
            crate::services::rewrite::commits::create_branch(ctx, branch, &hash, false)?;
            format!("Restored {branch}.")
        }
        "stash" => {
            let subject = ctx.run(&["log", "-1", "--format=%s", &hash])?;
            ctx.run(&["stash", "store", "-m", subject.trim(), &hash])?;
            super::forget_discard(ctx, &hash);
            format!("Restored the stash \"{}\".", subject.trim())
        }
        _ => return Err("Detached work comes back as a new branch.".into()),
    };
    ctx.run(&["update-ref", "-d", ref_name])?;
    Ok(message)
}

/// Remove one entry for good; its commits go with git's next gc unless something else has them.
pub fn forget(ctx: &RepoCtx, ref_name: &str) -> Result<String, String> {
    let _lane = ctx.write_lane();
    if !(ref_name.starts_with(PREFIX) || ref_name.starts_with(crate::services::rewrite::detached::PREFIX)) {
        return Err("Not an archive entry.".into());
    }
    ctx.run(&["update-ref", "-d", ref_name])?;
    Ok("Removed it from the archive.".into())
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::checks::test_git::sh;

    fn repo(name: &str) -> std::path::PathBuf {
        let dir = std::env::temp_dir().join(format!("git-manager-archive-{}-{name}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).unwrap();
        sh(&dir, &["init", "-q", "-b", "main"]);
        sh(&dir, &["commit", "-q", "--allow-empty", "-m", "first"]);
        dir
    }

    #[test]
    fn a_deleted_branch_is_archived_and_restored() {
        let dir = repo("branch");
        let ctx = RepoCtx::open(&dir);
        sh(&dir, &["switch", "-q", "-c", "feat/x"]);
        sh(&dir, &["commit", "-q", "--allow-empty", "-m", "work"]);
        let tip = sh(&dir, &["rev-parse", "HEAD"]);
        sh(&dir, &["switch", "-q", "main"]);
        crate::services::rewrite::commits::delete_branch(&ctx, "feat/x").unwrap();
        let items = list(&ctx, 30);
        assert_eq!((items[0].kind.as_str(), items[0].name.as_str(), items[0].subject.as_str()), ("branch", "feat/x", "work"));
        restore(&ctx, &items[0].ref_name).unwrap();
        assert_eq!(ctx.rev("refs/heads/feat/x"), Some(tip));
        assert!(list(&ctx, 30).is_empty());
    }

    #[test]
    fn a_branch_back_after_undo_leaves_the_archive() {
        let dir = repo("undo");
        let ctx = RepoCtx::open(&dir);
        sh(&dir, &["branch", "side"]);
        crate::services::rewrite::commits::delete_branch(&ctx, "side").unwrap();
        crate::services::undo::undo_last(&ctx).unwrap();
        assert!(list(&ctx, 30).is_empty());
    }

    #[test]
    fn old_entries_are_pruned() {
        let dir = repo("old");
        let ctx = RepoCtx::open(&dir);
        let head = sh(&dir, &["rev-parse", "HEAD"]);
        sh(&dir, &["update-ref", &format!("{PREFIX}branch/1000/gone"), &head]);
        keep_branch(&ctx, "recent", &head, None).unwrap();
        assert_eq!(list(&ctx, 0).len(), 2, "0 keeps everything");
        let names: Vec<String> = list(&ctx, 30).into_iter().map(|i| i.name).collect();
        assert_eq!(names, ["recent"]);
    }

    #[test]
    fn stashes_dropped_or_popped_are_archived_and_leave_it_when_back() {
        let dir = repo("stash-ops");
        let ctx = RepoCtx::open(&dir);
        std::fs::write(dir.join("a.txt"), "a").unwrap();
        sh(&dir, &["add", "a.txt"]);
        sh(&dir, &["stash", "push", "-q", "-m", "one"]);
        let one = sh(&dir, &["rev-parse", "stash@{0}"]);
        let dropped = crate::services::sync::stash_drop(&ctx, &one).unwrap();
        assert_eq!(list(&ctx, 30).len(), 1);
        crate::services::sync::stash_restore(&ctx, &one, &dropped.message, dropped.branch.as_deref()).unwrap();
        assert!(list(&ctx, 30).is_empty(), "back on the stash list");
        crate::services::sync::stash_apply(&ctx, &one, true).unwrap();
        assert_eq!(list(&ctx, 30).len(), 1, "a pop archives it too");
    }

    #[test]
    fn a_dropped_stash_comes_back() {
        let dir = repo("stash");
        let ctx = RepoCtx::open(&dir);
        std::fs::write(dir.join("a.txt"), "a").unwrap();
        sh(&dir, &["add", "a.txt"]);
        sh(&dir, &["stash", "push", "-q", "-m", "half done"]);
        let hash = sh(&dir, &["rev-parse", "stash@{0}"]);
        keep_stash(&ctx, &hash).unwrap();
        sh(&dir, &["stash", "drop", "-q"]);
        let items = list(&ctx, 30);
        assert_eq!((items[0].kind.as_str(), items[0].name.as_str()), ("stash", "On main: half done"));
        restore(&ctx, &items[0].ref_name).unwrap();
        assert_eq!(sh(&dir, &["rev-parse", "stash@{0}"]), hash);
    }
}
