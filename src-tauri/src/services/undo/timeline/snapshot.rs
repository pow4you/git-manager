//! Snapshots of uncommitted work: the index and the tracked files as they are, and the untracked
//! files where the repository asks for them. A snapshot is shaped like a stash (the work tree on
//! top of HEAD and a commit of the index), so git's own commands can apply it, but it is made in a
//! private index: the real one, the files and the stash list stay as they are.
//!
//! Files over [`LARGEST`] are left out and named, so that a video in the work tree is not copied
//! into the repository every time it changes.

use std::collections::BTreeSet;
use std::path::PathBuf;
use std::sync::atomic::{AtomicUsize, Ordering};

use serde::{Deserialize, Serialize};

use super::Head;
use crate::core::repo_ctx::RepoCtx;
use crate::core::repo_state::git_path;

/// A file larger than this is not copied into a snapshot, in bytes.
const LARGEST: u64 = 50 << 20;

/// The address on the timeline's own commits, which tells them from everyone's.
pub const EMAIL: &str = "git-manager@localhost";

/// Who the commits of a snapshot are by: they must not fail where git knows no user.
const BY: [(&str, &str); 4] = [
    ("GIT_AUTHOR_NAME", "Git Manager"),
    ("GIT_AUTHOR_EMAIL", EMAIL),
    ("GIT_COMMITTER_NAME", "Git Manager"),
    ("GIT_COMMITTER_EMAIL", EMAIL),
];

/// Uncommitted work at one moment.
#[derive(Serialize, Deserialize, Debug, Clone, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct Snapshot {
    /// A commit of the tracked files, with HEAD and a commit of the index as its parents, as
    /// `git stash` makes them.
    pub commit: String,
    /// The commit that was checked out.
    pub base: String,
    /// The tree of the index. The one of `base` while files had conflicts.
    pub index: String,
    /// The tree of the tracked files.
    pub tree: String,
    /// The untracked files, when the repository's snapshots have them.
    #[serde(default)]
    pub untracked: Option<Untracked>,
    /// How many files differ from `base`.
    pub files: usize,
    /// Changed files that are too large to copy.
    #[serde(default)]
    pub left_out: Vec<String>,
}

/// The untracked files of a [`Snapshot`].
#[derive(Serialize, Deserialize, Debug, Clone, PartialEq)]
pub struct Untracked {
    /// A commit without parents that has only them.
    pub commit: String,
    /// Its tree.
    pub tree: String,
}

impl Snapshot {
    /// The same work on the same commit, whichever commits hold it.
    pub fn same_as(&self, other: &Snapshot) -> bool {
        self.base == other.base
            && self.index == other.index
            && self.tree == other.tree
            && self.left_out == other.left_out
            && self.untracked.as_ref().map(|u| &u.tree) == other.untracked.as_ref().map(|u| &u.tree)
    }

    /// The commits that hold it.
    pub fn commits(&self) -> Vec<String> {
        let untracked = self.untracked.iter().map(|u| u.commit.clone());
        std::iter::once(self.commit.clone()).chain(untracked).collect()
    }

    /// Its changed and untracked files.
    pub fn paths(&self, ctx: &RepoCtx) -> Vec<String> {
        let mut all = changed(ctx, &self.base, &self.tree);
        if self.index != self.tree {
            all.extend(changed(ctx, &self.base, &self.index));
        }
        if let Some(u) = &self.untracked {
            all.extend(names(&ctx.try_run(&["ls-tree", "-r", "-z", "--name-only", &u.tree]).unwrap_or_default()));
        }
        all.into_iter().collect()
    }

    /// One commit with all of it that `git stash store` and `git stash apply` take, also the
    /// untracked files.
    pub fn as_stash(&self, ctx: &RepoCtx, head: &Head, message: &str) -> Result<String, String> {
        let index = commit_of(ctx, &self.index, &[&self.base], &on(head, "index on", "index"))?;
        let mut parents = vec![self.base.as_str(), index.as_str()];
        parents.extend(self.untracked.iter().map(|u| u.commit.as_str()));
        commit_of(ctx, &self.tree, &parents, &on(head, "On", message))
    }
}

/// `On main: message`, as git names its stashes.
fn on(head: &Head, how: &str, message: &str) -> String {
    format!("{how} {}: {message}", head.branch.as_deref().unwrap_or("(no branch)"))
}

