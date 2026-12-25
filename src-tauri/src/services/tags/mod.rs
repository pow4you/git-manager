//! Tags: creating, pushing and deleting them, and which tags each remote has.
//!
//! The local tags come with the branch list (`branches::list`). What the remotes have comes from
//! `git ls-remote --tags`, which asks the server; the answer is kept in
//! `cache.db` and asked again after each full fetch, a push or a
//! remote delete, and when the Tags section's refresh button is pressed. So the marks for
//! local-only and remote-only tags show up without a network call.
//!
//! Creating and deleting a local tag go through the undo log. Deleting a tag on a remote cannot
//! be undone from here (the app never force-pushes); the local tag is kept, so pushing it again
//! puts it back.

use std::collections::BTreeMap;

use rusqlite::OptionalExtension;
use serde::{Deserialize, Serialize};

use crate::core::git;
use crate::core::repo_ctx::RepoCtx;
use crate::core::repo_state::{ensure_idle, now};
use crate::core::store::repo_key;
use crate::services::undo::{self, RefChange};

/// The tags one remote has: name to the object it points at (a tag object for annotated tags).
#[derive(Serialize, Deserialize, Debug, Clone, Default, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct RemoteTags {
    /// Per remote name.
    pub remotes: BTreeMap<String, BTreeMap<String, String>>,
    /// Local tag name to its object, to tell a tag that differs from the remote's.
    pub local: BTreeMap<String, String>,
    /// When the remotes were asked, unix seconds; 0 when never.
    pub checked: i64,
    /// Remotes that could not be reached on the last check, with git's message.
    pub errors: BTreeMap<String, String>,
}

/// Environment for calls nobody asked for: no sign-in window.
const QUIET: &[(&str, &str)] = &[("GCM_INTERACTIVE", "never")];

/// The last answer that was kept, if any.
fn load(ctx: &RepoCtx) -> Result<Option<RemoteTags>, String> {
    ctx.cache().read(|c| {
        let sql = "SELECT tags FROM remote_tags WHERE repo = ?1";
        let text: Option<String> = c
            .query_row(sql, [repo_key(ctx.path())], |r| r.get(0))
            .optional()?;
        Ok(text.map(|t| serde_json::from_str(&t)).transpose()?)
    })
}

/// Keep an answer.
fn save(ctx: &RepoCtx, tags: &RemoteTags) -> Result<(), String> {
    ctx.cache().change(|tx| {
        tx.execute(
            "INSERT OR REPLACE INTO remote_tags (repo, tags) VALUES (?1, ?2)",
            (repo_key(ctx.path()), serde_json::to_string(tags)?),
        )?;
        Ok(())
    })
}

/// Local tags: name to object.
fn local(ctx: &RepoCtx) -> BTreeMap<String, String> {
    ctx.try_run(&[
        "for-each-ref",
        "--format=%(refname:strip=2) %(objectname)",
        "refs/tags/",
    ])
    .unwrap_or_default()
    .lines()
    .filter_map(|l| l.split_once(' '))
    .map(|(n, h)| (n.to_string(), h.to_string()))
    .collect()
}

/// `git ls-remote --tags --refs` output to name and object.
fn parse_ls_remote(out: &str) -> BTreeMap<String, String> {
    out.lines()
        .filter_map(|l| {
            let (hash, name) = l.split_once('\t')?;
            let name = name.trim().strip_prefix("refs/tags/")?;
            (!name.ends_with("^{}")).then(|| (name.to_string(), hash.trim().to_string()))
        })
        .collect()
}

/// The last answer of the remotes, with the local tags as they are now. No network.
pub fn remote_tags(ctx: &RepoCtx) -> RemoteTags {
    let mut cached = load(ctx).ok().flatten().unwrap_or_default();
    cached.local = local(ctx);
    cached
}

