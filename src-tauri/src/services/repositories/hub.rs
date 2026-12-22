//! The host's side of repositories: profile pictures, new local repositories, cloning, and
//! publishing a local repository to GitHub or GitLab. What differs per host goes through the forge layer (`forge/`).
//!
//! As there, the app never stores a token: GCM keeps it, and the app asks for it with
//! `git credential fill` when it needs one.

use std::fs;
use std::path::{Path, PathBuf};
use std::time::Duration;

use base64::Engine;
use rusqlite::OptionalExtension;
use serde::{Deserialize, Serialize};

use crate::core::repo_ctx::RepoCtx;
use super::cloning;
use crate::services::forge::http::Client;
use crate::services::forge::{self, Host, RemoteRepo, auth};
use crate::core::git;
use crate::services::accounts::sign_in::{host_named, valid_login};
use crate::core::repo_state::{current_branch, now};

// ----- profile pictures -----

/// How long a cached profile picture counts as fresh.
const AVATAR_MAX_AGE: i64 = 7 * 24 * 3600;
/// The largest profile picture downloaded.
const AVATAR_MAX_BYTES: u64 = 1 << 20;

/// The MIME type of PNG, JPEG, GIF or WebP data; None for anything else.
fn image_type(bytes: &[u8]) -> Option<&'static str> {
    match bytes {
        [0x89, b'P', b'N', b'G', ..] => Some("image/png"),
        [0xFF, 0xD8, 0xFF, ..] => Some("image/jpeg"),
        [b'G', b'I', b'F', ..] => Some("image/gif"),
        [
            b'R',
            b'I',
            b'F',
            b'F',
            _,
            _,
            _,
            _,
            b'W',
            b'E',
            b'B',
            b'P',
            ..,
        ] => Some("image/webp"),
        _ => None,
    }
}

/// Image bytes as a `data:` URL; None when they are not an image.
fn data_url(bytes: &[u8]) -> Option<String> {
    let kind = image_type(bytes)?;
    Some(format!(
        "data:{kind};base64,{}",
        base64::engine::general_purpose::STANDARD.encode(bytes)
    ))
}

/// Download a profile picture (at most `AVATAR_MAX_BYTES`), checking that it is an image.
fn fetch_avatar(ctx: &RepoCtx, host: &Host, login: &str) -> Result<Vec<u8>, String> {
    log::debug!("fetching the {} picture of {login}", host.kind.label());
    let url = forge::avatar_url(ctx, host, login).ok_or("no picture")?;
    let resp = ureq::AgentBuilder::new()
        .timeout(Duration::from_secs(10))
        .build()
        .get(&url)
        .set("User-Agent", "git-manager")
        .call()
        .map_err(|e| e.to_string())?;
    let mut bytes = Vec::new();
    std::io::Read::read_to_end(
        &mut std::io::Read::take(resp.into_reader(), AVATAR_MAX_BYTES),
        &mut bytes,
    )
    .map_err(|e| e.to_string())?;
    image_type(&bytes).ok_or("not an image")?;
    Ok(bytes)
}

/// The picture kept for an account, and when it was fetched.
fn kept_avatar(ctx: &RepoCtx, host: &str, login: &str) -> Result<Option<(Vec<u8>, i64)>, String> {
    ctx.cache().read(|c| {
        let sql = "SELECT image, fetched FROM avatar WHERE host = ?1 AND login = ?2";
        Ok(c.query_row(sql, (host, login), |r| Ok((r.get(0)?, r.get(1)?)))
            .optional()?)
    })
}

/// Keep a picture that was fetched at `at` (unix seconds).
fn keep_avatar(ctx: &RepoCtx, host: &str, login: &str, image: &[u8], at: i64) -> Result<(), String> {
    ctx.cache().change(|tx| {
        tx.execute(
            "INSERT OR REPLACE INTO avatar (host, login, image, fetched) VALUES (?1, ?2, ?3, ?4)",
            (host, login, image, at),
        )?;
        Ok(())
    })
}

/// The account's profile picture as a data URL, cached per host and login for a week. A stale
/// copy is used when the forge cannot be reached; None when there is no copy at all.
pub fn avatar(ctx: &RepoCtx, host: &str, login: &str) -> Option<String> {
    let host = host_named(ctx, host).ok()?;
    if !valid_login(login) {
        return None;
    }
    let key = login.to_lowercase();
    let kept = kept_avatar(ctx, &host.name, &key).ok().flatten();
    let fresh = kept
        .as_ref()
        .is_some_and(|(_, at)| (0..AVATAR_MAX_AGE).contains(&(now() - at)));
    if !fresh && let Ok(bytes) = fetch_avatar(ctx, &host, login) {
        if let Err(e) = keep_avatar(ctx, &host.name, &key, &bytes, now()) {
            log::debug!("could not keep the picture of {login}: {e}");
        }
        return data_url(&bytes);
    }
    data_url(&kept?.0)
}

