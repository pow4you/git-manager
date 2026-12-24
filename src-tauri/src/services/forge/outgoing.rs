//! Pushing a branch, and the receipt before it (M42): where it goes and as whom, the commits that
//! go out, large and binary files, and what looks like a credential in them ([`secrets`]). The
//! receipt only reads, and asks no server: whether the forge protects the branch is a question of
//! its own ([`protected`]).
//!
//! These checks help the person who pushes; they are not a policy, and git or another tool can
//! push without them.
//!
//! A push never forces, except from the divergence story, where it replaces the upstream only while
//! that is still at the commit the app showed (`--force-with-lease=<ref>:<commit>`).

use std::collections::{BTreeMap, HashSet};

use serde::Serialize;

use super::http::Client;
use super::secrets::{Finding, Scanner};
use super::{Kind, auth, github, gitlab, parse_remote, repo_of};
use crate::core::redact;
use crate::core::repo_ctx::RepoCtx;
use crate::core::repo_state::ensure_idle;
use crate::services::remotes;
use crate::services::undo::archive;

/// Files from this size on (bytes) are called large.
pub const LARGE: u64 = 1024 * 1024;
/// Commits whose lines are scanned, newest first.
const MAX_SCANNED: usize = 500;
/// Lines shown on each side of a finding, and how much of a long line.
const AROUND: usize = 3;
const MAX_WIDTH: usize = 300;
/// Commits, files and findings listed.
const MAX_LISTED: usize = 100;

/// A commit in the receipt.
#[derive(Serialize, Debug, Clone, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct OutCommit {
    /// The full hash.
    pub hash: String,
    /// The subject line.
    pub subject: String,
    /// The author's name.
    pub author: String,
}

/// A large or binary file that goes out.
#[derive(Serialize, Debug, Clone, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct OutFile {
    /// The path.
    pub path: String,
    /// Bytes, the largest version that goes out.
    pub size: u64,
    /// Not text.
    pub binary: bool,
    /// At least [`LARGE`].
    pub large: bool,
}

/// What a push would do.
#[derive(Serialize, Debug)]
#[serde(rename_all = "camelCase")]
pub struct PushReceipt {
    /// The local branch.
    pub branch: String,
    /// The remote it goes to.
    pub remote: String,
    /// The branch there.
    pub remote_branch: String,
    /// Where git sends it, credentials masked.
    pub url: String,
    /// Where the remote is fetched from, when that is another place.
    pub fetch_url: Option<String>,
    /// The account git signs in with; none for SSH and unknown hosts.
    pub login: Option<String>,
    /// The remote does not have the branch yet.
    pub new_branch: bool,
    /// The commits the remote branch does not have, newest first (at most [`MAX_LISTED`]).
    pub commits: Vec<OutCommit>,
    /// How many there are.
    pub total: usize,
    /// The commits only the remote branch has: a force push takes them off it, and a plain one is
    /// refused because of them.
    pub theirs: Vec<OutCommit>,
    /// How many there are.
    pub theirs_total: usize,
    /// Where the remote branch was last seen: what a force push insists on.
    pub lease: Option<String>,
    /// Large and binary files, the largest first.
    pub files: Vec<OutFile>,
    /// What looks like a credential in the lines that go out.
    pub findings: Vec<Finding>,
    /// How many commits have lines that go out, and how many of them were scanned.
    pub new_commits: usize,
    /// See [`Self::new_commits`].
    pub scanned: usize,
}

/// The lines around a finding, with the value in the clear.
#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct SecretLines {
    /// Up to [`AROUND`] lines above it.
    pub above: Vec<String>,
    /// What its line has before the value.
    pub before: String,
    /// The value.
    pub value: String,
    /// What its line has after the value.
    pub after: String,
    /// Up to [`AROUND`] lines below it.
    pub below: Vec<String>,
}

/// Where a push goes.
struct Target {
    remote: String,
    branch: String,
}

impl Target {
    fn tracking(&self) -> String {
        format!("refs/remotes/{}/{}", self.remote, self.branch)
    }
}

fn config(ctx: &RepoCtx, key: &str) -> Option<String> {
    ctx.try_run(&["config", "--get", key]).map(|s| s.trim().to_string()).filter(|s| !s.is_empty())
}