/// Ask every remote for its tags and keep the answer. A remote that cannot be reached keeps its
/// last answer and is listed in `errors`.
pub fn refresh(ctx: &RepoCtx) -> RemoteTags {
    let mut tags = remote_tags(ctx);
    let remotes: Vec<String> = ctx
        .try_run(&["remote"])
        .unwrap_or_default()
        .lines()
        .map(str::trim)
        .filter(|l| !l.is_empty())
        .map(String::from)
        .collect();
    tags.remotes.retain(|r, _| remotes.contains(r));
    tags.errors.clear();
    for remote in remotes {
        match ctx.run_env(&["ls-remote", "--tags", "--refs", &remote], QUIET) {
            Ok(out) => {
                tags.remotes.insert(remote, parse_ls_remote(&out));
            }
            Err(e) => {
                tags.errors.insert(remote, e);
            }
        }
    }
    tags.checked = now();
    for (remote, e) in &tags.errors {
        log::warn!("git ls-remote --tags {remote} failed: {e}");
    }
    if let Err(e) = save(ctx, &tags) {
        log::warn!("could not keep the remote tags: {e}");
    }
    tags
}

/// Why `name` cannot be a new tag, if it cannot.
pub fn name_problem(ctx: &RepoCtx, name: &str) -> Option<String> {
    let name = name.trim();
    if name.is_empty() {
        return Some("Give the tag a name.".into());
    }
    if ctx
        .run(&["check-ref-format", &format!("refs/tags/{name}")])
        .is_err()
    {
        return Some(format!("\"{name}\" is not a valid tag name."));
    }
    if ctx.rev(&format!("refs/tags/{name}")).is_some() {
        return Some(format!("A tag named {name} already exists."));
    }
    None
}

/// Tag `target`. With a message the tag is annotated (`git tag -a`), without one it is
/// lightweight. Recorded in the undo log.
pub fn create(ctx: &RepoCtx, name: &str, target: &str, message: &str) -> Result<String, String> {
    let _lane = ctx.write_lane();
    ensure_idle(ctx)?;
    let name = name.trim();
    if let Some(why) = name_problem(ctx, name) {
        return Err(why);
    }
    let commit = ctx
        .rev(&format!("{target}^{{commit}}"))
        .ok_or_else(|| format!("{target} is not a commit."))?;
    let message = message.trim();
    if message.is_empty() {
        ctx.run(&["tag", name, &commit])?;
    } else {
        ctx.run(&["tag", "-a", "--cleanup=whitespace", name, "-m", message, &commit])?;
    }
    let after = ctx.rev(&format!("refs/tags/{name}"));
    let change = RefChange {
        name: format!("refs/tags/{name}"),
        before: None,
        after,
    };
    if let Err(e) = undo::record(ctx, &format!("Create tag {name}"), vec![change]) {
        // Without its undo entry the tag is not made at all.
        let _ = ctx.run(&["tag", "-d", name]);
        return Err(e);
    }
    Ok(format!(
        "Tagged {} as {name}.",
        git::short_sha(&commit)
    ))
}

/// Delete a local tag; Undo brings it back.
pub fn delete(ctx: &RepoCtx, name: &str) -> Result<String, String> {
    let _lane = ctx.write_lane();
    ensure_idle(ctx)?;
    let before = ctx
        .rev(&format!("refs/tags/{name}"))
        .ok_or_else(|| format!("There is no tag named {name}."))?;
    let change = RefChange {
        name: format!("refs/tags/{name}"),
        before: Some(before),
        after: None,
    };
    // The entry and its backup ref come first, so the tag cannot be lost.
    let intent = undo::intend(ctx, &format!("Delete tag {name}"), &[change])?;
    let deleted = ctx.run(&["tag", "-d", name]);
    let settled = intent.done();
    deleted?;
    settled?;
    Ok(format!("Deleted the tag {name}."))
}

/// Push one tag. Never forced: a remote tag of the same name that points elsewhere is refused by
/// git, and the message says so.
pub fn push(ctx: &RepoCtx, remote: &str, name: &str) -> Result<String, String> {
    ctx.rev(&format!("refs/tags/{name}"))
        .ok_or_else(|| format!("There is no tag named {name}."))?;
    let spec = format!("refs/tags/{name}:refs/tags/{name}");
    ctx.run_env(&["push", remote, &spec], &[])?;
    refresh(ctx);
    Ok(format!("Pushed the tag {name} to {remote}."))
}

