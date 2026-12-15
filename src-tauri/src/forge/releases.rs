//! Releases: the list, release notes drafted from the commits since the previous tag, and
//! creating, publishing and deleting a release.
//!
//! GitHub keeps a new release as a draft until it is published. GitLab has no drafts: a release
//! is public the moment it is created, so the dialog asks before it does that.

use std::io::Read;
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicBool, Ordering};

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

/// Set by Stop while files upload; reset when the next upload starts.
pub static CANCEL: AtomicBool = AtomicBool::new(false);

/// Stop the upload that runs now, if any.
pub fn cancel() {
    CANCEL.store(true, Ordering::Relaxed);
}

/// The name of the checksum file the app can add.
pub const CHECKSUMS: &str = "SHA256SUMS";

/// How far an upload is, sent as `release-upload` events.
#[derive(Serialize, Debug, Clone)]
#[serde(rename_all = "camelCase")]
pub struct UploadProgress {
    /// The file being sent.
    pub file: String,
    /// Its place among the files (from 0), and how many there are.
    pub index: usize,
    pub count: usize,
    /// Bytes of this file sent, and its size.
    pub sent: u64,
    pub total: u64,
}

/// What to attach to a release.
#[derive(Deserialize, Debug)]
#[serde(rename_all = "camelCase")]
pub struct Attach {
    /// The release (GitHub's id).
    pub id: u64,
    /// Files on this computer.
    pub paths: Vec<String>,
    /// Replace files of the same name; otherwise such a name is refused.
    pub replace: bool,
    /// Add a `SHA256SUMS` file listing the files sent.
    pub checksums: bool,
}

/// Attach files from this computer to a draft release, one after the other, reporting each
/// file's progress; [`cancel`] stops it. Files sent before a failure or a stop stay on the
/// release. Answers the release as it is afterwards.
pub fn attach(repo: &Path, a: &Attach, progress: &mut dyn FnMut(UploadProgress)) -> Result<Release, String> {
    CANCEL.store(false, Ordering::Relaxed);
    let (fr, client) = connect(repo)?;
    if fr.kind == Kind::Gitlab {
        return Err("Attaching files to GitLab releases is not built yet.".into());
    }
    let release = github::release(&client, &fr, a.id)?;
    if !release.draft {
        return Err(format!("{} is published; files are attached while it is a draft.", release.name));
    }
    let files: Vec<(PathBuf, String, u64)> = a
        .paths
        .iter()
        .map(|p| {
            let path = PathBuf::from(p);
            let name = path
                .file_name()
                .map(|n| n.to_string_lossy().into_owned())
                .ok_or(format!("{p} is not a file."))?;
            let meta = std::fs::metadata(&path).map_err(|e| format!("{name}: {e}"))?;
            if !meta.is_file() {
                return Err(format!("{name} is not a file."));
            }
            Ok((path, name, meta.len()))
        })
        .collect::<Result<_, String>>()?;
    let mut names: Vec<&str> = files.iter().map(|(_, n, _)| n.as_str()).collect();
    if a.checksums {
        names.push(CHECKSUMS);
    }
    for (i, n) in names.iter().enumerate() {
        if names[..i].contains(n) {
            return Err(format!("Two of the files are called {n}."));
        }
    }
    let taken: Vec<&ReleaseFile> = release.files.iter().filter(|f| names.contains(&f.name.as_str())).collect();
    if !taken.is_empty() && !a.replace {
        let list: Vec<&str> = taken.iter().map(|f| f.name.as_str()).collect();
        return Err(format!("The release already has {}.", list.join(", ")));
    }
    let sums = if a.checksums {
        let mut text = String::new();
        for (path, name, _) in &files {
            text += &format!("{}  {name}\n", sha256_of(path)?);
        }
        Some(text)
    } else {
        None
    };
    let count = names.len();
    let stopped = || CANCEL.load(Ordering::Relaxed);
    let mut send = |index: usize, name: &str, len: u64, body: Box<dyn Read>| -> Result<(), String> {
        if stopped() {
            return Err("Stopped.".into());
        }
        if let Some(old) = taken.iter().find(|f| f.name == name) {
            github::delete_asset(&client, &fr, old.id)?;
        }
        let mut report = |sent: u64| {
            progress(UploadProgress { file: name.to_string(), index, count, sent, total: len });
            !stopped()
        };
        let body = super::http::Counted::new(body, &mut report);
        github::upload_asset(&client, &fr, a.id, name, len, body)
            .map_err(|e| if stopped() { "Stopped.".to_string() } else { e })?;
        progress(UploadProgress { file: name.to_string(), index, count, sent: len, total: len });
        Ok(())
    };
    for (i, (path, name, len)) in files.iter().enumerate() {
        let f = std::fs::File::open(path).map_err(|e| format!("{name}: {e}"))?;
        send(i, name, *len, Box::new(f))?;
    }
    if let Some(text) = sums {
        let bytes = text.into_bytes();
        send(files.len(), CHECKSUMS, bytes.len() as u64, Box::new(std::io::Cursor::new(bytes)))?;
    }
    github::release(&client, &fr, a.id)
}

