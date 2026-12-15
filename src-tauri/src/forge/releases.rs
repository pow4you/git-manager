//! Releases: the list, release notes drafted from the commits since the previous tag, and
//! creating, publishing and deleting a release.
//!
//! GitHub keeps a new release as a draft until it is published. GitLab has no drafts: a release
//! is public the moment it is created, so the dialog asks before it does that.

use std::path::Path;

use serde::{Deserialize, Serialize};

use super::{Kind, NO_FORGE, bullet_list, connect, github, gitlab, repo_of};
use crate::git;
use crate::reshape::rev;

/// One release.
#[derive(Serialize, Deserialize, Debug, Clone, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct Release {
    /// The forge's id (GitHub); 0 on GitLab, where the tag names the release.
    pub id: u64,
    /// The tag it is made from.
    pub tag: String,
    /// Its title; the tag when it has none.
    pub name: String,
    /// Not published yet (GitHub only).
    pub draft: bool,
    /// Marked as a pre-release (GitHub only).
    pub prerelease: bool,
    /// When it was published, or made for a draft (ISO 8601).
    pub date: String,
    /// Its page.
    pub url: String,
    /// The files handed out with it (GitHub assets, GitLab asset links), without the source
    /// archives the forge adds itself. Missing in caches written before M35.
    #[serde(default)]
    pub files: Vec<ReleaseFile>,
}

/// One file of a release.
#[derive(Serialize, Deserialize, Debug, Clone, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct ReleaseFile {
    /// The forge's id: the asset (GitHub) or the link (GitLab).
    pub id: u64,
    /// Its file name.
    pub name: String,
    /// Bytes (GitHub only; a GitLab link does not say).
    pub size: Option<u64>,
    /// How often it was downloaded (GitHub only).
    pub downloads: Option<u64>,
    /// Where it is downloaded from.
    pub url: String,
}

/// Releases shown.
const SHOWN: usize = 20;

/// The repository's releases, newest first.
pub(crate) fn load(client: &super::http::Client, fr: &super::ForgeRepo) -> Result<Vec<Release>, String> {
    match fr.kind {
        Kind::Github => github::releases(client, fr, SHOWN),
        Kind::Gitlab => gitlab::releases(client, fr, SHOWN),
    }
}

/// What the New release dialog starts from.
#[derive(Serialize, Debug)]
#[serde(rename_all = "camelCase")]
pub struct ReleaseDraft {
    /// The tag before this one, if any; the notes list the commits since it.
    pub previous: Option<String>,
    /// Notes drafted from those commits.
    pub notes: String,
    /// How many commits that is.
    pub commits: usize,
    /// The forge remote has the tag; when not, it is pushed first.
    pub on_remote: bool,
    /// The forge remote's name.
    pub remote: String,
    /// GitHub keeps new releases as drafts; GitLab publishes them right away.
    pub drafts: bool,
}

/// The most commits listed in drafted notes.
const MAX_NOTES: usize = 200;

/// Draft notes for a release of `tag`: the commits since the tag before it, as a list.
pub fn draft(repo: &Path, tag: &str) -> Result<ReleaseDraft, String> {
    let fr = repo_of(repo).ok_or(NO_FORGE)?;
    let target = format!("refs/tags/{tag}");
    rev(repo, &format!("{target}^{{commit}}")).ok_or(format!("There is no tag {tag} here."))?;
    let previous = git::try_run(
        repo,
        &["describe", "--tags", "--abbrev=0", &format!("{target}^{{commit}}^")],
    )
    .map(|s| s.trim().to_string())
    .filter(|s| !s.is_empty());
    let range = match &previous {
        Some(p) => format!("refs/tags/{p}..{target}"),
        None => target.clone(),
    };
    let log = git::run(repo, &["log", "--no-merges", "--format=%s", &range])?;
    let subjects: Vec<&str> = log.lines().filter(|l| !l.trim().is_empty()).collect();
    let mut notes = match &previous {
        Some(p) => format!("Changes since {p}:\n\n"),
        None => String::new(),
    };
    notes += &bullet_list(&subjects[..subjects.len().min(MAX_NOTES)]);
    if subjects.len() > MAX_NOTES {
        notes += &format!("\n- and {} more", subjects.len() - MAX_NOTES);
    }
    Ok(ReleaseDraft {
        previous,
        notes,
        commits: subjects.len(),
        on_remote: tag_on_remote(repo, &fr.remote, tag)?,
        remote: fr.remote,
        drafts: fr.kind == Kind::Github,
    })
}

/// The remote has the tag (asks it with `git ls-remote`).
fn tag_on_remote(repo: &Path, remote: &str, tag: &str) -> Result<bool, String> {
    let out = git::run_env(
        repo,
        &["ls-remote", "--tags", remote, &format!("refs/tags/{tag}")],
        &[],
    )?;
    Ok(!out.trim().is_empty())
}

/// What a new release is made of.
#[derive(Deserialize, Debug)]
#[serde(rename_all = "camelCase")]
pub struct NewRelease {
    /// The tag.
    pub tag: String,
    /// Its title.
    pub name: String,
    /// The notes (Markdown).
    pub notes: String,
    /// Mark it as a pre-release (GitHub).
    pub prerelease: bool,
    /// Publish now; otherwise it is saved as a draft (GitHub). GitLab always publishes.
    pub publish: bool,
}

/// Create a release from a tag, pushing the tag first when the remote does not have it.
pub fn create(repo: &Path, new: &NewRelease) -> Result<Release, String> {
    let (fr, client) = connect(repo)?;
    if fr.kind == Kind::Gitlab && !new.publish {
        return Err("GitLab has no draft releases: a release is public once it is made.".into());
    }
    rev(repo, &format!("refs/tags/{}", new.tag)).ok_or(format!("There is no tag {} here.", new.tag))?;
    if !tag_on_remote(repo, &fr.remote, &new.tag)? {
        git::run_env(
            repo,
            &["push", &fr.remote, &format!("refs/tags/{0}:refs/tags/{0}", new.tag)],
            &[],
        )?;
    }
    let name = if new.name.trim().is_empty() {
        new.tag.as_str()
    } else {
        new.name.trim()
    };
    match fr.kind {
        Kind::Github => github::create_release(&client, &fr, new, name),
        Kind::Gitlab => gitlab::create_release(&client, &fr, new, name),
    }
}

/// Publish a draft release (GitHub).
pub fn publish(repo: &Path, id: u64) -> Result<Release, String> {
    let (fr, client) = connect(repo)?;
    match fr.kind {
        Kind::Github => github::publish_release(&client, &fr, id),
        Kind::Gitlab => Err("GitLab releases are published when they are made.".into()),
    }
}

/// Delete a draft release (GitHub). Published releases are left to the forge's page.
pub fn delete_draft(repo: &Path, id: u64) -> Result<(), String> {
    let (fr, client) = connect(repo)?;
    match fr.kind {
        Kind::Github => github::delete_draft(&client, &fr, id),
        Kind::Gitlab => Err("GitLab has no draft releases.".into()),
    }
}