/// A plain push goes to the forge's remote under the branch's own name; a forced one to the
/// upstream, which the divergence story compared with.
fn target(ctx: &RepoCtx, branch: &str, force: bool) -> Result<Target, String> {
    ctx.branch_tip(branch)?;
    let own_remote = config(ctx, &format!("branch.{branch}.remote"));
    if force {
        let merge = config(ctx, &format!("branch.{branch}.merge"));
        let upstream = merge.as_deref().and_then(|m| m.strip_prefix("refs/heads/"));
        return match (own_remote.filter(|r| r != "."), upstream) {
            (Some(remote), Some(b)) => Ok(Target { remote, branch: b.to_string() }),
            _ => Err(format!("{branch} has no upstream branch on a remote.")),
        };
    }
    let remote = repo_of(ctx).map(|g| g.remote).or(own_remote).or_else(|| remotes::main(ctx)).unwrap_or_else(|| "origin".into());
    Ok(Target { remote, branch: branch.to_string() })
}

/// Push a local branch and set it as upstream. With `lease` (the commit the remote branch was
/// shown at) it replaces that branch, only if it is still there; what it had goes to the Archive.
pub fn push(ctx: &RepoCtx, branch: &str, lease: Option<&str>) -> Result<String, String> {
    ensure_idle(ctx)?;
    let to = target(ctx, branch, lease.is_some())?;
    let place = format!("{}/{}", to.remote, to.branch);
    let spec = format!("refs/heads/{branch}:refs/heads/{}", to.branch);
    let Some(seen) = lease else {
        ctx.run_env(&["push", "--set-upstream", &to.remote, &spec], &[])?;
        return Ok(format!("Pushed {branch} to {}.", to.remote));
    };
    let insist = format!("--force-with-lease=refs/heads/{}:{seen}", to.branch);
    ctx.run_env(&["push", &insist, "--set-upstream", &to.remote, &spec], &[]).map_err(|e| {
        if e.contains("stale info") {
            format!("{place} has changed since it was shown, so nothing was pushed. Pull again to see what is new.")
        } else {
            e
        }
    })?;
    // Under a name of its own: the branch itself exists, so it could not come back as that.
    archive::keep_branch(ctx, &format!("{}-replaced", to.branch), seen, Some(&to.remote))?;
    Ok(format!("Replaced {place} with {branch}. The Archive keeps what was there."))
}

/// A rebased branch to push.
pub(crate) struct Rebased {
    /// The local branch.
    pub branch: String,
    /// The remote it goes to.
    pub remote: String,
    /// The branch there.
    pub remote_branch: String,
    /// Where that was when the user agreed: it is replaced only while it is still there.
    pub seen: String,
}

/// Push rebased branches over what their remote has, all of a remote's or none of them.
pub(crate) fn push_rebased(ctx: &RepoCtx, branches: &[Rebased]) -> Result<(), String> {
    let mut by_remote: BTreeMap<&str, Vec<&Rebased>> = BTreeMap::new();
    for b in branches {
        by_remote.entry(&b.remote).or_default().push(b);
    }
    for (remote, all) in by_remote {
        let leases = all.iter().map(|b| format!("--force-with-lease=refs/heads/{}:{}", b.remote_branch, b.seen));
        let specs = all.iter().map(|b| format!("refs/heads/{}:refs/heads/{}", b.branch, b.remote_branch));
        let args: Vec<String> = std::iter::once("--atomic".to_string())
            .chain(leases)
            .chain([remote.to_string()])
            .chain(specs)
            .collect();
        let mut push = vec!["push"];
        push.extend(args.iter().map(String::as_str));
        ctx.run_env(&push, &[]).map_err(|e| {
            if e.contains("stale info") {
                format!("{remote} has newer commits on one of these branches, so none was pushed there. Sync the stack again.")
            } else {
                e
            }
        })?;
    }
    Ok(())
}

/// The commits of `range` (revision arguments), newest first, and how many there are.
fn commits(ctx: &RepoCtx, range: &[&str]) -> Result<(Vec<OutCommit>, usize), String> {
    let max = format!("--max-count={MAX_LISTED}");
    let out = ctx.run(&[&["log", max.as_str(), "--format=%H%x1f%an%x1f%s"], range].concat())?;
    let list = out
        .lines()
        .filter_map(|l| {
            let mut f = l.splitn(3, '\x1f');
            let (hash, author, subject) = (f.next()?, f.next()?, f.next()?);
            Some(OutCommit { hash: hash.into(), subject: subject.into(), author: author.into() })
        })
        .collect();
    Ok((list, count(ctx, range)?))
}

