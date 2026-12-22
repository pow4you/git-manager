//! The divergence story (M42): the commits only the checked-out branch has next to the ones only
//! the other side has, for the Pull and Update dialogs. Read-only.

use serde::Serialize;

use crate::core::git;
use crate::core::repo_ctx::RepoCtx;

/// At most this many commits per side are listed; [`super::Divergence`] has the full counts.
const MAX_LISTED: &str = "--max-count=100";

/// A commit only one side has.
#[derive(Serialize, Debug, Clone, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct SideCommit {
    /// The full hash.
    pub hash: String,
    /// The subject line.
    pub subject: String,
    /// The author's name.
    pub author: String,
    /// When it was written, unix seconds.
    pub time: i64,
    /// The other side has a commit with the same patch.
    pub same: bool,
}

/// Both sides, newest first.
#[derive(Serialize, Debug, Clone, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct Story {
    /// Only on the checked-out branch.
    pub ours: Vec<SideCommit>,
    /// Only on the other side.
    pub theirs: Vec<SideCommit>,
}

/// One side of `HEAD...other`.
fn side(ctx: &RepoCtx, only: &str, range: &str) -> Result<Vec<SideCommit>, String> {
    let out = ctx.run(&[
        "log",
        "--topo-order",
        only,
        "--cherry-mark",
        MAX_LISTED,
        "--format=%m%x1f%H%x1f%an%x1f%at%x1f%s%x1e",
        range,
    ])?;
    Ok(git::records(&out, '\x1e')
        .filter_map(|r| {
            let f: Vec<&str> = r.trim_start().splitn(5, '\x1f').collect();
            (f.len() == 5).then(|| SideCommit {
                same: f[0] == "=",
                hash: f[1].to_string(),
                author: f[2].to_string(),
                time: f[3].parse().unwrap_or(0),
                subject: f[4].trim_end().to_string(),
            })
        })
        .collect())
}

/// The commits only HEAD has and only `other` (a full ref) has.
pub fn between(ctx: &RepoCtx, other: &str) -> Result<Story, String> {
    let range = format!("HEAD...{other}");
    Ok(Story {
        ours: side(ctx, "--left-only", &range)?,
        theirs: side(ctx, "--right-only", &range)?,
    })
}