// ----- new repository -----

/// A folder name the file system and GitHub both accept.
fn check_folder_name(name: &str) -> Result<(), String> {
    let n = name.trim();
    if n.is_empty() {
        return Err("Enter a name.".into());
    }
    if n == "."
        || n == ".."
        || n.ends_with('.')
        || n.chars()
            .any(|c| "<>:\"/\\|?*".contains(c) || c.is_control())
    {
        return Err(format!("\"{n}\" cannot be a folder name."));
    }
    Ok(())
}

/// The new folder must not exist yet, or be empty.
/// Make sure the folder a new repository or clone goes in is there, creating it (and the
/// folders above it) when missing, as the folder pickers of other apps do.
pub fn ready_parent(parent: &Path) -> Result<(), String> {
    if parent.as_os_str().is_empty() {
        return Err("Choose the folder it goes in.".into());
    }
    if !parent.is_absolute() {
        return Err(format!(
            "\"{}\" is not a full path. Use Browse to pick the folder.",
            parent.display()
        ));
    }
    if parent.exists() && !parent.is_dir() {
        return Err(format!("{} is a file, not a folder.", parent.display()));
    }
    fs::create_dir_all(parent)
        .map_err(|e| format!("Could not create the folder {}: {e}", parent.display()))
}

fn check_target(target: &Path) -> Result<(), String> {
    if let Ok(mut entries) = fs::read_dir(target) {
        if entries.next().is_some() {
            return Err(format!(
                "{} already exists and is not empty.",
                target.display()
            ));
        }
    } else if target.exists() {
        return Err(format!("{} already exists.", target.display()));
    }
    Ok(())
}

/// The names of GitHub's .gitignore templates.
pub fn gitignore_templates(ctx: &RepoCtx) -> Result<Vec<String>, String> {
    let v = Client::anonymous(&Host::github_com(), ctx).get("/gitignore/templates")?;
    Ok(v.as_array()
        .map(|a| {
            a.iter()
                .filter_map(|t| t.as_str().map(str::to_string))
                .collect()
        })
        .unwrap_or_default())
}

/// The text of one GitHub .gitignore template.
pub fn gitignore_template(ctx: &RepoCtx, name: &str) -> Result<String, String> {
    if !name
        .chars()
        .all(|c| c.is_ascii_alphanumeric() || "+-._".contains(c))
    {
        return Err(format!("\"{name}\" is not a template."));
    }
    let v = Client::anonymous(&Host::github_com(), ctx).get(&format!("/gitignore/templates/{name}"))?;
    v["source"]
        .as_str()
        .map(str::to_string)
        .ok_or_else(|| format!("GitHub has no {name} template."))
}

/// What a new repository is made of.
pub struct NewRepo<'a> {
    /// The folder the repository goes in.
    pub parent: &'a Path,
    /// The repository's folder name.
    pub name: &'a str,
    /// The .gitignore text, if any.
    pub gitignore: Option<&'a str>,
    /// Add a README with the name as title.
    pub readme: bool,
    /// Commit identity: (name, email, login, host of the login), written to the repo's config.
    pub identity: Option<(&'a str, &'a str, &'a str, &'a str)>,
}

/// `git init -b main`, optional .gitignore and README, and a first commit. `anywhere` is any
/// context of the app.
pub fn create_repo(anywhere: &RepoCtx, r: &NewRepo) -> Result<PathBuf, String> {
    check_folder_name(r.name)?;
    ready_parent(r.parent)?;
    let target = r.parent.join(r.name.trim());
    check_target(&target)?;
    let path = target.to_string_lossy().into_owned();
    anywhere.at(r.parent).run(&["init", "-q", "-b", "main", &path])?;
    let ctx = anywhere.at(&target);
    let _lane = ctx.write_lane();
    if let Some((name, email, login, host)) = r.identity {
        ctx.run(&["config", "--local", "user.name", name])?;
        ctx.run(&["config", "--local", "user.email", email])?;
        if !login.is_empty() {
            let host = if host.is_empty() { "github.com" } else { host };
            ctx.run(&["config", "--local", &auth::credential_key(host), login])?;
        }
    }
    if ctx.try_run(&["config", "user.email"]).is_none_or(|e| e.trim().is_empty()) {
        return Err(format!(
            "Created {path}, but there is no commit email for the first commit. Choose a profile."
        ));
    }
    if let Some(text) = r.gitignore {
        fs::write(target.join(".gitignore"), text).map_err(|e| e.to_string())?;
    }
    if r.readme {
        fs::write(target.join("README.md"), format!("# {}\n", r.name.trim()))
            .map_err(|e| e.to_string())?;
    }
    ctx.run(&["add", "-A"])?;
    ctx.run(
        &["commit", "-q", "--allow-empty", "-m", "Initial commit"],
    )?;
    Ok(target)
}