fn count(ctx: &RepoCtx, range: &[&str]) -> Result<usize, String> {
    Ok(ctx.run(&[&["rev-list", "--count"], range].concat())?.trim().parse().unwrap_or(0))
}

/// What the lines of a `git log -p` add: findings, and the binary files named in it.
fn read_patches(out: &str) -> (Vec<Finding>, HashSet<String>) {
    let scanner = Scanner::new();
    let mut findings: Vec<Finding> = Vec::new();
    let mut seen = HashSet::new();
    let mut binary = HashSet::new();
    let (mut commit, mut path, mut line, mut in_hunk) = ("", "", 0, false);
    for l in out.lines() {
        if let Some(hash) = l.strip_prefix("commit ") {
            (commit, in_hunk) = (hash, false);
        } else if l.starts_with("diff --git ") {
            in_hunk = false;
        } else if let Some(head) = l.strip_prefix("@@ ") {
            in_hunk = true;
            let start = head.split_once('+').map_or("", |(_, new)| new);
            line = start.split([',', ' ']).next().and_then(|n| n.parse().ok()).unwrap_or(0);
        } else if in_hunk {
            if let Some(added) = l.strip_prefix('+') {
                for f in scanner.line(added, path, line, commit) {
                    if seen.insert(f.id.clone()) {
                        findings.push(f);
                    }
                }
                line += 1;
            }
        } else if let Some(p) = l.strip_prefix("+++ b/") {
            // Git ends a path with spaces in it with a tab.
            path = p.trim_end_matches('\t');
        } else if let Some(names) = l.strip_prefix("Binary files ").and_then(|n| n.strip_suffix(" differ"))
            && let Some((_, p)) = names.rsplit_once(" and b/")
        {
            binary.insert(p.to_string());
        }
    }
    findings.truncate(MAX_LISTED);
    (findings, binary)
}

/// Large files among the objects `range` brings, and the size of each one in `binary`.
fn files(ctx: &RepoCtx, range: &[&str], binary: &HashSet<String>) -> Result<Vec<OutFile>, String> {
    let objects = ctx.run(&[&["rev-list", "--objects"], range].concat())?;
    let sizes = ctx.run_with_input(
        &["cat-file", "--batch-check=%(objecttype) %(objectsize) %(rest)"],
        objects.as_bytes(),
    )?;
    let mut found: BTreeMap<&str, u64> = BTreeMap::new();
    for l in sizes.lines() {
        let mut f = l.splitn(3, ' ');
        let (Some("blob"), Some(size), Some(path)) = (f.next(), f.next(), f.next()) else { continue };
        let size = size.parse().unwrap_or(0);
        if size >= LARGE || binary.contains(path) {
            let largest = found.entry(path).or_default();
            *largest = size.max(*largest);
        }
    }
    let mut files: Vec<OutFile> = found
        .into_iter()
        .map(|(path, size)| OutFile { path: path.into(), size, binary: binary.contains(path), large: size >= LARGE })
        .collect();
    files.sort_by_key(|f| std::cmp::Reverse(f.size));
    files.truncate(MAX_LISTED);
    Ok(files)
}

