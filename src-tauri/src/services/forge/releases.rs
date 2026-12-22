//! Releases: the list, release notes drafted from the commits since the previous tag, and
//! creating, publishing, editing and deleting a release.
//!
//! GitHub keeps a new release as a draft until it is published. GitLab has no drafts: a release
//! is public the moment it is created, so the dialog asks before it does that.

use std::io::Read;
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicBool, Ordering};

use serde::{Deserialize, Serialize};

use crate::core::repo_ctx::RepoCtx;
use super::{Kind, NO_FORGE, bullet_list, connect, github, gitlab, repo_of, subjects_in};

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
    /// The workflow runs or pipelines its tag started, newest first; read for drafts and the
    /// newest release only (see [`WITH_RUNS`]).
    #[serde(default)]
    pub runs: Vec<super::pipelines::Pipeline>,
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
    let mut list = match fr.kind {
        Kind::Github => github::releases(client, fr, SHOWN)?,
        Kind::Gitlab => gitlab::releases(client, fr, SHOWN)?,
    };
    for i in with_runs(&list) {
        let r = &mut list[i];
        // Actions or CI may be off: a release then simply shows no runs.
        r.runs = match fr.kind {
            Kind::Github => github::runs(client, fr, &r.tag, RUNS_PER_TAG),
            Kind::Gitlab => gitlab::pipelines(client, fr, &r.tag, RUNS_PER_TAG),
        }
        .unwrap_or_default();
    }
    Ok(list)
}

/// The most releases whose runs are read, each one more request (ETags make repeats free).
pub const WITH_RUNS: usize = 3;
/// Runs read per tag.
const RUNS_PER_TAG: usize = 5;

/// The releases a build matters for: drafts (their files may still be coming) and the newest
/// release, at most [`WITH_RUNS`], as indexes into `list` (newest first).
pub fn with_runs(list: &[Release]) -> Vec<usize> {
    let mut out: Vec<usize> = (0..list.len()).filter(|&i| list[i].draft).collect();
    if let Some(i) = list.iter().position(|r| !r.draft)
        && !out.contains(&i)
    {
        out.push(i);
    }
    out.sort_unstable();
    out.truncate(WITH_RUNS);
    out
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

/// Draft notes for a release of `tag`: the commits since the tag before it, newest first.
pub fn draft(ctx: &RepoCtx, tag: &str) -> Result<ReleaseDraft, String> {
    let fr = repo_of(ctx).ok_or(NO_FORGE)?;
    let target = format!("refs/tags/{tag}");
    ctx.rev(&format!("{target}^{{commit}}")).ok_or(format!("There is no tag {tag} here."))?;
    let previous = ctx.try_run(
        &["describe", "--tags", "--abbrev=0", &format!("{target}^{{commit}}^")],
    )
    .map(|s| s.trim().to_string())
    .filter(|s| !s.is_empty());
    let range = match &previous {
        Some(p) => format!("refs/tags/{p}..{target}"),
        None => target.clone(),
    };
    let subjects = subjects_in(ctx, &range)?;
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
        on_remote: tag_on_remote(ctx, &fr.remote, tag)?,
        remote: fr.remote,
        drafts: fr.kind == Kind::Github,
    })
}

/// The remote has the tag (asks it with `git ls-remote`).
fn tag_on_remote(ctx: &RepoCtx, remote: &str, tag: &str) -> Result<bool, String> {
    let out = ctx.run_env(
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
    /// Files from this computer to put on it. GitLab: sent to the package registry before the
    /// release is made, which then links them. GitHub: ignored here; they are attached to the
    /// saved draft with [`attach`].
    #[serde(default)]
    pub files: Vec<String>,
    /// With `files`, add a `SHA256SUMS` file listing them.
    #[serde(default)]
    pub checksums: bool,
}

/// Create a release from a tag, pushing the tag first when the remote does not have it. On
/// GitLab its files are uploaded first, reporting progress, so it is never public without them.
pub fn create(ctx: &RepoCtx, new: &NewRelease, progress: &mut dyn FnMut(UploadProgress)) -> Result<Release, String> {
    let stop = ctx.shared::<StopUpload>();
    stop.0.store(false, Ordering::Relaxed);
    let (fr, client) = connect(ctx)?;
    if fr.kind == Kind::Gitlab && !new.publish {
        return Err("GitLab has no draft releases: a release is public once it is made.".into());
    }
    let commit = ctx.rev(&format!("refs/tags/{}^{{commit}}", new.tag))
        .ok_or(format!("There is no tag {} here.", new.tag))?;
    let push = || {
        ctx.run_env(
            &["push", &fr.remote, &format!("refs/tags/{0}:refs/tags/{0}", new.tag)],
            &[],
        )
    };
    let name = if new.name.trim().is_empty() {
        new.tag.as_str()
    } else {
        new.name.trim()
    };
    let on_remote = tag_on_remote(ctx, &fr.remote, &new.tag)?;
    // A GitHub draft of a tag that is only here is saved first and the tag pushed after, so a
    // release workflow the push starts finds the draft instead of making its own release. The
    // draft names the tag's commit, in case GitHub ever makes the tag itself.
    if fr.kind == Kind::Github && !new.publish && !on_remote {
        let r = github::create_release(&client, &fr, new, name, Some(&commit))?;
        push().map_err(|e| {
            format!("Saved the draft {}, but pushing the tag {} failed: {e}", r.name, new.tag)
        })?;
        return Ok(r);
    }
    if !on_remote {
        push()?;
    }
    match fr.kind {
        Kind::Github => github::create_release(&client, &fr, new, name, None),
        Kind::Gitlab => {
            let out = Outgoing::new(&new.files, new.checksums && !new.files.is_empty())?;
            let package = gitlab::package_part(&fr.name);
            let version = gitlab::package_part(&new.tag);
            let mut links = Vec::new();
            out.send(&stop, progress, |file, len, body| {
                let stored = gitlab::package_part(file);
                let url = gitlab::upload_package(&client, &fr, &package, &version, &stored, len, body)?;
                links.push(gitlab::AssetLink { name: file.to_string(), url, path: format!("/{stored}") });
                Ok(())
            })?;
            gitlab::create_release(&client, &fr, new, name, &links)
        }
    }
}

/// A release's title and notes, read from the forge when they are about to be edited.
#[derive(Serialize, Debug, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct ReleaseText {
    /// Its title; the tag when it has none.
    pub name: String,
    /// The notes (Markdown).
    pub notes: String,
    /// Marked as a pre-release (GitHub only).
    pub prerelease: bool,
}