/// Push every local tag the remote does not have. Never forced.
pub fn push_all(ctx: &RepoCtx, remote: &str) -> Result<String, String> {
    ctx.run_env(&["push", remote, "--tags"], &[])?;
    refresh(ctx);
    Ok(format!("Pushed the tags to {remote}."))
}

/// Delete a tag on a remote. The local tag, if any, stays.
pub fn delete_remote(ctx: &RepoCtx, remote: &str, name: &str) -> Result<String, String> {
    ctx.run_env(
        &["push", remote, "--delete", &format!("refs/tags/{name}")],
        &[],
    )?;
    refresh(ctx);
    Ok(format!("Deleted the tag {name} on {remote}."))
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::checks::test_git::sh;
    use std::path::PathBuf;

    /// A clone `work` of a bare `hub`, with one commit on main.
    fn setup(name: &str) -> (PathBuf, PathBuf) {
        let root =
            std::env::temp_dir().join(format!("git-manager-tags-{}-{name}", std::process::id()));
        let _ = std::fs::remove_dir_all(&root);
        std::fs::create_dir_all(&root).unwrap();
        let hub = root.join("hub.git");
        sh(
            &root,
            &["init", "-q", "--bare", "-b", "main", hub.to_str().unwrap()],
        );
        let work = root.join("work");
        sh(
            &root,
            &["clone", "-q", hub.to_str().unwrap(), work.to_str().unwrap()],
        );
        sh(&work, &["config", "user.name", "T"]);
        sh(&work, &["config", "user.email", "t@example.com"]);
        sh(&work, &["switch", "-q", "-c", "main"]);
        sh(&work, &["commit", "-q", "--allow-empty", "-m", "first"]);
        sh(&work, &["push", "-q", "origin", "main"]);
        (hub, work)
    }

    #[test]
    fn parses_ls_remote() {
        let tags = parse_ls_remote("aaa\trefs/tags/v1\nbbb\trefs/tags/v1^{}\nccc\trefs/tags/v2\n");
        assert_eq!(tags.len(), 2);
        assert_eq!(tags["v1"], "aaa");
    }

    #[test]
    fn create_push_delete_and_undo() {
        let (_hub, work) = setup("cycle");
        let ctx = RepoCtx::open(&work);
        create(&ctx, "v1.0", "HEAD", "First release").unwrap();
        assert_eq!(
            sh(&work, &["cat-file", "-t", "v1.0"]),
            "tag",
            "annotated with a message"
        );
        create(&ctx, "light", "HEAD", "").unwrap();
        assert_eq!(sh(&work, &["cat-file", "-t", "light"]), "commit");
        assert!(name_problem(&ctx, "v1.0").unwrap().contains("exists"));
        assert!(name_problem(&ctx, "bad name").is_some());

        assert!(remote_tags(&ctx).remotes.is_empty(), "nothing asked yet");
        push(&ctx, "origin", "v1.0").unwrap();
        let t = remote_tags(&ctx);
        assert!(t.remotes["origin"].contains_key("v1.0"));
        assert!(!t.remotes["origin"].contains_key("light"));
        assert_eq!(t.remotes["origin"]["v1.0"], t.local["v1.0"]);

        delete(&ctx, "v1.0").unwrap();
        assert!(ctx.rev("refs/tags/v1.0").is_none());
        undo::undo_last(&ctx).unwrap();
        assert_eq!(
            sh(&work, &["cat-file", "-t", "v1.0"]),
            "tag",
            "undo brings the tag object back"
        );

        delete_remote(&ctx, "origin", "v1.0").unwrap();
        assert!(!remote_tags(&ctx).remotes["origin"].contains_key("v1.0"));
        assert!(ctx.rev("refs/tags/v1.0").is_some(), "the local tag stays");
    }
}