/// What pushing `branch` would do; `force`: replacing its upstream.
pub fn receipt(ctx: &RepoCtx, branch: &str, force: bool) -> Result<PushReceipt, String> {
    let to = target(ctx, branch, force)?;
    let local = format!("refs/heads/{branch}");
    let tracking = to.tracking();
    let lease = ctx.rev(&tracking);
    // What the remote has under any name does not go out again.
    let known = format!("--remotes={}", to.remote);
    let unknown = [local.as_str(), "--not", known.as_str()];
    let ((list, total), (theirs, theirs_total)) = if lease.is_some() {
        (commits(ctx, &[&local, "--not", &tracking])?, commits(ctx, &[&tracking, "--not", &local])?)
    } else {
        (commits(ctx, &unknown)?, (Vec::new(), 0))
    };
    let new_commits = count(ctx, &unknown)?;
    let max = format!("--max-count={MAX_SCANNED}");
    let patches = [
        // Large files count as binary, so that their lines are not read.
        "-c", "core.bigFileThreshold=5m", "-c", "core.quotePath=false",
        "log", "-p", "-U0", "--no-color", "--no-ext-diff", "--no-textconv", "--no-renames",
        "--src-prefix=a/", "--dst-prefix=b/", "--format=commit %H", &max,
    ];
    let (findings, binary) = read_patches(&ctx.run(&[&patches[..], &unknown].concat())?);
    let get_url = |args: &[&str]| ctx.try_run(args).map(|u| u.lines().next().unwrap_or_default().trim().to_string());
    let fetch = get_url(&["remote", "get-url", &to.remote]).unwrap_or_default();
    let url = get_url(&["remote", "get-url", "--push", &to.remote]).unwrap_or_else(|| fetch.clone());
    let login = url
        .starts_with("http")
        .then(|| parse_remote(ctx, &url))
        .flatten()
        .and_then(|(host, _, _)| auth::login_of(ctx, &host));
    Ok(PushReceipt {
        files: files(ctx, &unknown, &binary)?,
        fetch_url: (fetch != url).then(|| redact::secrets(&fetch)),
        url: redact::secrets(&url),
        login,
        new_branch: lease.is_none(),
        commits: list,
        total,
        theirs,
        theirs_total,
        lease,
        findings,
        scanned: new_commits.min(MAX_SCANNED),
        new_commits,
        branch: branch.to_string(),
        remote: to.remote,
        remote_branch: to.branch,
    })
}

/// Show the finding `id`, on line `line` (from 1) of `path` in `commit`.
pub fn secret_lines(ctx: &RepoCtx, commit: &str, path: &str, line: usize, id: &str) -> Result<SecretLines, String> {
    let commit = ctx.rev(&format!("{commit}^{{commit}}")).ok_or("That commit is no longer there.")?;
    let text = ctx.run(&["cat-file", "blob", &format!("{commit}:{path}")])?;
    let lines: Vec<&str> = text.lines().collect();
    let at = line.checked_sub(1).filter(|at| *at < lines.len());
    let (at, found) = at
        .and_then(|at| Some((at, Scanner::new().find(lines[at], path, id)?)))
        .ok_or_else(|| format!("Line {line} of {path} no longer holds it."))?;
    let start = |l: &str| l.chars().take(MAX_WIDTH).collect::<String>();
    let all = |lines: &[&str]| lines.iter().map(|l| start(l)).collect();
    let before = &lines[at][..found.start];
    let cut = before.char_indices().rev().nth(MAX_WIDTH - 1).map_or(0, |(i, _)| i);
    Ok(SecretLines {
        above: all(&lines[at.saturating_sub(AROUND)..at]),
        before: before[cut..].into(),
        value: lines[at][found.clone()].into(),
        after: start(&lines[at][found.end..]),
        below: all(&lines[at + 1..lines.len().min(at + 1 + AROUND)]),
    })
}

/// Whether the forge protects the branch `branch` is pushed to; none when it cannot say (no forge,
/// not signed in, offline, or the branch is not there yet).
pub fn protected(ctx: &RepoCtx, branch: &str, force: bool) -> Option<bool> {
    let to = target(ctx, branch, force).ok()?;
    let fr = repo_of(ctx).filter(|fr| fr.remote == to.remote)?;
    let client = Client::if_signed_in(ctx, &fr)?;
    match fr.kind {
        Kind::Github => github::protects(&client, &fr, &to.branch),
        Kind::Gitlab => gitlab::protects(&client, &fr, &to.branch),
    }
    .ok()
    .flatten()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn patches_are_read_line_by_line() {
        let token = format!("{}a1B2c3D4e5F6g7H8i9J0k1L2m3N4o5P6q7R8", "ghp_");
        let log = format!(
            "commit abc\n\ndiff --git a/my file.txt b/my file.txt\n--- a/my file.txt\t\n+++ b/my file.txt\t\n@@ -1 +1,2 @@ fn x\n-old {token}\n+++ b/not-a-header\n+key {token}\n\\ No newline at end of file\ndiff --git a/i.png b/i.png\nnew file mode 100644\nBinary files /dev/null and b/i.png differ\n"
        );
        let (findings, binary) = read_patches(&log);
        assert_eq!(findings.len(), 1, "removed lines do not count");
        let f = &findings[0];
        assert_eq!((f.commit.as_str(), f.path.as_str(), f.line), ("abc", "my file.txt", 2));
        assert_eq!(binary, HashSet::from(["i.png".to_string()]));
    }
}