// ----- clone -----

/// The Clone dialog's list, from every signed-in account.
#[derive(Serialize, Debug, Default)]
#[serde(rename_all = "camelCase")]
pub struct RemoteRepoList {
    /// All repositories, most recently pushed first.
    pub repos: Vec<RemoteRepo>,
    /// Accounts whose list could not be loaded, with the reason.
    pub errors: Vec<String>,
}

/// Repositories of each account (`(host, login)`), most recently pushed first. On GitHub that
/// includes the account's organizations; on GitLab every project it is a member of.
pub fn remote_repos(anywhere: &RepoCtx, accounts: &[(String, String)]) -> RemoteRepoList {
    let mut out = RemoteRepoList::default();
    for (host, login) in accounts {
        let listed = host_named(anywhere, host)
            .and_then(|h| Client::for_login(&h, anywhere, login))
            .and_then(|c| forge::repositories(&c, login));
        match listed {
            Ok(list) => {
                for r in list {
                    if !out.repos.iter().any(|x| x.host == r.host && x.full_name.eq_ignore_ascii_case(&r.full_name)) {
                        out.repos.push(r);
                    }
                }
            }
            Err(e) => out.errors.push(format!("{login} ({host}): {e}")),
        }
    }
    out.repos.sort_by(|a, b| b.pushed_at.cmp(&a.pushed_at));
    out
}

/// Folder name for a clone URL: its last path segment without `.git`.
pub fn folder_for(url: &str) -> String {
    let trimmed = url.trim().trim_end_matches('/');
    let last = trimmed.rsplit(['/', ':', '\\']).next().unwrap_or(trimmed);
    last.strip_suffix(".git").unwrap_or(last).to_string()
}

/// One progress line of `git clone --progress`, for the `clone-progress` event.
#[derive(Serialize, Debug, Clone, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct CloneProgress {
    /// e.g. "Receiving objects".
    pub phase: String,
    /// Progress of the phase, 0 to 100.
    pub percent: u8,
    /// Overall progress, 0 to 100, weighting the phases.
    pub overall: u8,
}

/// Reads a `git clone --progress` line such as `Receiving objects:  45% (450/1000), 1.2 MiB`.
pub fn parse_progress(line: &str) -> Option<CloneProgress> {
    let line = line.strip_prefix("remote: ").unwrap_or(line);
    let (phase, rest) = line.split_once(':')?;
    let pct: u8 = rest.trim_start().split('%').next()?.trim().parse().ok()?;
    let (from, span) = match phase {
        "Enumerating objects" => (0, 0),
        "Counting objects" => (0, 5),
        "Compressing objects" => (5, 5),
        "Receiving objects" => (10, 75),
        "Resolving deltas" => (85, 10),
        "Updating files" => (95, 5),
        _ => return None,
    };
    Some(CloneProgress {
        phase: phase.to_string(),
        percent: pct.min(100),
        overall: (from + span * pct.min(100) as u32 / 100) as u8,
    })
}

/// `git clone --progress` into `parent/folder` with the dialog's `options`, signing in as
/// `login` when given (on the URL's host, else github.com). Stopped through
/// [`cloning::cancel`], it removes the half-made folder. `anywhere` is any context of the app.
pub fn clone(
    anywhere: &RepoCtx,
    parent: &Path,
    url: &str,
    folder: &str,
    login: Option<&str>,
    options: &cloning::Options,
    on_progress: &mut dyn FnMut(CloneProgress),
) -> Result<PathBuf, String> {
    let url = url.trim();
    if url.is_empty() {
        return Err("Enter the repository URL.".into());
    }
    if url.starts_with('-') {
        return Err(format!("\"{url}\" is not a URL."));
    }
    let folder = match folder.trim() {
        "" => folder_for(url),
        f => f.to_string(),
    };
    let folder = folder.as_str();
    check_folder_name(folder)?;
    ready_parent(parent)?;
    let target = parent.join(folder);
    check_target(&target)?;
    let existed = target.exists();
    let pin = login.map(|l| credential_pin(url, l));
    let flags = options.args()?;
    let mut args: Vec<&str> = Vec::new();
    if let Some(p) = &pin {
        args.extend(["-c", p]);
    }
    args.extend(["clone", "--progress"]);
    args.extend(flags.iter().map(String::as_str));
    args.extend(["--", url, folder]);
    let mut last = (String::new(), 0);
    let out = cloning::run(&anywhere.at(parent), &args, &mut |p| {
        if (p.phase.as_str(), p.overall) != (last.0.as_str(), last.1) || p.percent == 100 {
            last = (p.phase.clone(), p.overall);
            on_progress(p);
        }
    });
    if let Err(e) = out {
        if e == git::CANCELLED {
            remove_half_made(&target, existed);
        }
        return Err(e);
    }
    Ok(target)
}

