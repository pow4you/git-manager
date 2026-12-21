//! Pipelines: recent runs of GitHub Actions or GitLab CI on the checked-out and the default
//! branch, running the failed parts of one again, and starting a new one on a branch.

use std::path::Path;

use serde::{Deserialize, Serialize};

use crate::core::repo_ctx::RepoCtx;
use super::http::Client;
use super::{ForgeRepo, Kind, connect, github, gitlab, repo_of};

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
pub fn branches(ctx: &RepoCtx, default: Option<&str>) -> Vec<String> {
    let mut out = Vec::new();
    if let Some(head) = ctx.try_run(&["symbolic-ref", "--quiet", "--short", "HEAD"]) {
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
pub fn run_again(ctx: &RepoCtx, id: u64) -> Result<String, String> {
    let (fr, client) = connect(ctx)?;
    match fr.kind {
        Kind::Github => github::rerun(&client, &fr, id)?,
        Kind::Gitlab => gitlab::retry(&client, &fr, id)?,
    }
    Ok(format!("{} runs the failed jobs again.", fr.kind.label()))
}

/// A GitHub workflow that can be started by hand (`on: workflow_dispatch`).
#[derive(Serialize, Debug, Clone, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct Workflow {
    /// Its file in `.github/workflows`, which the API takes as its id.
    pub file: String,
    /// Its `name:`, else the file name.
    pub name: String,
}

/// What a new pipeline can run: GitHub's workflows started by hand (GitLab has one pipeline per
/// branch, so none), and the branches the forge has.
#[derive(Serialize, Debug, Clone, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct RunChoices {
    pub workflows: Vec<Workflow>,
    pub branches: Vec<String>,
    /// GitLab: `.gitlab-ci.yml` exists in the work tree.
    pub ci_file: bool,
}

/// The workflows and branches for a new pipeline, read from the work tree and the remote-tracking
/// branches, so it needs no request.
pub fn run_choices(ctx: &RepoCtx) -> Result<RunChoices, String> {
    let fr = repo_of(ctx).ok_or("This repository is not on GitHub or GitLab.")?;
    let workflows = match fr.kind {
        Kind::Github => manual_workflows(&ctx.path().join(".github").join("workflows")),
        Kind::Gitlab => Vec::new(),
    };
    let prefix = format!("refs/remotes/{}", fr.remote);
    let refs = ctx.try_run(&["for-each-ref", "--format=%(refname:lstrip=3)", &prefix]).unwrap_or_default();
    let branches = refs
        .lines()
        .map(str::trim)
        .filter(|b| !b.is_empty() && *b != "HEAD")
        .map(String::from)
        .collect();
    let ci_file = fr.kind == Kind::Gitlab && ctx.path().join(GITLAB_CI).is_file();
    Ok(RunChoices { workflows, branches, ci_file })
}

/// The workflow files in `dir` that can be started by hand, by name.
fn manual_workflows(dir: &Path) -> Vec<Workflow> {
    let Ok(entries) = std::fs::read_dir(dir) else {
        return Vec::new();
    };
    let mut out: Vec<Workflow> = entries
        .flatten()
        .filter_map(|e| {
            let file = e.file_name().to_string_lossy().into_owned();
            if !(file.ends_with(".yml") || file.ends_with(".yaml")) {
                return None;
            }
            let text = std::fs::read_to_string(e.path()).ok()?;
            manual_workflow(&file, &text)
        })
        .collect();
    out.sort_by(|a, b| a.name.to_lowercase().cmp(&b.name.to_lowercase()));
    out
}

/// The workflow in `text` if it can be started by hand: `workflow_dispatch` outside a comment.
/// Its name is the top-level `name:`.
fn manual_workflow(file: &str, text: &str) -> Option<Workflow> {
    let code = |line: &str| line.split(" #").next().unwrap_or("").to_string();
    if !text.lines().filter(|l| !l.trim_start().starts_with('#')).any(|l| code(l).contains("workflow_dispatch")) {
        return None;
    }
    let name = text
        .lines()
        .find_map(|l| l.strip_prefix("name:"))
        .map(|n| code(n).trim().trim_matches(['"', '\'']).to_string())
        .filter(|n| !n.is_empty())
        .unwrap_or_else(|| file.to_string());
    Some(Workflow { file: file.to_string(), name })
}

/// GitLab's pipeline file, at the top of the work tree.
pub const GITLAB_CI: &str = ".gitlab-ci.yml";