/// Files that differ between two trees (or commits).
fn changed(ctx: &RepoCtx, a: &str, b: &str) -> BTreeSet<String> {
    names(&ctx.try_run(&["diff-tree", "-r", "-z", "--name-only", "--no-renames", a, b]).unwrap_or_default())
        .into_iter()
        .collect()
}

fn names(out: &str) -> Vec<String> {
    out.split('\0').filter(|p| !p.is_empty()).map(str::to_string).collect()
}

fn commit_of(ctx: &RepoCtx, tree: &str, parents: &[&str], message: &str) -> Result<String, String> {
    let mut args = vec!["commit-tree", tree];
    for p in parents {
        args.extend(["-p", p]);
    }
    let made = ctx.run_with_input_env(&args, format!("{message}\n").as_bytes(), &BY)?;
    Ok(made.trim().to_string())
}

/// An index of our own beside the repository's; the file goes when this is dropped.
pub struct PrivateIndex {
    file: PathBuf,
    path: String,
}

impl PrivateIndex {
    /// One that does not exist yet, which git takes for an empty one.
    pub fn new(ctx: &RepoCtx) -> Result<Self, String> {
        #[derive(Default)]
        struct Made(AtomicUsize);
        let n = ctx.shared::<Made>().0.fetch_add(1, Ordering::Relaxed);
        let file = ctx.state_dir()?.join(format!("timeline-index-{}-{n}", std::process::id()));
        let path = file.to_string_lossy().into_owned();
        Ok(Self { file, path })
    }

    /// A copy of the repository's index, which knows which files did not change.
    fn copy(ctx: &RepoCtx) -> Result<Self, String> {
        let own = Self::new(ctx)?;
        let real = git_path(ctx, "index")?;
        if real.exists() {
            std::fs::copy(real, &own.file).map_err(|e| e.to_string())?;
        }
        Ok(own)
    }

    fn env(&self) -> [(&str, &str); 1] {
        [("GIT_INDEX_FILE", &self.path)]
    }

    pub fn run(&self, ctx: &RepoCtx, args: &[&str]) -> Result<String, String> {
        ctx.run_env(args, &self.env())
    }

    /// With paths on stdin, for commands that take `-z --stdin`.
    pub fn with_paths(&self, ctx: &RepoCtx, args: &[&str], paths: &[String]) -> Result<String, String> {
        let input: String = paths.iter().map(|p| format!("{p}\0")).collect();
        ctx.run_with_input_env(args, input.as_bytes(), &self.env())
    }

    /// With text on stdin.
    pub fn with_input(&self, ctx: &RepoCtx, args: &[&str], input: &str) -> Result<String, String> {
        ctx.run_with_input_env(args, input.as_bytes(), &self.env())
    }

    /// Tracked files (by this index) that differ in the work tree, or are gone from it.
    pub fn differing(&self, ctx: &RepoCtx) -> Result<Vec<String>, String> {
        let args = ["diff", "--name-only", "-z", "--no-renames", "--no-ext-diff", "--ignore-submodules=all"];
        // A file with conflicts comes twice.
        let once: BTreeSet<String> = names(&self.run(ctx, &args)?).into_iter().collect();
        Ok(once.into_iter().collect())
    }

    /// The files this index has.
    pub fn files(&self, ctx: &RepoCtx) -> Result<Vec<String>, String> {
        Ok(names(&self.run(ctx, &["ls-files", "-z"])?))
    }

    fn tree(&self, ctx: &RepoCtx) -> Result<String, String> {
        Ok(self.run(ctx, &["write-tree"])?.trim().to_string())
    }
}

impl Drop for PrivateIndex {
    fn drop(&mut self) {
        let _ = std::fs::remove_file(&self.file);
    }
}

/// Splits off the files that are too large to copy.
fn without_large(ctx: &RepoCtx, paths: Vec<String>, left_out: &mut Vec<String>) -> Vec<String> {
    let large = |p: &String| ctx.path().join(p).symlink_metadata().is_ok_and(|m| m.is_file() && m.len() > LARGEST);
    let (large, small): (Vec<_>, Vec<_>) = paths.into_iter().partition(large);
    left_out.extend(large);
    small
}