/// The `-c credential.<host>.username=<login>` value that signs in to `url`'s host as `login`.
pub fn credential_pin(url: &str, login: &str) -> String {
    let host = forge::parse_url(url).map_or_else(|| "github.com".to_string(), |(h, _)| h);
    format!("{}={login}", auth::credential_key(&host))
}

/// Remove what a stopped clone left in `target`; an empty folder that was there before stays.
/// Retried for a few seconds, since on Windows git's helpers can hold files a moment longer.
fn remove_half_made(target: &Path, existed: bool) {
    for _ in 0..20 {
        let gone = if existed {
            fs::read_dir(target).map_or(true, |entries| {
                entries.flatten().all(|e| {
                    let p = e.path();
                    if p.is_dir() {
                        fs::remove_dir_all(&p).is_ok()
                    } else {
                        fs::remove_file(&p).is_ok()
                    }
                })
            })
        } else {
            fs::remove_dir_all(target).is_ok() || !target.exists()
        };
        if gone {
            return;
        }
        std::thread::sleep(Duration::from_millis(250));
    }
}

// ----- publish -----

/// What the Publish dialog needs to create a repository on GitHub or GitLab.
#[derive(Serialize, Debug)]
#[serde(rename_all = "camelCase")]
pub struct PublishInfo {
    /// What runs on the host.
    pub kind: forge::Kind,
    /// Where the repository can be created: the account first, then its organizations (GitLab:
    /// its groups).
    pub owners: Vec<String>,
    /// Suggested repository name, from the folder.
    pub name: String,
    /// The branch that will be pushed.
    pub branch: String,
    /// The git remote it will be added as.
    pub remote: String,
}

/// A repository name GitHub and GitLab accept, made from a folder name.
pub fn repo_name_for(folder: &str) -> String {
    let mut s: String = folder
        .trim()
        .chars()
        .map(|c| {
            if c.is_ascii_alphanumeric() || "-_.".contains(c) {
                c
            } else {
                '-'
            }
        })
        .collect();
    while s.contains("--") {
        s = s.replace("--", "-");
    }
    s.trim_matches('-').to_string()
}

/// The remote name for publishing to `host`: `origin`, or `github` or `gitlab` when that is taken.
fn remote_name(ctx: &RepoCtx, host: &Host) -> String {
    let remotes = ctx.try_run(&["remote"]).unwrap_or_default();
    let taken = |n: &str| remotes.lines().any(|l| l.trim() == n);
    match host.kind {
        _ if !taken("origin") => "origin",
        forge::Kind::Github => "github",
        forge::Kind::Gitlab => "gitlab",
    }
    .to_string()
}

/// What publishing the repository to `host` as `login` would do; refuses a repository that
/// already has a remote there or has no commit yet.
pub fn publish_info(ctx: &RepoCtx, host: &str, login: &str) -> Result<PublishInfo, String> {
    let host = host_named(ctx, host)?;
    if forge::repo_of(ctx).is_some() {
        return Err("This repository already has a GitHub or GitLab remote.".into());
    }
    let branch = current_branch(ctx)?;
    if ctx.rev("HEAD").is_none() {
        return Err("Make a first commit before publishing.".into());
    }
    let client = Client::for_login(&host, ctx, login)?;
    let mut owners = vec![login.to_string()];
    // Listing them may need a scope the token lacks; then only the account is offered.
    owners.extend(forge::owners_besides(&client).unwrap_or_default());
    let folder = ctx.path()
        .file_name()
        .map(|n| n.to_string_lossy().into_owned())
        .unwrap_or_default();
    Ok(PublishInfo {
        kind: host.kind,
        owners,
        name: repo_name_for(&folder),
        branch,
        remote: remote_name(ctx, &host),
    })
}