impl ReleaseText {
    /// The text of a release whose notes are `notes`. GitHub's site saves them with CRLF.
    pub(super) fn new(r: Release, notes: Option<&str>) -> Self {
        ReleaseText {
            name: r.name,
            notes: notes.unwrap_or("").replace("\r\n", "\n"),
            prerelease: r.prerelease,
        }
    }
}

/// A release's new title and notes.
#[derive(Deserialize, Debug)]
#[serde(rename_all = "camelCase")]
pub struct EditRelease {
    /// The release (GitHub's id; 0 on GitLab).
    pub id: u64,
    /// Its tag.
    pub tag: String,
    /// The title; empty gives it the tag's name.
    pub name: String,
    /// The notes (Markdown).
    pub notes: String,
    /// Mark it as a pre-release (GitHub).
    pub prerelease: bool,
}

/// The title and notes a release has on the forge now.
pub fn text(ctx: &RepoCtx, id: u64, tag: &str) -> Result<ReleaseText, String> {
    let (fr, client) = connect(ctx)?;
    match fr.kind {
        Kind::Github => github::release_text(&client, &fr, id),
        Kind::Gitlab => gitlab::release_text(&client, &fr, tag),
    }
}

/// Change the title and notes of a release, a draft or a published one.
pub fn edit(ctx: &RepoCtx, e: &EditRelease) -> Result<Release, String> {
    let (fr, client) = connect(ctx)?;
    let name = match e.name.trim() {
        "" => e.tag.as_str(),
        name => name,
    };
    match fr.kind {
        Kind::Github => github::edit_release(&client, &fr, e, name),
        Kind::Gitlab => gitlab::edit_release(&client, &fr, e, name),
    }
}

/// Publish a draft release (GitHub).
pub fn publish(ctx: &RepoCtx, id: u64) -> Result<Release, String> {
    let (fr, client) = connect(ctx)?;
    match fr.kind {
        Kind::Github => github::publish_release(&client, &fr, id),
        Kind::Gitlab => Err("GitLab releases are published when they are made.".into()),
    }
}

/// Delete a draft release (GitHub). Published releases are left to the forge's page.
pub fn delete_draft(ctx: &RepoCtx, id: u64) -> Result<(), String> {
    let (fr, client) = connect(ctx)?;
    match fr.kind {
        Kind::Github => github::delete_draft(&client, &fr, id),
        Kind::Gitlab => Err("GitLab has no draft releases.".into()),
    }
}

/// Set by Stop while files upload; reset when the next upload starts.
#[derive(Default)]
struct StopUpload(AtomicBool);

