//! Spread commit dates: give the unpushed commits of a branch new author and committer dates,
//! keeping their order, trees, authors and messages. The commits are rewritten in memory with
//! `git commit-tree` and the branch moves in one step; Undo puts it back. Pushed commits are
//! refused, since rewriting them would need a force push.

use std::path::Path;

use serde::{Deserialize, Serialize};

use crate::git;
use crate::reshape::{current_branch, ensure_idle, now, rev};
use crate::undo::{self, RefChange};

/// A commit the Redate dialog can change.
#[derive(Serialize, Debug, Clone, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct RedateCommit {
    /// The full hash.
    pub hash: String,
    /// The subject line.
    pub subject: String,
    /// Author date, unix seconds.
    pub author_time: i64,
    /// Committer date, unix seconds.
    pub commit_time: i64,
    /// A merge commit; a range of new dates cannot include one.
    pub merge: bool,
}

/// What the Redate dialog shows for a branch.
#[derive(Serialize, Debug, Clone, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct RedateSource {
    /// The local branch.
    pub branch: String,
    /// The commit the oldest unpushed one sits on, and its commit time.
    pub base: Option<String>,
    /// The commit time of `base`; new dates must not go before it.
    pub base_time: Option<i64>,
    /// Commits of the branch that no remote has, oldest first.
    pub commits: Vec<RedateCommit>,
    /// The branch is checked out, so the work tree moves with it.
    pub checked_out: bool,
}

/// New date for one commit: Unix seconds and the UTC offset in minutes (east positive).
#[derive(Deserialize, Debug, Clone)]
#[serde(rename_all = "camelCase")]
pub struct NewDate {
    /// The commit to redate.
    pub hash: String,
    /// New date, unix seconds.
    pub time: i64,
    /// UTC offset in minutes, east positive.
    pub offset: i32,
}

/// The unpushed commits of `branch`, oldest first, and the commit they sit on.
pub fn load(repo: &Path, branch: &str) -> Result<RedateSource, String> {
    let local = format!("refs/heads/{branch}");
    rev(repo, &local).ok_or(format!("{branch} is not a local branch."))?;
    let out = git::run(
        repo,
        &[
            "log",
            "--reverse",
            "--topo-order",
            "--format=%H%x00%P%x00%at%x00%ct%x00%s",
            &local,
            "--not",
            "--remotes",
        ],
    )?;
    let mut commits = Vec::new();
    let mut first_parent: Option<String> = None;
    for line in out.lines() {
        let p: Vec<&str> = line.splitn(5, '\0').collect();
        if p.len() < 5 {
            continue;
        }
        let parents: Vec<&str> = p[1].split_whitespace().collect();
        if commits.is_empty() {
            first_parent = parents.first().map(|s| s.to_string());
        }
        commits.push(RedateCommit {
            hash: p[0].to_string(),
            subject: p[4].to_string(),
            author_time: p[2].parse().unwrap_or(0),
            commit_time: p[3].parse().unwrap_or(0),
            merge: parents.len() > 1,
        });
    }
    let base_time = first_parent
        .as_ref()
        .and_then(|b| git::try_run(repo, &["show", "-s", "--format=%ct", b]))
        .and_then(|t| t.trim().parse().ok());
    Ok(RedateSource {
        branch: branch.into(),
        base: first_parent,
        base_time,
        commits,
        checked_out: current_branch(repo).ok().as_deref() == Some(branch),
    })
}

/// Git's raw date format: `1700000000 +0100`.
pub fn git_date(time: i64, offset: i32) -> String {
    let sign = if offset < 0 { '-' } else { '+' };
    let o = offset.unsigned_abs();
    format!("{time} {sign}{:02}{:02}", o / 60, o % 60)
}

/// The parts of a commit object that redating keeps.
struct Raw {
    /// The tree hash.
    tree: String,
    /// Author name and email.
    author: (String, String),
    /// Committer name and email.
    committer: (String, String),
    /// The full message.
    message: String,
}

/// Split `Name <email> …` into name and email.
fn ident(s: &str) -> (String, String) {
    match (s.find('<'), s.rfind('>')) {
        (Some(lt), Some(gt)) => (s[..lt].trim().to_string(), s[lt + 1..gt].to_string()),
        _ => (String::new(), String::new()),
    }
}