/// The result of publishing.
#[derive(Serialize, Debug)]
#[serde(rename_all = "camelCase")]
pub struct Published {
    /// What happened, for the notice bar.
    pub message: String,
    /// The new repository's page.
    pub url: String,
}

/// The answers of the Publish dialog.
#[derive(Deserialize, Debug)]
#[serde(rename_all = "camelCase")]
pub struct Publish {
    /// Where to: github.com (also when empty), gitlab.com or a host from Settings.
    pub host: String,
    /// The account to publish with.
    pub login: String,
    /// Who owns the repository: the account, or one of its organizations or groups.
    pub owner: String,
    /// Its name.
    pub name: String,
    /// Its description; may be empty.
    pub description: String,
    /// Only people who are invited see it.
    pub private: bool,
}

/// Creates the repository on its host, adds it as a remote and pushes the current branch.
pub fn publish(ctx: &RepoCtx, p: &Publish) -> Result<Published, String> {
    let host = host_named(ctx, &p.host)?;
    let (owner, name) = (&p.owner, p.name.trim());
    if name.is_empty() || repo_name_for(name) != name {
        return Err(format!(
            "\"{name}\" is not a repository name {} accepts. Use letters, digits, '-', '_' and '.'.",
            host.kind.label()
        ));
    }
    let branch = current_branch(ctx)?;
    ctx.rev("HEAD").ok_or("Make a first commit before publishing.")?;
    if forge::repo_of(ctx).is_some() {
        return Err("This repository already has a GitHub or GitLab remote.".into());
    }
    let client = Client::for_login(&host, ctx, &p.login)?;
    let new = forge::NewRepository {
        login: &p.login,
        owner,
        name,
        description: p.description.trim(),
        private: p.private,
    };
    let created = forge::create_repository(&client, &new)?;
    connect_and_push(ctx, &host, &p.login, &created.clone_url, &branch)?;
    Ok(Published {
        message: format!(
            "Published {owner}/{name} as a {} repository and pushed {branch}.",
            if p.private { "private" } else { "public" }
        ),
        url: created.web_url,
    })
}

/// Adds `url` as a remote, pins the host's account for this repo, and pushes the branch with
/// upstream. Split out so it can be tested against a local bare repository.
pub fn connect_and_push(
    ctx: &RepoCtx,
    host: &Host,
    login: &str,
    url: &str,
    branch: &str,
) -> Result<(), String> {
    let remote = {
        let _lane = ctx.write_lane();
        let remote = remote_name(ctx, host);
        ctx.run(&["remote", "add", &remote, url])?;
        ctx.run(&["config", "--local", &auth::credential_key(&host.name), login])?;
        remote
    };
    let spec = format!("refs/heads/{branch}:refs/heads/{branch}");
    ctx.run_env(&["push", "--set-upstream", &remote, &spec], &[])
        .map_err(|e| format!("The repository was created, but the push failed: {e}"))?;
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn clone_progress_and_names() {
        let p =
            parse_progress("Receiving objects:  40% (400/1000), 1.20 MiB | 2.00 MiB/s").unwrap();
        assert_eq!(
            (p.phase.as_str(), p.percent, p.overall),
            ("Receiving objects", 40, 40)
        );
        assert_eq!(
            parse_progress("remote: Counting objects: 100% (5/5), done.")
                .unwrap()
                .overall,
            5
        );
        assert_eq!(
            parse_progress("Resolving deltas: 100% (3/3), done.")
                .unwrap()
                .overall,
            95
        );
        assert!(parse_progress("Cloning into 'demo'...").is_none());
        assert_eq!(folder_for("https://github.com/lea/card.git"), "card");
        assert_eq!(folder_for("git@github.com:lea/card.git/"), "card");
        assert_eq!(repo_name_for("My Project (old)"), "My-Project-old");
        assert!(check_folder_name("a:b").is_err());
        assert!(check_folder_name("..").is_err());
        assert!(valid_login("lea-p") && valid_login("lea.p_x") && !valid_login("-x") && !valid_login("a/b"));
    }

    #[test]
    fn avatars_come_from_the_cache_when_fresh() {
        let png = [0x89, b'P', b'N', b'G', 0, 0, 0, 0];
        let anywhere = RepoCtx::open(std::env::temp_dir());
        keep_avatar(&anywhere, "github.com", "octo", &png, now() - 60).unwrap();
        let url = avatar(&anywhere, "", "Octo").unwrap();
        assert!(url.starts_with("data:image/png;base64,"), "{url}");
        assert!(avatar(&anywhere, "github.com", "../x").is_none());
        assert!(avatar(&anywhere, "unknown.example.org", "octo").is_none());
    }
}
