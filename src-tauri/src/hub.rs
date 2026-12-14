//! GitHub accounts and repositories: adding an account through Git Credential Manager, profile
//! pictures, new local repositories, cloning, and publishing a local repository to GitHub.
//!
//! As in `github.rs`, the app never stores a token: GCM keeps it, and the app asks for it with
//! `git credential fill` when it needs one.

use std::fs;
use std::path::{Path, PathBuf};
use std::time::{Duration, SystemTime};

use base64::Engine;
use serde::Serialize;
use serde_json::Value;

use crate::git;
use crate::github::{self, Client};
use crate::profiles::CREDENTIAL_KEY;
use crate::reshape::{current_branch, rev};

/// Whether a GitHub login is well formed (it ends up in URLs and git config).
fn valid_login(login: &str) -> bool {
    !login.is_empty()
        && login.len() <= 39
        && !login.starts_with('-')
        && login.chars().all(|c| c.is_ascii_alphanumeric() || c == '-')
}

// ----- accounts -----

/// What GitHub says about a newly signed-in account; the frontend turns it into a profile.
#[derive(Serialize, Debug)]
#[serde(rename_all = "camelCase")]
pub struct NewAccount {
    /// The GitHub login.
    pub login: String,
    /// Display name; the login when the account has none.
    pub name: String,
    /// The account's `noreply` address, suggested as the commit email.
    pub noreply: String,
    /// Verified addresses, when the token may read them.
    pub emails: Vec<String>,
}

/// The `noreply` commit email GitHub gives an account.
pub fn noreply_email(id: u64, login: &str) -> String {
    format!("{id}+{login}@users.noreply.github.com")
}

/// Fields of a `git credential fill` answer.
fn credential_field<'a>(out: &'a str, key: &str) -> Option<&'a str> {
    out.lines()
        .find_map(|l| l.strip_prefix(key)?.strip_prefix('='))
        .filter(|v| !v.is_empty())
}

/// An account from GitHub's `/user` and `/user/emails` answers.
pub fn account_from(user: &Value, emails: &Value) -> NewAccount {
    let login = user["login"].as_str().unwrap_or_default().to_string();
    let id = user["id"].as_u64().unwrap_or(0);
    let mut list: Vec<String> = emails
        .as_array()
        .map(|a| {
            a.iter()
                .filter(|e| e["verified"].as_bool().unwrap_or(false))
                .filter_map(|e| e["email"].as_str().map(str::to_string))
                .collect()
        })
        .unwrap_or_default();
    let noreply = list
        .iter()
        .find(|e| e.ends_with("@users.noreply.github.com"))
        .cloned()
        .unwrap_or_else(|| noreply_email(id, &login));
    list.retain(|e| *e != noreply);
    NewAccount {
        name: user["name"]
            .as_str()
            .filter(|n| !n.trim().is_empty())
            .unwrap_or(&login)
            .to_string(),
        login,
        noreply,
        emails: list,
    }
}

/// Signs in to a GitHub account through GCM. With a login, GCM signs in to that account (or
/// returns its stored token); without one, GCM shows its own account picker or sign-in.
pub fn add_account(login_hint: &str) -> Result<NewAccount, String> {
    let hint = login_hint.trim();
    if !hint.is_empty() && !valid_login(hint) {
        return Err(format!("\"{hint}\" is not a GitHub login."));
    }
    let dir = std::env::temp_dir();
    let mut request = String::from("protocol=https\nhost=github.com\n");
    if !hint.is_empty() {
        request.push_str(&format!("username={hint}\n"));
    }
    request.push('\n');
    let out = git::run_with_input(&dir, &["credential", "fill"], request.as_bytes())
        .map_err(|e| format!("The sign-in did not finish: {e}"))?;
    let token = credential_field(&out, "password")
        .ok_or("Git Credential Manager returned no token. Is it installed?")?
        .to_string();
    let named = credential_field(&out, "username")
        .unwrap_or(hint)
        .to_string();
    // Ask GitHub who the token belongs to; the sign-in window may have used another account.
    let client = Client::with_token(&dir, &named, Some(token.clone()));
    let user = client.get("/user")?;
    let login = user["login"]
        .as_str()
        .ok_or("GitHub did not say which account this is.")?
        .to_string();
    let client = Client::with_token(&dir, &login, Some(token.clone()));
    github::remember(&login, &token);
    // The default GCM token may not read email addresses; the noreply address needs only the id.
    let emails = client.get("/user/emails").unwrap_or(Value::Null);
    Ok(account_from(&user, &emails))
}

// ----- profile pictures -----

