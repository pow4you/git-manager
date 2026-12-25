//! A file's contents before and after a change, as bytes: what the window shows as an image, sound,
//! video, PDF or document instead of lines.
//!
//! [`sides`] says what there is and how large, so a large file is only read when asked; [`bytes`]
//! reads one side. A file kept in Git LFS is a small text in git that names the real one: that one is
//! read from the LFS folder when it is on this computer. Nothing here downloads on its own.

use std::path::{Component, Path, PathBuf};

use serde::Serialize;

use crate::core::repo_ctx::RepoCtx;

/// Larger files are not shown at all, in bytes: they go through memory as a whole.
const MOST: u64 = 512 * 1024 * 1024;
/// An LFS pointer is never larger than this, in bytes.
const POINTER: u64 = 1024;

/// A file before and after a change; a side is missing when the file was not there.
#[derive(Serialize, Debug, PartialEq)]
pub struct Sides {
    /// Before the change.
    pub old: Option<Side>,
    /// After it.
    pub new: Option<Side>,
}

/// One version of a file.
#[derive(Serialize, Debug, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct Side {
    /// Git's name for the contents; none for the file on disk.
    pub blob: Option<String>,
    /// In bytes.
    pub size: u64,
    /// Kept in Git LFS, and not on this computer.
    pub lfs_missing: bool,
    /// Too large to show.
    pub too_large: bool,
}

/// The versions of `path` that `hash` and its first parent have, or without a hash those of the
/// checked-out commit and the disk. `old_path`: its name before, for a renamed file.
pub fn sides(ctx: &RepoCtx, hash: Option<&str>, path: &str, old_path: Option<&str>) -> Result<Sides, String> {
    let old_path = old_path.unwrap_or(path);
    let blob = |rev: &str, path: &str| {
        ctx.rev(&format!("{rev}:{path}"))
            .map(|id| blob_side(ctx, id))
            .transpose()
    };
    match hash {
        Some(hash) => {
            // A stash keeps its untracked files in a third parent.
            let new = match blob(hash, path)? {
                None if blob(&format!("{hash}^1"), old_path)?.is_none() => blob(&format!("{hash}^3"), path)?,
                found => found,
            };
            Ok(Sides { old: blob(&format!("{hash}^1"), old_path)?, new })
        }
        None => {
            let file = on_disk(ctx, path)?;
            let new = match std::fs::symlink_metadata(&file) {
                Ok(m) if m.is_file() => Some(side(ctx, None, m.len(), || std::fs::read(&file).map_err(|e| e.to_string()))?),
                _ => None,
            };
            Ok(Sides { old: blob("HEAD", old_path)?, new })
        }
    }
}

/// The contents of one side: of `blob`, or of the file on disk without one.
pub fn bytes(ctx: &RepoCtx, path: &str, blob: Option<&str>) -> Result<Vec<u8>, String> {
    let raw = match blob {
        Some(id) if !id.is_empty() && id.bytes().all(|b| b.is_ascii_hexdigit()) => {
            fits(path, blob_size(ctx, id)?)?;
            ctx.run_raw(&["cat-file", "blob", id])?
        }
        Some(id) => return Err(format!("Not the name of a file's contents: {id}")),
        None => {
            let file = on_disk(ctx, path)?;
            let size = std::fs::symlink_metadata(&file)
                .ok()
                .filter(|m| m.is_file())
                .ok_or_else(|| format!("Cannot read {path}: it is not a file"))?
                .len();
            fits(path, size)?;
            std::fs::read(&file).map_err(|e| format!("Cannot read {path}: {e}"))?
        }
    };
    match pointer(&raw).and_then(|(oid, _)| lfs_file(ctx, &oid)) {
        Some((real, size)) => {
            fits(path, size)?;
            std::fs::read(&real).map_err(|e| format!("Cannot read {path}: {e}"))
        }
        None => Ok(raw),
    }
}

fn fits(path: &str, size: u64) -> Result<(), String> {
    if size > MOST { Err(format!("{path} is too large to show")) } else { Ok(()) }
}

fn blob_size(ctx: &RepoCtx, id: &str) -> Result<u64, String> {
    let size = ctx.run(&["cat-file", "-s", id])?;
    size.trim().parse().map_err(|_| format!("Cannot read the size of {id}"))
}

fn blob_side(ctx: &RepoCtx, id: String) -> Result<Side, String> {
    let size = blob_size(ctx, &id)?;
    side(ctx, Some(id.clone()), size, || ctx.run_raw(&["cat-file", "blob", &id]))
}

fn side(ctx: &RepoCtx, blob: Option<String>, size: u64, read: impl Fn() -> Result<Vec<u8>, String>) -> Result<Side, String> {
    let lfs = if size <= POINTER { pointer(&read()?) } else { None };
    let here = lfs.as_ref().and_then(|(oid, _)| lfs_file(ctx, oid));
    // The size the pointer names is only what its author wrote; the file here has the real one.
    let real = match (&here, &lfs) {
        (Some((_, size)), _) | (None, Some((_, size))) => *size,
        (None, None) => size,
    };
    Ok(Side {
        blob,
        size: real,
        lfs_missing: lfs.is_some() && here.is_none(),
        too_large: real > MOST,
    })
}

