//! A repository's refs fingerprint (backend rework, step 6): one number that changes when a ref,
//! HEAD, a reflog the app reads, a linked worktree or the config changes. An answer that depends on nothing else
//! (the branch list, the stashes, the graph's labels) still holds while it is the same.
//!
//! It looks at the files in the git dir and starts no git, which would take longer than half the
//! questions it saves. Loose refs count by name, size and time of writing, so a repository with
//! thousands of them needs a directory listing and not thousands of reads.
//!
//! The timeline's own refs are left out: nothing the window saves depends on them, and noting a
//! change must not look like the next one.
//!
//! What it does not see: files that a config file includes, and the system-wide config. For
//! those the fingerprint also changes once a day.

use std::hash::{DefaultHasher, Hash, Hasher};
use std::path::{Path, PathBuf};
use std::time::UNIX_EPOCH;

use crate::core::lanes::git_dirs;
use crate::core::repo_ctx::RepoCtx;

/// The fingerprint now; `None` when the folder is no repository.
pub fn fingerprint(ctx: &RepoCtx) -> Option<u64> {
    let (own, shared) = git_dirs(ctx.path())?;
    let mut h = DefaultHasher::new();
    // A new version of the app may answer differently.
    env!("CARGO_PKG_VERSION").hash(&mut h);
    (crate::core::repo_state::now() / 86_400).hash(&mut h);
    read(&own.join("HEAD")).hash(&mut h);
    for dir in [&shared, &own] {
        listing(&dir.join("refs"), &mut h);
        // Repositories with the newer `reftable` format: this file names the tables.
        read(&dir.join("reftable").join("tables.list")).hash(&mut h);
        if own == shared {
            break;
        }
    }
    worktrees(&shared.join("worktrees"), &mut h);
    stamp(&own.join("logs/HEAD")).hash(&mut h);
    stamp(&own.join("config.worktree")).hash(&mut h);
    for name in ["packed-refs", "logs/refs/stash", "shallow", "config"] {
        stamp(&shared.join(name)).hash(&mut h);
    }
    for file in user_configs() {
        stamp(&file).hash(&mut h);
    }
    Some(h.finish())
}

fn read(file: &Path) -> Option<Vec<u8>> {
    std::fs::read(file).ok()
}

/// When a file was last written and how long it is; `None` when there is none.
fn stamp(file: &Path) -> Option<(u128, u64)> {
    stamp_of(&std::fs::metadata(file).ok()?)
}

fn stamp_of(meta: &std::fs::Metadata) -> Option<(u128, u64)> {
    let written = meta.modified().ok()?.duration_since(UNIX_EPOCH).ok()?;
    Some((written.as_nanos(), meta.len()))
}

/// The linked worktrees in `dir`, and what each has checked out.
fn worktrees(dir: &Path, h: &mut DefaultHasher) {
    let Ok(entries) = std::fs::read_dir(dir) else {
        return;
    };
    let mut folders: Vec<_> = entries.flatten().map(|e| e.path()).collect();
    folders.sort();
    for folder in folders {
        read(&folder.join("HEAD")).hash(h);
        folder.hash(h);
    }
}

/// Every file in `dir` and the folders in it, by name and [`stamp`].
fn listing(dir: &Path, h: &mut DefaultHasher) {
    let Ok(entries) = std::fs::read_dir(dir) else {
        return;
    };
    let mut entries: Vec<_> = entries.flatten().collect();
    entries.sort_by_key(|e| e.file_name());
    for e in entries {
        let name = e.file_name();
        if e.file_type().is_ok_and(|t| t.is_dir()) {
            if name == "timeline" && dir.ends_with("refs/git-manager") {
                continue;
            }
            (&name, "folder").hash(h);
            listing(&e.path(), h);
            "end".hash(h);
        } else if !name.to_string_lossy().ends_with(".lock") {
            (&name, e.metadata().ok().as_ref().and_then(stamp_of)).hash(h);
        }
    }
}

/// The user's own config files, where git looks for them.
fn user_configs() -> Vec<PathBuf> {
    if let Some(only) = std::env::var_os("GIT_CONFIG_GLOBAL") {
        return vec![only.into()];
    }
    let home = std::env::var_os("HOME").or_else(|| std::env::var_os("USERPROFILE"));
    let Some(home) = home.map(PathBuf::from) else {
        return Vec::new();
    };
    let xdg = std::env::var_os("XDG_CONFIG_HOME").map_or_else(|| home.join(".config"), Into::into);
    vec![home.join(".gitconfig"), xdg.join("git").join("config")]
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::commands::testing::TestRepo;

    #[test]
    fn it_changes_with_the_refs_and_only_with_them() {
        let r = TestRepo::new("refs-print").with_origin();
        let ctx = RepoCtx::open(&r.dir);
        let now = || fingerprint(&ctx).unwrap();
        let mut last = now();
        // Files, the index and reading change nothing.
        r.write("a.txt", "changed\n");
        r.git(&["add", "a.txt"]);
        r.git(&["status"]);
        r.git(&["for-each-ref"]);
        assert_eq!(now(), last);
        for (what, args) in [
            ("a branch", &["branch", "one"][..]),
            ("a branch in a folder", &["branch", "feat/two"]),
            ("switching", &["switch", "-q", "one"]),
            ("a commit", &["commit", "-q", "-m", "second"]),
            ("a tag", &["tag", "v1"]),
            ("a remote branch", &["push", "-q", "origin", "one"]),
            ("an upstream", &["branch", "-q", "-u", "origin/one"]),
            ("packing the refs", &["pack-refs", "--all"]),
            ("a deleted branch", &["branch", "-q", "-D", "feat/two"]),
            ("a detached HEAD", &["switch", "-q", "--detach"]),
        ] {
            r.git(args);
            assert_ne!(now(), last, "{what}");
            last = now();
        }
        for (what, message) in [("a stash", "s1"), ("a second stash", "s2")] {
            r.write("a.txt", message);
            r.git(&["stash", "push", "-q", "-m", message]);
            assert_ne!(now(), last, "{what}");
            last = now();
        }
        r.git(&["stash", "drop", "-q", "stash@{1}"]);
        assert_ne!(now(), last, "dropping the older stash");
    }

    #[test]
    fn worktrees_share_the_refs_and_show_what_each_has_checked_out() {
        let r = TestRepo::new("refs-print-worktree");
        let tree = r.root.join("tree");
        r.git(&[
            "worktree",
            "add",
            "-q",
            "-b",
            "side",
            &tree.to_string_lossy(),
        ]);
        let (main, side) = (RepoCtx::open(&r.dir), RepoCtx::open(&tree));
        let both = || (fingerprint(&main).unwrap(), fingerprint(&side).unwrap());
        let before = both();
        crate::checks::test_git::sh(&tree, &["switch", "-q", "--detach"]);
        let detached = both();
        assert!(before.0 != detached.0 && before.1 != detached.1);
        r.git(&["branch", "other"]);
        let branched = both();
        assert!(branched.0 != detached.0 && branched.1 != detached.1);
        assert_eq!(fingerprint(&RepoCtx::open(&r.root)), None, "no repository");
    }
}