/// How long a cached profile picture counts as fresh.
const AVATAR_MAX_AGE: Duration = Duration::from_secs(7 * 24 * 3600);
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
fn fetch_avatar(login: &str) -> Result<Vec<u8>, String> {
    log::debug!("fetching the GitHub picture of {login}");
    let base = std::env::var("GIT_MANAGER_AVATAR_BASE")
        .unwrap_or_else(|_| "https://avatars.githubusercontent.com".into());
    let resp = ureq::AgentBuilder::new()
        .timeout(Duration::from_secs(10))
        .build()
        .get(&format!("{base}/{login}?s=96"))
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

/// The account's profile picture as a data URL, cached on disk per login for a week. A stale
/// copy is used when GitHub cannot be reached; None when there is no copy at all.
pub fn avatar(cache_dir: &Path, login: &str) -> Option<String> {
    if !valid_login(login) {
        return None;
    }
    let path = cache_dir
        .join("avatars")
        .join(format!("{}.img", login.to_lowercase()));
    let fresh = fs::metadata(&path)
        .and_then(|m| m.modified())
        .ok()
        .and_then(|t| SystemTime::now().duration_since(t).ok())
        .is_some_and(|age| age < AVATAR_MAX_AGE);
    if !fresh && let Ok(bytes) = fetch_avatar(login) {
        let _ = fs::create_dir_all(path.parent()?);
        let _ = fs::write(&path, &bytes);
        return data_url(&bytes);
    }
    data_url(&fs::read(&path).ok()?)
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
pub fn gitignore_templates() -> Result<Vec<String>, String> {
    let v = Client::anonymous().get("/gitignore/templates")?;
    Ok(v.as_array()
        .map(|a| {
            a.iter()
                .filter_map(|t| t.as_str().map(str::to_string))
                .collect()
        })
        .unwrap_or_default())
}

/// The text of one GitHub .gitignore template.
pub fn gitignore_template(name: &str) -> Result<String, String> {
    if !name
        .chars()
        .all(|c| c.is_ascii_alphanumeric() || "+-._".contains(c))
    {
        return Err(format!("\"{name}\" is not a template."));
    }
    let v = Client::anonymous().get(&format!("/gitignore/templates/{name}"))?;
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
    /// Commit identity: (name, email, GitHub login), written to the repo's config.
    pub identity: Option<(&'a str, &'a str, &'a str)>,
}

/// `git init -b main`, optional .gitignore and README, and a first commit.
pub fn create_repo(r: &NewRepo) -> Result<PathBuf, String> {
    check_folder_name(r.name)?;
    if !r.parent.is_dir() {
        return Err(format!("{} is not a folder.", r.parent.display()));
    }
    let target = r.parent.join(r.name.trim());
    check_target(&target)?;
    let path = target.to_string_lossy().into_owned();
    git::run(r.parent, &["init", "-q", "-b", "main", &path])?;
    if let Some((name, email, login)) = r.identity {
        git::run(&target, &["config", "--local", "user.name", name])?;
        git::run(&target, &["config", "--local", "user.email", email])?;
        if !login.is_empty() {
            git::run(&target, &["config", "--local", CREDENTIAL_KEY, login])?;
        }
    }
    if git::try_run(&target, &["config", "user.email"]).is_none_or(|e| e.trim().is_empty()) {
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
    git::run(&target, &["add", "-A"])?;
    git::run(
        &target,
        &["commit", "-q", "--allow-empty", "-m", "Initial commit"],
    )?;
    Ok(target)
}

// ----- clone -----

/// A GitHub repository the Clone dialog offers.
#[derive(Serialize, Debug, Clone)]
#[serde(rename_all = "camelCase")]
pub struct RemoteRepo {
    /// `owner/name`.
    pub full_name: String,
    /// The https URL to clone.
    pub clone_url: String,
    /// GitHub's description; empty when it has none.
    pub description: String,
    /// Only visible to the account.
    pub private: bool,
    /// A fork of another repository.
    pub fork: bool,
    /// ISO time of the last push.
    pub pushed_at: String,
    /// The signed-in account that lists it; that account is used to clone it.
    pub account: String,
}

/// The Clone dialog's list, from every signed-in account.
#[derive(Serialize, Debug, Default)]
#[serde(rename_all = "camelCase")]
pub struct RemoteRepoList {
    /// All repositories, most recently pushed first.
    pub repos: Vec<RemoteRepo>,
    /// Accounts whose list could not be loaded, with the reason.
    pub errors: Vec<String>,
}

/// Pages of 100 repositories read per account.
const REPO_PAGES: usize = 5;

/// Repositories from one page of GitHub's list, attributed to `account`.
pub fn parse_repos(list: &Value, account: &str) -> Vec<RemoteRepo> {
    list.as_array()
        .map(|a| {
            a.iter()
                .map(|r| RemoteRepo {
                    full_name: r["full_name"].as_str().unwrap_or_default().to_string(),
                    clone_url: r["clone_url"].as_str().unwrap_or_default().to_string(),
                    description: r["description"].as_str().unwrap_or_default().to_string(),
                    private: r["private"].as_bool().unwrap_or(false),
                    fork: r["fork"].as_bool().unwrap_or(false),
                    pushed_at: r["pushed_at"].as_str().unwrap_or_default().to_string(),
                    account: account.to_string(),
                })
                .filter(|r| !r.full_name.is_empty() && !r.clone_url.is_empty())
                .collect()
        })
        .unwrap_or_default()
}

/// Repositories of each account and of its organizations, most recently pushed first.
pub fn remote_repos(logins: &[String]) -> RemoteRepoList {
    let dir = std::env::temp_dir();
    let mut out = RemoteRepoList::default();
    for login in logins {
        let client = match Client::for_login(&dir, login) {
            Ok(c) => c,
            Err(e) => {
                out.errors.push(format!("{login}: {e}"));
                continue;
            }
        };
        for page in 1..=REPO_PAGES {
            let path = format!(
                "/user/repos?per_page=100&sort=pushed&affiliation=owner,collaborator,organization_member&page={page}"
            );
            match client.get(&path) {
                Ok(v) => {
                    let batch = parse_repos(&v, login);
                    let last = batch.len() < 100;
                    for r in batch {
                        if !out
                            .repos
                            .iter()
                            .any(|x| x.full_name.eq_ignore_ascii_case(&r.full_name))
                        {
                            out.repos.push(r);
                        }
                    }
                    if last {
                        break;
                    }
                }
                Err(e) => {
                    out.errors.push(format!("{login}: {e}"));
                    break;
                }
            }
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

/// `git clone --progress` into `parent/folder`, signing in as `login` when given.
pub fn clone(
    parent: &Path,
    url: &str,
    folder: &str,
    login: Option<&str>,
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
    if !parent.is_dir() {
        return Err(format!("{} is not a folder.", parent.display()));
    }
    let target = parent.join(folder);
    check_target(&target)?;
    let pin = login.map(|l| format!("{CREDENTIAL_KEY}={l}"));
    let mut args: Vec<&str> = Vec::new();
    if let Some(p) = &pin {
        args.extend(["-c", p]);
    }
    args.extend(["clone", "--progress", "--", url, folder]);
    let mut last = 0;
    git::run_progress(parent, &args, &mut |line| {
        if let Some(p) = parse_progress(line)
            && (p.overall != last || p.percent == 100)
        {
            last = p.overall;
            on_progress(p);
        }
    })?;
    Ok(target)
}

// ----- publish -----

/// What the Publish dialog needs to create a repository on GitHub.
#[derive(Serialize, Debug)]
#[serde(rename_all = "camelCase")]
pub struct PublishInfo {
    /// Where the repository can be created: the account first, then its organizations.
    pub owners: Vec<String>,
    /// Suggested repository name, from the folder.
    pub name: String,
    /// The branch that will be pushed.
    pub branch: String,
    /// The git remote it will be added as.
    pub remote: String,
}

/// A repository name GitHub accepts, made from a folder name.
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

/// The remote name for publishing: `origin`, or `github` when `origin` is taken.
fn remote_name(repo: &Path) -> String {
    let remotes = git::try_run(repo, &["remote"]).unwrap_or_default();
    let taken = |n: &str| remotes.lines().any(|l| l.trim() == n);
    if !taken("origin") { "origin" } else { "github" }.to_string()
}

/// What publishing the repository as `login` would do; refuses a repository that already
/// has a GitHub remote or has no commit yet.
pub fn publish_info(repo: &Path, login: &str) -> Result<PublishInfo, String> {
    if github::repo_of(repo).is_some() {
        return Err("This repository already has a GitHub remote.".into());
    }
    let branch = current_branch(repo)?;
    if rev(repo, "HEAD").is_none() {
        return Err("Make a first commit before publishing.".into());
    }
    let client = Client::for_login(repo, login)?;
    let mut owners = vec![login.to_string()];
    // Listing organizations may need a scope the token lacks; then only the account is offered.
    if let Ok(v) = client.get("/user/orgs?per_page=100") {
        owners.extend(
            v.as_array()
                .into_iter()
                .flatten()
                .filter_map(|o| o["login"].as_str().map(str::to_string)),
        );
    }
    let folder = repo
        .file_name()
        .map(|n| n.to_string_lossy().into_owned())
        .unwrap_or_default();
    Ok(PublishInfo {
        owners,
        name: repo_name_for(&folder),
        branch,
        remote: remote_name(repo),
    })
}

/// The result of publishing.
#[derive(Serialize, Debug)]
#[serde(rename_all = "camelCase")]
pub struct Published {
    /// What happened, for the notice bar.
    pub message: String,
    /// The new repository's page on GitHub.
    pub url: String,
}

/// Creates the repository on GitHub, adds it as a remote and pushes the current branch.
pub fn publish(
    repo: &Path,
    login: &str,
    owner: &str,
    name: &str,
    description: &str,
    private: bool,
) -> Result<Published, String> {
    let name = name.trim();
    if name.is_empty() || repo_name_for(name) != name {
        return Err(format!(
            "\"{name}\" is not a repository name GitHub accepts. Use letters, digits, '-', '_' and '.'."
        ));
    }
    let branch = current_branch(repo)?;
    rev(repo, "HEAD").ok_or("Make a first commit before publishing.")?;
    if github::repo_of(repo).is_some() {
        return Err("This repository already has a GitHub remote.".into());
    }
    let client = Client::for_login(repo, login)?;
    let path = if owner == login {
        "/user/repos".to_string()
    } else {
        format!("/orgs/{owner}/repos")
    };
    let created = client.post(
        &path,
        &serde_json::json!({
            "name": name,
            "description": description.trim(),
            "private": private,
        }),
    )?;
    let url = created["clone_url"]
        .as_str()
        .ok_or("GitHub did not return the new repository's URL.")?;
    let web = created["html_url"].as_str().unwrap_or(url).to_string();
    connect_and_push(repo, login, url, &branch)?;
    Ok(Published {
        message: format!(
            "Published {owner}/{name} as a {} repository and pushed {branch}.",
            if private { "private" } else { "public" }
        ),
        url: web,
    })
}

/// Adds `url` as a remote, pins the GitHub account for this repo, and pushes the branch with
/// upstream. Split out so it can be tested against a local bare repository.
pub fn connect_and_push(repo: &Path, login: &str, url: &str, branch: &str) -> Result<(), String> {
    let remote = remote_name(repo);
    git::run(repo, &["remote", "add", &remote, url])?;
    git::run(repo, &["config", "--local", CREDENTIAL_KEY, login])?;
    let spec = format!("refs/heads/{branch}:refs/heads/{branch}");
    git::run_env(repo, &["push", "--set-upstream", &remote, &spec], &[])
        .map_err(|e| format!("The repository was created, but the push failed: {e}"))?;
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    #[test]
    fn accounts_get_a_noreply_email() {
        let user = json!({ "login": "octo", "id": 42, "name": null });
        let a = account_from(&user, &Value::Null);
        assert_eq!(
            (a.name.as_str(), a.noreply.as_str()),
            ("octo", "42+octo@users.noreply.github.com")
        );
        let emails = json!([
            { "email": "octo@example.invalid", "verified": true },
            { "email": "old@example.invalid", "verified": false },
            { "email": "7+octo@users.noreply.github.com", "verified": true }
        ]);
        let a = account_from(
            &json!({ "login": "octo", "id": 42, "name": "Octo Cat" }),
            &emails,
        );
        assert_eq!(a.noreply, "7+octo@users.noreply.github.com");
        assert_eq!(a.emails, ["octo@example.invalid"]);
        assert_eq!(a.name, "Octo Cat");
        assert_eq!(
            credential_field("protocol=https\nusername=octo\npassword=t0k\n", "password"),
            Some("t0k")
        );
    }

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
        assert!(valid_login("lea-p") && !valid_login("-x") && !valid_login("a/b"));
    }

    #[test]
    fn avatars_come_from_the_cache_when_fresh() {
        let dir = std::env::temp_dir().join(format!("gm-avatar-{}", std::process::id()));
        let _ = fs::remove_dir_all(&dir);
        fs::create_dir_all(dir.join("avatars")).unwrap();
        let png = [0x89, b'P', b'N', b'G', 0, 0, 0, 0];
        fs::write(dir.join("avatars").join("octo.img"), png).unwrap();
        let url = avatar(&dir, "Octo").unwrap();
        assert!(url.starts_with("data:image/png;base64,"), "{url}");
        assert!(avatar(&dir, "../x").is_none());
        let _ = fs::remove_dir_all(&dir);
    }
}
