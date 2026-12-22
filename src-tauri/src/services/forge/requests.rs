//! Pull and merge requests beyond the list: review state, and fetching a request's head so it can
//! be shown in the graph or checked out, also when it comes from a fork.
//!
//! A fetched head is kept at `refs/pull/<remote>/<number>`, outside `refs/remotes`, so a fetch
//! with `--prune` leaves it alone and it is not listed as a remote branch. The graph walks these
//! refs; they are deleted once the request is no longer open.


use crate::core::repo_ctx::RepoCtx;
use super::http::Client;
use super::{ForgeRepo, Kind, PullRequest, connect, github, gitlab};
use crate::services::undo::{self, RefChange};
use crate::core::repo_state::ensure_idle;

/// The most requests whose reviews are read on each load.
const MAX_REVIEWED: usize = 20;

/// Fill in the review state of the first requests. A failure leaves what the list said.
pub(crate) fn add_reviews(client: &Client, fr: &ForgeRepo, prs: &mut [PullRequest]) {
    for pr in prs.iter_mut().take(MAX_REVIEWED) {
        let state = match fr.kind {
            Kind::Github => github::review_state(client, fr, pr.number),
            Kind::Gitlab => gitlab::review_state(client, fr, pr.number),
        };
        if let Ok(Some(s)) = state {
            pr.review = combine(&pr.review, &s);
        }
    }
}

/// Ask people (and GitHub teams, `organization/team`) to review a request.
pub fn ask_reviewers(ctx: &RepoCtx, number: u64, names: &[String]) -> Result<(), String> {
    let (fr, client) = connect(ctx)?;
    match fr.kind {
        Kind::Github => github::ask_reviewers(&client, &fr, number, names),
        Kind::Gitlab => gitlab::ask_reviewers(&client, &fr, number, names),
    }
}

/// The list's review state (who was asked) with the verdicts read separately: requested changes
/// win, then a still-pending request, then an approval.
pub fn combine(listed: &str, verdict: &str) -> String {
    match (listed, verdict) {
        ("changes", _) | (_, "changes") => "changes",
        ("waiting", "approved") | ("waiting", "waiting") => "waiting",
        (_, "approved") => "approved",
        (l, _) => l,
    }
    .into()
}

/// The ref a request's fetched head is kept at.
pub fn head_ref(remote: &str, number: u64) -> String {
    format!("refs/pull/{remote}/{number}")
}

/// The ref the forge serves a request's head under.
fn forge_ref(kind: Kind, number: u64) -> String {
    match kind {
        Kind::Github => format!("refs/pull/{number}/head"),
        Kind::Gitlab => format!("refs/merge-requests/{number}/head"),
    }
}

/// Delete fetched heads of requests that are no longer open.
pub(crate) fn forget_closed(ctx: &RepoCtx, fr: &ForgeRepo, open: &[PullRequest]) {
    let prefix = format!("refs/pull/{}/", fr.remote);
    let Some(list) = ctx.try_run(&["for-each-ref", "--format=%(refname)", &prefix]) else {
        return;
    };
    // Something is changing: the next refresh does it.
    let Some(_lane) = ctx.try_write_lane() else {
        return;
    };
    for r in list.lines().map(str::trim) {
        let n = r.strip_prefix(&prefix).and_then(|n| n.parse::<u64>().ok());
        if n.is_some_and(|n| !open.iter().any(|p| p.number == n)) {
            let _ = ctx.run(&["update-ref", "-d", r]);
        }
    }
}

/// Fetch a request's head (`pull/<n>/head`, `merge-requests/<n>/head`) to
/// `refs/pull/<remote>/<n>` and return its commit.
pub fn fetch_head(ctx: &RepoCtx, number: u64) -> Result<String, String> {
    let fr = super::repo_of(ctx).ok_or(super::NO_FORGE)?;
    let local = head_ref(&fr.remote, number);
    let spec = format!("+{}:{local}", forge_ref(fr.kind, number));
    crate::services::sync::autosync::exclusive(ctx, || {
        ctx.run_env(
            &["fetch", "--no-tags", "--no-write-fetch-head", &fr.remote, &spec],
            &[],
        )
    })?;
    ctx.rev(&local).ok_or(format!("{} did not send the head of {number}.", fr.remote))
}

/// The local branch a request from a fork is checked out as.
pub fn fork_branch(number: u64) -> String {
    format!("pr-{number}")
}

/// Check out a request from a fork: fetch its head and switch to `pr-<n>` made from it. When
/// that branch already exists it is moved forward only if it has nothing of its own.
pub fn check_out_fork(ctx: &RepoCtx, number: u64) -> Result<String, String> {
    ensure_idle(ctx)?;
    let (fr, _) = connect(ctx)?;
    let sha = fetch_head(ctx, number)?;
    let _lane = ctx.write_lane();
    ensure_idle(ctx)?;
    let branch = fork_branch(number);
    let local = format!("refs/heads/{branch}");
    match ctx.rev(&local) {
        None => {
            crate::services::rewrite::commits::create_branch(ctx, &branch, &sha, true)?;
            Ok(format!("Checked out {}{number} as {branch}.", sign(fr.kind)))
        }
        Some(old) => {
            crate::services::rewrite::merge::switch(ctx, &branch)?;
            if old == sha {
                return Ok(format!("Switched to {branch}."));
            }
            let behind_only = ctx.is_ancestor(&old, &sha)?;
            if !behind_only {
                return Ok(format!(
                    "Switched to {branch}. It has commits the request does not, so it was left as it is."
                ));
            }
            let intent = undo::intend(
                ctx,
                &format!("Update {branch} to {}{number}", sign(fr.kind)),
                &[RefChange::branch(&branch, Some(old), Some(sha.clone()))],
            )?;
            let merged = ctx.run(&["merge", "--ff-only", &sha]);
            let settled = intent.done();
            merged?;
            settled?;
            Ok(format!("Switched to {branch} and brought it up to date."))
        }
    }
}

/// `#` on GitHub, `!` on GitLab.
fn sign(kind: Kind) -> &'static str {
    match kind {
        Kind::Github => "#",
        Kind::Gitlab => "!",
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn review_states_combine() {
        assert_eq!(combine("none", "approved"), "approved");
        assert_eq!(combine("waiting", "approved"), "waiting");
        assert_eq!(combine("waiting", "changes"), "changes");
        assert_eq!(combine("changes", "approved"), "changes");
        assert_eq!(combine("none", "none"), "none");
        assert_eq!(combine("waiting", "none"), "waiting");
    }

    #[test]
    fn heads_are_kept_outside_remote_branches() {
        assert_eq!(head_ref("origin", 4), "refs/pull/origin/4");
        assert_eq!(forge_ref(Kind::Gitlab, 4), "refs/merge-requests/4/head");
        assert_eq!(fork_branch(12), "pr-12");
    }
}