/// A new pipeline file from a starter, returned as its path in the work tree: on GitHub
/// `.github/workflows/<name>.yml` (started on push, pull requests and by hand), on GitLab
/// `.gitlab-ci.yml`. Never overwrites a file.
pub fn create_workflow(ctx: &RepoCtx, name: &str) -> Result<String, String> {
    let _lane = ctx.write_lane();
    let fr = repo_of(ctx).ok_or("This repository is not on GitHub or GitLab.")?;
    let (rel, text) = match fr.kind {
        Kind::Github => {
            let name = name.trim();
            let file = file_name(name).ok_or("Give the workflow a name.")?;
            let default = ctx.try_run(&["symbolic-ref", "--quiet", "--short", &format!("refs/remotes/{}/HEAD", fr.remote)])
                .and_then(|r| r.trim().split_once('/').map(|(_, b)| b.to_string()))
                .unwrap_or_else(|| "main".into());
            (format!(".github/workflows/{file}"), github_starter(name, &default))
        }
        Kind::Gitlab => (GITLAB_CI.to_string(), GITLAB_STARTER.to_string()),
    };
    let path = ctx.path().join(&rel);
    if path.exists() {
        return Err(format!("{rel} already exists."));
    }
    if let Some(dir) = path.parent() {
        std::fs::create_dir_all(dir).map_err(|e| format!("Could not create {}: {e}", dir.display()))?;
    }
    std::fs::write(&path, text).map_err(|e| format!("Could not write {rel}: {e}"))?;
    Ok(rel)
}

/// A workflow's file name from its name: "Build and test" is `build-and-test.yml`.
pub fn file_name(name: &str) -> Option<String> {
    let mut slug = String::new();
    for c in name.trim().chars() {
        if c.is_ascii_alphanumeric() {
            slug.push(c.to_ascii_lowercase());
        } else if !slug.is_empty() && !slug.ends_with('-') {
            slug.push('-');
        }
    }
    let slug = slug.trim_end_matches('-');
    (!slug.is_empty()).then(|| format!("{slug}.yml"))
}

fn github_starter(name: &str, default: &str) -> String {
    format!(
        "name: {name}\n\non:\n  push:\n    branches: [{default}]\n  pull_request:\n  workflow_dispatch:\n\njobs:\n  build:\n    runs-on: ubuntu-latest\n    steps:\n      - uses: actions/checkout@v4\n      - name: Build\n        run: echo \"Add the build steps here\"\n"
    )
}

const GITLAB_STARTER: &str = "stages: [build, test]\n\nbuild:\n  stage: build\n  script:\n    - echo \"Add the build steps here\"\n\ntest:\n  stage: test\n  script:\n    - echo \"Add the tests here\"\n";

/// Start a pipeline on `branch`: GitHub runs `workflow` (a file in `.github/workflows`), GitLab
/// the project's pipeline.
pub fn run_new(ctx: &RepoCtx, workflow: Option<&str>, branch: &str) -> Result<String, String> {
    let (fr, client) = connect(ctx)?;
    match fr.kind {
        Kind::Github => {
            let file = workflow.ok_or("Choose a workflow.")?;
            github::dispatch(&client, &fr, file, branch)?;
            Ok(format!("GitHub starts {file} on {branch}."))
        }
        Kind::Gitlab => {
            gitlab::run_pipeline(&client, &fr, branch)?;
            Ok(format!("GitLab starts a pipeline on {branch}."))
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_workflow_started_by_hand_is_found_by_its_name() {
        let w = manual_workflow("ci.yml", "name: \"Build and test\"  # main CI\non:\n  push:\n  workflow_dispatch:\n");
        assert_eq!(w, Some(Workflow { file: "ci.yml".into(), name: "Build and test".into() }));
        let unnamed = manual_workflow("deploy.yaml", "on: [workflow_dispatch]\njobs: {}\n");
        assert_eq!(unnamed.map(|w| w.name), Some("deploy.yaml".into()));
    }

    #[test]
    fn a_workflow_file_is_named_after_the_workflow() {
        assert_eq!(file_name("Build and test").as_deref(), Some("build-and-test.yml"));
        assert_eq!(file_name("  CI / nightly! ").as_deref(), Some("ci-nightly.yml"));
        assert_eq!(file_name("!!"), None);
    }

    #[test]
    fn a_new_workflow_starts_by_hand_too() {
        let w = manual_workflow("ci.yml", &github_starter("CI", "main"));
        assert_eq!(w.map(|w| w.name), Some("CI".into()));
    }

    #[test]
    fn a_workflow_without_workflow_dispatch_is_left_out() {
        assert_eq!(manual_workflow("ci.yml", "name: CI\non: push\n# workflow_dispatch: later\n"), None);
        assert_eq!(manual_workflow("ci.yml", "name: CI\non: push # not workflow_dispatch\n"), None);
    }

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