/// The SHA-256 of a file, as lowercase hex.
pub fn sha256_of(path: &Path) -> Result<String, String> {
    use sha2::{Digest, Sha256};
    let mut f = std::fs::File::open(path).map_err(|e| e.to_string())?;
    let mut hash = Sha256::new();
    let mut buf = vec![0u8; 1 << 16];
    loop {
        let n = f.read(&mut buf).map_err(|e| e.to_string())?;
        if n == 0 {
            break;
        }
        hash.update(&buf[..n]);
    }
    Ok(hash.finalize().iter().map(|b| format!("{b:02x}")).collect())
}

/// Delete one file of a draft release (GitHub).
pub fn delete_file(repo: &Path, id: u64, file: u64) -> Result<Release, String> {
    let (fr, client) = connect(repo)?;
    if fr.kind == Kind::Gitlab {
        return Err("GitLab releases are public; remove their files on GitLab.".into());
    }
    let release = github::release(&client, &fr, id)?;
    if !release.draft {
        return Err(format!("{} is published; remove its files on GitHub if you mean to.", release.name));
    }
    github::delete_asset(&client, &fr, file)?;
    github::release(&client, &fr, id)
}

/// A file picked to attach, with what the dialog shows about it.
#[derive(Serialize, Debug, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct LocalFile {
    pub path: String,
    pub name: String,
    pub size: u64,
    /// Last changed before the tag's commit was made: likely built from something older.
    pub older: bool,
}

/// What the attach dialog warns about: files built from this work tree match the tag only when
/// HEAD is the tag's commit and nothing tracked is changed (untracked build output is fine).
#[derive(Serialize, Debug)]
#[serde(rename_all = "camelCase")]
pub struct AttachCheck {
    pub head_is_tag: bool,
    pub dirty: bool,
    pub files: Vec<LocalFile>,
}

/// Look at files picked for the release of `tag`; files that cannot be read are refused.
pub fn check_files(repo: &Path, tag: &str, paths: &[String]) -> Result<AttachCheck, String> {
    let target = format!("refs/tags/{tag}^{{commit}}");
    let tag_commit = rev(repo, &target).ok_or(format!("There is no tag {tag} here."))?;
    let head_is_tag = rev(repo, "HEAD^{commit}").as_deref() == Some(tag_commit.as_str());
    let dirty = !git::run(repo, &["status", "--porcelain", "--untracked-files=no"])?
        .trim()
        .is_empty();
    let made: u64 = git::run(repo, &["log", "-1", "--format=%ct", &target])?
        .trim()
        .parse()
        .unwrap_or(0);
    let files = paths
        .iter()
        .map(|p| {
            let path = PathBuf::from(p);
            let name = path
                .file_name()
                .map(|n| n.to_string_lossy().into_owned())
                .ok_or(format!("{p} is not a file."))?;
            let meta = std::fs::metadata(&path).map_err(|e| format!("{name}: {e}"))?;
            if !meta.is_file() {
                return Err(format!("{name} is not a file."));
            }
            let changed = meta
                .modified()
                .ok()
                .and_then(|t| t.duration_since(std::time::UNIX_EPOCH).ok())
                .map_or(u64::MAX, |d| d.as_secs());
            Ok(LocalFile { path: p.clone(), name, size: meta.len(), older: changed < made })
        })
        .collect::<Result<_, String>>()?;
    Ok(AttachCheck { head_is_tag, dirty, files })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn checksums_are_hex_sha256() {
        let dir = std::env::temp_dir().join(format!("gm-sha-{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        let f = dir.join("abc.txt");
        std::fs::write(&f, "abc").unwrap();
        assert_eq!(
            sha256_of(&f).unwrap(),
            "ba7816bf8f01cfea414140de5dae2223b00361a396177a9cb410ff61f20015ad"
        );
        std::fs::remove_dir_all(&dir).unwrap();
    }
}