/// Stop the upload that runs now, if any.
pub fn cancel(ctx: &RepoCtx) {
    ctx.shared::<StopUpload>().0.store(true, Ordering::Relaxed);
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

/// Files going to a release: those picked on this computer, then the checksum file when asked.
struct Outgoing {
    /// Path, name and size of each picked file.
    files: Vec<(PathBuf, String, u64)>,
    /// The `SHA256SUMS` text, when asked for.
    sums: Option<Vec<u8>>,
}

impl Outgoing {
    /// Read the picked files' names and sizes, refusing what is not a file or a name used
    /// twice, and write the checksum text.
    fn new(paths: &[String], checksums: bool) -> Result<Outgoing, String> {
        let files: Vec<(PathBuf, String, u64)> = paths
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
        let sums = if checksums {
            let mut text = String::new();
            for (path, name, _) in &files {
                text += &format!("{}  {name}\n", sha256_of(path)?);
            }
            Some(text.into_bytes())
        } else {
            None
        };
        let out = Outgoing { files, sums };
        let names = out.names();
        for (i, n) in names.iter().enumerate() {
            if names[..i].contains(n) {
                return Err(format!("Two of the files are called {n}."));
            }
        }
        Ok(out)
    }

    /// The names the release gets, the checksum file last.
    fn names(&self) -> Vec<&str> {
        let mut names: Vec<&str> = self.files.iter().map(|(_, n, _)| n.as_str()).collect();
        if self.sums.is_some() {
            names.push(CHECKSUMS);
        }
        names
    }

    /// Send each file with `upload(name, size, body)`, one after the other, reporting progress;
    /// [`cancel`] stops it between files and during one.
    fn send(
        &self,
        stop: &StopUpload,
        progress: &mut dyn FnMut(UploadProgress),
        mut upload: impl FnMut(&str, u64, Box<dyn Read + '_>) -> Result<(), String>,
    ) -> Result<(), String> {
        let count = self.names().len();
        let stopped = || stop.0.load(Ordering::Relaxed);
        let mut bodies: Vec<(&str, u64, Box<dyn Read>)> = Vec::new();
        for (path, name, len) in &self.files {
            let f = std::fs::File::open(path).map_err(|e| format!("{name}: {e}"))?;
            bodies.push((name, *len, Box::new(f)));
        }
        if let Some(text) = &self.sums {
            bodies.push((CHECKSUMS, text.len() as u64, Box::new(std::io::Cursor::new(text.clone()))));
        }
        for (index, (name, len, body)) in bodies.into_iter().enumerate() {
            if stopped() {
                return Err("Stopped.".into());
            }
            let mut report = |sent: u64| {
                progress(UploadProgress { file: name.to_string(), index, count, sent, total: len });
                !stopped()
            };
            let body = super::http::Counted::new(body, &mut report);
            upload(name, len, Box::new(body)).map_err(|e| if stopped() { "Stopped.".to_string() } else { e })?;
            progress(UploadProgress { file: name.to_string(), index, count, sent: len, total: len });
        }
        Ok(())
    }
}

/// Attach files from this computer to a draft release (GitHub), one after the other, reporting
/// each file's progress; [`cancel`] stops it. Files sent before a failure or a stop stay on the
/// release. Answers the release as it is afterwards.
pub fn attach(ctx: &RepoCtx, a: &Attach, progress: &mut dyn FnMut(UploadProgress)) -> Result<Release, String> {
    let stop = ctx.shared::<StopUpload>();
    stop.0.store(false, Ordering::Relaxed);
    let (fr, client) = connect(ctx)?;
    if fr.kind == Kind::Gitlab {
        return Err("GitLab releases are public once made; their files are picked in New release.".into());
    }
    let release = github::release(&client, &fr, a.id)?;
    if !release.draft {
        return Err(format!("{} is published; files are attached while it is a draft.", release.name));
    }
    let out = Outgoing::new(&a.paths, a.checksums)?;
    let names = out.names();
    let taken: Vec<&ReleaseFile> = release.files.iter().filter(|f| names.contains(&f.name.as_str())).collect();
    if !taken.is_empty() && !a.replace {
        let list: Vec<&str> = taken.iter().map(|f| f.name.as_str()).collect();
        return Err(format!("The release already has {}.", list.join(", ")));
    }
    out.send(&stop, progress, |name, len, body| {
        if let Some(old) = taken.iter().find(|f| f.name == name) {
            github::delete_asset(&client, &fr, old.id)?;
        }
        github::upload_asset(&client, &fr, a.id, name, len, body).map(|_| ())
    })?;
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
pub fn delete_file(ctx: &RepoCtx, id: u64, file: u64) -> Result<Release, String> {
    let (fr, client) = connect(ctx)?;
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
pub fn check_files(ctx: &RepoCtx, tag: &str, paths: &[String]) -> Result<AttachCheck, String> {
    let target = format!("refs/tags/{tag}^{{commit}}");
    let tag_commit = ctx.rev(&target).ok_or(format!("There is no tag {tag} here."))?;
    let head_is_tag = ctx.rev("HEAD^{commit}").as_deref() == Some(tag_commit.as_str());
    let dirty = !ctx.run(&["status", "--porcelain", "--untracked-files=no"])?
        .trim()
        .is_empty();
    let made: u64 = ctx.run(&["log", "-1", "--format=%ct", &target])?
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

    fn release(tag: &str, draft: bool) -> Release {
        Release {
            id: 1,
            tag: tag.into(),
            name: tag.into(),
            draft,
            prerelease: false,
            date: String::new(),
            url: String::new(),
            files: vec![],
            runs: vec![],
        }
    }

    #[test]
    fn runs_are_read_for_drafts_and_the_newest_release() {
        let list = [release("v5", true), release("v4", false), release("v3", false)];
        assert_eq!(with_runs(&list), [0, 1]);
        let drafts: Vec<Release> = (0..5).map(|i| release(&format!("d{i}"), true)).collect();
        assert_eq!(with_runs(&drafts), [0, 1, 2]);
        assert!(with_runs(&[]).is_empty());
    }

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