/// Read a commit object's tree, author, committer and message.
fn read_raw(repo: &Path, hash: &str) -> Result<Raw, String> {
    let raw = git::run(repo, &["cat-file", "commit", hash])?;
    let (head, message) = raw.split_once("\n\n").unwrap_or((raw.as_str(), ""));
    let mut r = Raw {
        tree: String::new(),
        author: Default::default(),
        committer: Default::default(),
        message: message.to_string(),
    };
    for line in head.lines() {
        if let Some(t) = line.strip_prefix("tree ") {
            r.tree = t.trim().to_string();
        } else if let Some(a) = line.strip_prefix("author ") {
            r.author = ident(a);
        } else if let Some(c) = line.strip_prefix("committer ") {
            r.committer = ident(c);
        }
    }
    Ok(r)
}

/// Rewrite the commits from `dates[0].hash` to the branch tip with the new dates.
pub fn apply(repo: &Path, branch: &str, dates: &[NewDate]) -> Result<String, String> {
    ensure_idle(repo)?;
    let src = load(repo, branch)?;
    let first = dates.first().ok_or("Pick the commits to redate.")?;
    let start = src
        .commits
        .iter()
        .position(|c| c.hash == first.hash)
        .ok_or("Only commits that are not on any remote can get new dates; pushed commits would need a force push.")?;
    let range = &src.commits[start..];
    if range.len() != dates.len() || range.iter().zip(dates).any(|(c, d)| c.hash != d.hash) {
        return Err(format!(
            "{branch} changed since the dates were planned; open the dialog again."
        ));
    }
    if range.iter().any(|c| c.merge) {
        return Err("The range contains a merge commit; spreading dates works on a straight line of commits.".into());
    }
    if dates.windows(2).any(|w| w[1].time < w[0].time) {
        return Err("The new dates must keep the commits' order.".into());
    }
    if dates.iter().any(|d| d.time > now() + 60) {
        return Err("A new date lies in the future.".into());
    }
    let parent = if start == 0 {
        src.base.clone()
    } else {
        Some(src.commits[start - 1].hash.clone())
    };
    let parent_time = if start == 0 {
        src.base_time
    } else {
        Some(src.commits[start - 1].commit_time)
    };
    if let Some(pt) = parent_time
        && first.time < pt
    {
        return Err("The first new date is before the commit it builds on.".into());
    }
    let old_tip = rev(repo, &format!("refs/heads/{branch}")).ok_or("The branch is gone.")?;
    let mut tip = parent;
    for d in dates {
        let raw = read_raw(repo, &d.hash)?;
        let date = git_date(d.time, d.offset);
        let mut args = vec!["commit-tree", raw.tree.as_str()];
        if let Some(p) = &tip {
            args.extend(["-p", p.as_str()]);
        }
        args.extend(["-F", "-"]);
        let env = [
            ("GIT_AUTHOR_NAME", raw.author.0.as_str()),
            ("GIT_AUTHOR_EMAIL", raw.author.1.as_str()),
            ("GIT_AUTHOR_DATE", date.as_str()),
            ("GIT_COMMITTER_NAME", raw.committer.0.as_str()),
            ("GIT_COMMITTER_EMAIL", raw.committer.1.as_str()),
            ("GIT_COMMITTER_DATE", date.as_str()),
        ];
        let hash = git::run_with_input_env(repo, &args, raw.message.as_bytes(), &env)?
            .trim()
            .to_string();
        tip = Some(hash);
    }
    let new_tip = tip.ok_or("Nothing to rewrite.")?;
    // The trees are unchanged, so moving the checked-out branch leaves the files alone.
    git::run(
        repo,
        &[
            "update-ref",
            "-m",
            "git-manager: spread dates",
            &format!("refs/heads/{branch}"),
            &new_tip,
            &old_tip,
        ],
    )?;
    let n = dates.len();
    let label = format!(
        "Spread the dates of {n} {} on {branch}",
        if n == 1 { "commit" } else { "commits" }
    );
    undo::record(
        repo,
        &label,
        vec![RefChange::branch(branch, Some(old_tip), Some(new_tip))],
    )?;
    Ok(format!("{label}."))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn formats_git_dates() {
        assert_eq!(git_date(1_700_000_000, 60), "1700000000 +0100");
        assert_eq!(git_date(1_700_000_000, -330), "1700000000 -0530");
        assert_eq!(git_date(5, 0), "5 +0000");
    }
}