/// Where `path` is on disk. Only files inside the repository's folder, also through links.
fn on_disk(ctx: &RepoCtx, path: &str) -> Result<PathBuf, String> {
    let outside = || format!("{path} is not in this repository");
    if !Path::new(path).components().all(|c| matches!(c, Component::Normal(_))) {
        return Err(outside());
    }
    let file = ctx.path().join(path);
    let (Some(folder), Ok(root)) = (file.parent(), ctx.path().canonicalize()) else {
        return Err(outside());
    };
    // A folder that is gone holds nothing to read.
    if folder.canonicalize().is_ok_and(|f| !f.starts_with(&root)) {
        return Err(outside());
    }
    Ok(file)
}

/// The id and size an LFS pointer names; none for any other contents.
fn pointer(raw: &[u8]) -> Option<(String, u64)> {
    let text = std::str::from_utf8(raw.get(..raw.len().min(POINTER as usize + 1))?).ok()?;
    if !text.starts_with("version https://git-lfs.github.com/spec/") {
        return None;
    }
    let value = |key: &str| text.lines().find_map(|l| l.strip_prefix(key));
    let oid = value("oid sha256:")?;
    let good = oid.len() == 64 && oid.bytes().all(|b| b.is_ascii_hexdigit());
    good.then_some((oid.to_string(), value("size ")?.parse().ok()?))
}

/// The LFS file with this id and its size, when it is on this computer.
fn lfs_file(ctx: &RepoCtx, oid: &str) -> Option<(PathBuf, u64)> {
    let common = ctx.try_run(&["rev-parse", "--git-common-dir"])?;
    let file = ctx.path().join(common.trim()).join("lfs/objects").join(&oid[..2]).join(&oid[2..4]).join(oid);
    let meta = file.metadata().ok().filter(|m| m.is_file())?;
    Some((file, meta.len()))
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::commands::testing::TestRepo;

    fn setup(name: &str) -> (TestRepo, RepoCtx) {
        let r = TestRepo::new(name);
        let ctx = RepoCtx::open(r.path());
        (r, ctx)
    }

    #[test]
    fn a_changed_file_has_the_commit_and_the_disk() {
        let (r, ctx) = setup("contents-disk");
        r.write("a.txt", "changed\n");
        let s = sides(&ctx, None, "a.txt", None).unwrap();
        let old = s.old.unwrap();
        assert_eq!(s.new.unwrap(), Side { blob: None, size: 8, lfs_missing: false, too_large: false });
        assert_eq!(bytes(&ctx, "a.txt", None).unwrap(), b"changed\n");
        assert_ne!(bytes(&ctx, "a.txt", old.blob.as_deref()).unwrap(), b"changed\n");
    }

    #[test]
    fn a_commit_has_its_parents_version_and_its_own() {
        let (r, ctx) = setup("contents-commit");
        let added = r.commit("b.txt", "one\n", "add");
        r.git(&["mv", "b.txt", "c.txt"]);
        let moved = r.commit("c.txt", "two\n", "move");
        let s = sides(&ctx, Some(&added), "b.txt", None).unwrap();
        assert!(s.old.is_none() && s.new.is_some());
        let s = sides(&ctx, Some(&moved), "c.txt", Some("b.txt")).unwrap();
        let read = |side: Option<Side>| bytes(&ctx, "c.txt", side.unwrap().blob.as_deref()).unwrap();
        assert_eq!((read(s.old), read(s.new)), (b"one\n".to_vec(), b"two\n".to_vec()));
    }

    #[test]
    fn an_untracked_file_in_a_stash_is_found() {
        let (r, ctx) = setup("contents-stash");
        r.write("new.txt", "new\n");
        r.git(&["stash", "push", "-q", "-u"]);
        let s = sides(&ctx, Some(&ctx.rev("stash@{0}").unwrap()), "new.txt", None).unwrap();
        assert!(s.old.is_none());
        assert_eq!(s.new.unwrap().size, 4);
    }

    #[test]
    fn nothing_outside_the_repository_is_read() {
        let (_r, ctx) = setup("contents-outside");
        for path in ["../x", "/etc/hosts", "a/../../x"] {
            assert!(bytes(&ctx, path, None).unwrap_err().contains("not in this repository"), "{path}");
        }
        assert!(bytes(&ctx, "a.txt", Some("--batch")).is_err());
    }

    #[cfg(unix)]
    #[test]
    fn links_are_not_followed() {
        let (_r, ctx) = setup("contents-links");
        std::os::unix::fs::symlink("/etc", ctx.path().join("out")).unwrap();
        std::os::unix::fs::symlink("/etc/hosts", ctx.path().join("hosts")).unwrap();
        assert!(bytes(&ctx, "out/hosts", None).is_err());
        assert!(bytes(&ctx, "hosts", None).is_err());
    }

    #[test]
    fn an_lfs_file_is_read_from_the_lfs_folder() {
        let (r, ctx) = setup("contents-lfs");
        let oid = "ab".repeat(32);
        r.commit("v.mp4", &format!("version https://git-lfs.github.com/spec/v1\noid sha256:{oid}\nsize 5\n"), "video");
        let side = || sides(&ctx, None, "v.mp4", None).unwrap().old.unwrap();
        assert_eq!((side().size, side().lfs_missing), (5, true));
        let folder = ctx.path().join(".git/lfs/objects/ab/ab");
        std::fs::create_dir_all(&folder).unwrap();
        std::fs::write(folder.join(&oid), "a movie").unwrap();
        // The file's own size, not the one the pointer names.
        assert_eq!((side().size, side().lfs_missing), (7, false));
        assert_eq!(bytes(&ctx, "v.mp4", side().blob.as_deref()).unwrap(), b"a movie");
    }
}