/// What the index and the tracked files are like, read without knowing HEAD, so that it can run
/// beside the other reads.
pub struct Tracked {
    own: PrivateIndex,
    /// The tree of the index; `None` while files have conflicts.
    index: Option<String>,
    /// Files that differ from the index.
    differing: Vec<String>,
}

impl Tracked {
    pub fn read(ctx: &RepoCtx) -> Result<Self, String> {
        let own = PrivateIndex::copy(ctx)?;
        Ok(Self { index: own.tree(ctx).ok(), differing: own.differing(ctx)?, own })
    }
}

/// Keep the uncommitted work as it is now; `None` when there is none. `head_tree` is the tree of
/// the checked-out commit. When it is the same as `last`, that one is given again and nothing is
/// written.
pub fn take(
    ctx: &RepoCtx,
    tracked: Tracked,
    head: &Head,
    head_tree: &str,
    untracked: bool,
    last: Option<&Snapshot>,
) -> Result<Option<Snapshot>, String> {
    let own = tracked.own;
    // Git writes no tree while files have conflicts; those are in the work tree's part.
    let index = tracked.index.unwrap_or_else(|| head_tree.to_string());
    let mut left_out = Vec::new();
    let files = without_large(ctx, tracked.differing, &mut left_out);
    let tree = if files.is_empty() {
        index.clone()
    } else {
        own.with_paths(ctx, &["update-index", "--add", "--remove", "--replace", "-z", "--stdin"], &files)?;
        own.tree(ctx)?
    };
    let loose = if untracked { loose_files(ctx, &mut left_out)? } else { None };
    let loose_count = loose.as_ref().map_or(0, |(_, count)| *count);
    if index == head_tree && tree == head_tree && loose.is_none() && left_out.is_empty() {
        return Ok(None);
    }
    let mut made = Snapshot {
        commit: String::new(),
        base: head.hash.clone(),
        index,
        tree,
        untracked: loose.map(|(tree, _)| Untracked { commit: String::new(), tree }),
        files: 0,
        left_out,
    };
    if let Some(last) = last.filter(|l| l.same_as(&made)) {
        return Ok(Some(last.clone()));
    }
    // Changed since the commit is what differs from the index, or is staged.
    let mut changed_files: BTreeSet<String> = files.into_iter().collect();
    if made.index != head_tree {
        changed_files.extend(changed(ctx, &made.base, &made.index));
    }
    made.files = changed_files.len() + loose_count;
    if let Some(u) = &mut made.untracked {
        u.commit = commit_of(ctx, &u.tree, &[], &on(head, "untracked files on", "untracked files"))?;
    }
    let bare = Snapshot { untracked: None, ..made.clone() };
    made.commit = bare.as_stash(ctx, head, "Uncommitted work")?;
    Ok(Some(made))
}

/// A tree of the untracked files that are not ignored, and how many; `None` when there are none.
fn loose_files(ctx: &RepoCtx, left_out: &mut Vec<String>) -> Result<Option<(String, usize)>, String> {
    let all = names(&ctx.run(&["ls-files", "-z", "--others", "--exclude-standard"])?);
    // A name that ends in a slash is a repository of its own.
    let all = all.into_iter().filter(|p| !p.ends_with('/')).collect();
    let files = without_large(ctx, all, left_out);
    if files.is_empty() {
        return Ok(None);
    }
    let own = PrivateIndex::new(ctx)?;
    own.with_paths(ctx, &["update-index", "--add", "-z", "--stdin"], &files)?;
    Ok(Some((own.tree(ctx)?, files.len())))
}

/// Write the untracked files of a snapshot back. A file that is there with other content is left
/// alone and named in the answer, unless it may be `replaced`.
pub fn put_untracked(ctx: &RepoCtx, untracked: &Untracked, replace: bool) -> Result<Vec<String>, String> {
    let own = PrivateIndex::new(ctx)?;
    own.run(ctx, &["read-tree", &untracked.tree])?;
    let there = |p: &String| ctx.path().join(p).symlink_metadata().is_ok();
    let (other, gone): (Vec<_>, Vec<_>) = own.differing(ctx)?.into_iter().partition(there);
    if !gone.is_empty() {
        own.with_paths(ctx, &["checkout-index", "-z", "--stdin"], &gone)?;
    }
    if replace && !other.is_empty() {
        own.with_paths(ctx, &["checkout-index", "-f", "-z", "--stdin"], &other)?;
        return Ok(Vec::new());
    }
    Ok(other)
}
