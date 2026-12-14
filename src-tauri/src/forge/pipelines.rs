//! Pipelines: recent runs of GitHub Actions or GitLab CI on the checked-out and the default
//! branch, and running the failed parts of one again.

use std::path::Path;

use serde::{Deserialize, Serialize};

use super::http::Client;
use super::{ForgeRepo, Kind, connect, github, gitlab};
use crate::git;

/// One pipeline run (a GitHub Actions workflow run, a GitLab pipeline).
#[derive(Serialize, Deserialize, Debug, Clone, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct Pipeline {
    /// The forge's id, used to run it again.
    pub id: u64,
    /// The run's number shown on the forge (GitHub's run number, GitLab's `iid`).
    pub number: u64,
    /// The workflow's name (GitHub) or the pipeline's name, else what started it (GitLab).
    pub name: String,
    /// The branch it ran on.
    pub branch: String,
    /// The commit it ran on.
    pub sha: String,
    /// `queued`, `running`, `waiting` (needs someone), `success`, `failure`, `canceled` or
    /// `skipped`.
    pub state: String,
    /// Its page.
    pub url: String,
    /// When it started (ISO 8601).
    pub started_at: String,
    /// When it last changed (ISO 8601); its end once it has finished.
    pub updated_at: String,
}

/// Runs shown per branch.
const PER_BRANCH: usize = 10;
/// Runs shown in all.
const SHOWN: usize = 15;

/// The branches whose runs are shown: the checked-out one, then the default branch.
pub fn branches(repo: &Path, default: Option<&str>) -> Vec<String> {
    let mut out = Vec::new();
    if let Some(head) = git::try_run(repo, &["symbolic-ref", "--quiet", "--short", "HEAD"]) {
        out.push(head.trim().to_string());
    }
    if let Some(d) = default
        && !out.iter().any(|b| b == d)
    {
        out.push(d.to_string());
    }
    out.retain(|b| !b.is_empty());
    out
}

/// Recent runs on `branches`, newest first.
pub(crate) fn load(
    client: &Client,
    fr: &ForgeRepo,
    branches: &[String],
) -> Result<Vec<Pipeline>, String> {
    let mut all = Vec::new();
    for b in branches {
        let list = match fr.kind {
            Kind::Github => github::runs(client, fr, b, PER_BRANCH)?,
            Kind::Gitlab => gitlab::pipelines(client, fr, b, PER_BRANCH)?,
        };
        all.extend(list);
    }
    Ok(newest_first(all))
}

/// Runs without duplicates, newest first, at most [`SHOWN`].
pub fn newest_first(mut all: Vec<Pipeline>) -> Vec<Pipeline> {
    // ISO 8601 times in UTC sort as text.
    all.sort_by(|a, b| b.started_at.cmp(&a.started_at).then(b.id.cmp(&a.id)));
    all.dedup_by_key(|p| p.id);
    all.truncate(SHOWN);
    all
}

/// Run the failed jobs of a pipeline again (GitHub: `rerun-failed-jobs`, GitLab: `retry`).
pub fn run_again(repo: &Path, id: u64) -> Result<String, String> {
    let (fr, client) = connect(repo)?;
    match fr.kind {
        Kind::Github => github::rerun(&client, &fr, id)?,
        Kind::Gitlab => gitlab::retry(&client, &fr, id)?,
    }
    Ok(format!("{} runs the failed jobs again.", fr.kind.label()))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn run(id: u64, at: &str) -> Pipeline {
        Pipeline {
            id,
            number: id,
            name: "CI".into(),
            branch: "main".into(),
            sha: "abc".into(),
            state: "success".into(),
            url: String::new(),
            started_at: at.into(),
            updated_at: at.into(),
        }
    }

    #[test]
    fn runs_are_sorted_and_deduplicated() {
        let list = newest_first(vec![
            run(1, "2026-12-01T10:00:00Z"),
            run(3, "2026-12-03T10:00:00Z"),
            run(1, "2026-12-01T10:00:00Z"),
            run(2, "2026-12-02T10:00:00Z"),
        ]);
        let ids: Vec<u64> = list.iter().map(|p| p.id).collect();
        assert_eq!(ids, [3, 2, 1]);
    }
}
