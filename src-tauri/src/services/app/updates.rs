//! Updates: the tools Git Manager runs (git, and Git Credential Manager for sign-ins), whether
//! newer ones are out, installing or updating them, and newer versions of Git Manager itself.
//!
//! Newest versions come from GitHub's releases (Git for Windows, this repository's releases),
//! asked without an account and remembered for [`FRESH`], so the periodic check in the
//! frontend costs one request per source every few hours at most.
//!
//! Installing: on Windows through winget (`Git.Git`, the Git for Windows installer, which brings
//! Git Credential Manager along); on macOS `xcode-select --install`, which opens Apple's own
//! installer for the command line tools. Elsewhere, and whenever that is not there, the
//! frontend offers the download page.

use std::path::PathBuf;
use std::sync::Mutex;
use std::time::{Duration, Instant};

use rusqlite::OptionalExtension;
use serde::Serialize;

use crate::core::repo_ctx::RepoCtx;
use crate::core::git;
use crate::core::repo_state::now;

/// How long a newest version read from GitHub counts as current.
const FRESH: Duration = Duration::from_secs(6 * 3600);

/// Where this app's releases are.
const APP_RELEASES: &str = "pow4you/git-manager";

/// Whether the update check counts pre-releases when the user has not chosen
/// (`release_channel` empty). On while every release is a pre-release (`dev0.0.M37`); set it to
/// false once there are full releases, and everyone who did not pick "Include pre-releases"
/// moves to full releases only.
pub const PRERELEASES_BY_DEFAULT: bool = true;

/// Whether pre-releases count, for the `release_channel` setting: `pre`, `stable`, or empty for
/// the build's default.
pub fn wants_prereleases(channel: &str) -> bool {
    match channel {
        "pre" => true,
        "stable" => false,
        _ => PRERELEASES_BY_DEFAULT,
    }
}

/// One tool Git Manager needs.
#[derive(Serialize, Debug, Clone, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct Tool {
    /// `git` or `gcm`.
    pub id: &'static str,
    /// Its name for people.
    pub name: &'static str,
    /// What it is for, in a few words.
    pub purpose: &'static str,
    /// The installed version; None when it is missing.
    pub version: Option<String>,
    /// Where it is, when known.
    pub path: Option<String>,
    /// The newest version, when known for this system.
    pub latest: Option<String>,
    /// A newer version than the installed one is out.
    pub outdated: bool,
    /// The git found is GitHub Desktop's own copy: it works, but has no Git Credential Manager
    /// and only updates with GitHub Desktop, so installing Git is offered.
    pub desktop_copy: bool,
    /// Git Manager can install or update it itself ([`install`]).
    pub can_install: bool,
    /// Where to get it by hand.
    pub page: &'static str,
}

/// Git Manager's own version and the newest release.
#[derive(Serialize, Debug, Clone, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct AppVersion {
    /// This build's version.
    pub version: String,
    /// The newest release's version; None when there is none or GitHub could not be asked.
    pub latest: Option<String>,
    /// The newest release is newer than this build.
    pub outdated: bool,
    /// The newest release's page.
    pub url: Option<String>,
    /// Why the newest version is not known, when asking failed.
    pub error: Option<String>,
}

/// Everything the Updates part of Settings shows.
#[derive(Serialize, Debug, Clone, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct Status {
    pub tools: Vec<Tool>,
    pub app: AppVersion,
}

// ----- versions -----

/// The numbers in a version, for comparing: `2.47.1.windows.2` is 2, 47, 1, 2; `v0.0.38` is
/// 0, 0, 38. Build metadata after `+` is left out.
pub fn numbers(version: &str) -> Vec<u64> {
    version
        .split('+')
        .next()
        .unwrap_or("")
        .split(|c: char| !c.is_ascii_digit())
        .filter(|s| !s.is_empty())
        .map(|s| s.parse().unwrap_or(0))
        .collect()
}

/// Whether `latest` is newer than `installed`.
pub fn newer(latest: &str, installed: &str) -> bool {
    numbers(latest) > numbers(installed)
}

/// `git --version` without the words: `2.47.1.windows.2`; the error says why git could not run.
pub fn git_version(ctx: &RepoCtx) -> Result<String, String> {
    let out = ctx.run(&["--version"])?;
    Ok(out.trim().trim_start_matches("git version ").to_string())
}

/// `git credential-manager --version` without build metadata: `2.6.1`.
fn gcm_version(ctx: &RepoCtx) -> Option<String> {
    let out = ctx.run(&["credential-manager", "--version"]).ok()?;
    let v = out.lines().next()?.trim();
    let v = v.split('+').next().unwrap_or(v).trim();
    (!v.is_empty()).then(|| v.to_string())
}

// ----- newest versions, from GitHub -----

/// The newest release of a GitHub repository: (tag, page). Ok(None) when it has none. With
/// `prereleases` they count too (GitHub's "latest" leaves them out), the highest version wins.
fn latest_release(repo: &str, prereleases: bool) -> Result<Option<(String, String)>, String> {
    let url = if prereleases {
        format!("https://api.github.com/repos/{repo}/releases?per_page=30")
    } else {
        format!("https://api.github.com/repos/{repo}/releases/latest")
    };
    let resp = ureq::AgentBuilder::new()
        .timeout(Duration::from_secs(15))
        .build()
        .get(&url)
        .set("User-Agent", "git-manager")
        .set("Accept", "application/vnd.github+json")
        .call();
    let v: serde_json::Value = match resp {
        Ok(r) => r.into_json().map_err(|e| e.to_string())?,
        Err(ureq::Error::Status(404, _)) => return Ok(None),
        Err(ureq::Error::Status(code, _)) => return Err(format!("GitHub answered {code}")),
        Err(e) => return Err(format!("Could not reach GitHub: {e}")),
    };
    Ok(match v.as_array() {
        Some(list) => newest(list),
        None => release_of(&v),
    })
}

/// Tag and page of a release from GitHub's API; None for a draft or one without a tag.
fn release_of(v: &serde_json::Value) -> Option<(String, String)> {
    let tag = v["tag_name"].as_str().unwrap_or_default();
    if tag.is_empty() || v["draft"].as_bool() == Some(true) {
        return None;
    }
    Some((tag.to_string(), v["html_url"].as_str().unwrap_or_default().to_string()))
}

/// The release with the highest version in a list from GitHub's API.
fn newest(list: &[serde_json::Value]) -> Option<(String, String)> {
    list.iter()
        .filter_map(release_of)
        .max_by(|a, b| numbers(&a.0).cmp(&numbers(&b.0)))
}

/// Answers of [`latest_release`] by repository (and whether pre-releases counted), with when
/// they were asked.
#[derive(Default)]
struct Releases(Mutex<Vec<(String, Instant, Answer)>>);

/// Tag and page of the newest release, if there is one.
type Answer = Result<Option<(String, String)>, String>;

/// The newest release asked for less than [`FRESH`] ago, by this or an earlier start of the app.
fn kept(ctx: &RepoCtx, key: &str) -> Result<Option<Option<(String, String)>>, String> {
    ctx.cache().read(|c| {
        let sql = "SELECT tag, page FROM release WHERE source = ?1 AND asked BETWEEN ?2 AND ?3";
        let fresh = (key, now() - FRESH.as_secs() as i64, now());
        let row: Option<(String, String)> = c
            .query_row(sql, fresh, |r| Ok((r.get(0)?, r.get(1)?)))
            .optional()?;
        Ok(row.map(|(tag, page)| (!tag.is_empty()).then_some((tag, page))))
    })
}

/// Keep an answer for the next start of the app.
fn keep(ctx: &RepoCtx, key: &str, newest: &Option<(String, String)>) -> Result<(), String> {
    let (tag, page) = newest.clone().unwrap_or_default();
    ctx.cache().change(|tx| {
        tx.execute(
            "INSERT OR REPLACE INTO release (source, tag, page, asked) VALUES (?1, ?2, ?3, ?4)",
            (key, tag, page, now()),
        )?;
        Ok(())
    })
}

/// [`latest_release`], remembered for [`FRESH`]; `force` asks again. A failure is remembered
/// only until the app closes.
fn latest_cached(ctx: &RepoCtx, repo: &str, prereleases: bool, force: bool) -> Answer {
    let releases = ctx.shared::<Releases>();
    let key = format!("{repo}{}", if prereleases { " +pre" } else { "" });
    let repo_key = key.as_str();
    {
        let cache = releases.0.lock().unwrap_or_else(|e| e.into_inner());
        if let Some((_, at, answer)) = cache.iter().find(|(r, ..)| r == repo_key)
            && !force
            && at.elapsed() < FRESH
        {
            return answer.clone();
        }
    }
    if !force && let Ok(Some(newest)) = kept(ctx, repo_key) {
        return Ok(newest);
    }
    let answer = latest_release(repo, prereleases);
    match &answer {
        Ok(newest) => {
            if let Err(e) = keep(ctx, repo_key, newest) {
                log::debug!("could not keep the newest release of {repo}: {e}");
            }
        }
        Err(e) => log::info!("newest release of {repo}: {e}"),
    }
    let mut cache = releases.0.lock().unwrap_or_else(|e| e.into_inner());
    cache.retain(|(r, ..)| r != repo_key);
    cache.push((key.clone(), Instant::now(), answer.clone()));
    answer
}

/// The newest Git for Windows, as `git --version` would print it (`2.47.1.windows.2`).
fn latest_git(ctx: &RepoCtx, force: bool) -> Option<String> {
    if !cfg!(windows) {
        return None;
    }
    let (tag, _) = latest_cached(ctx, "git-for-windows/git", false, force).ok()??;
    Some(tag.trim_start_matches('v').to_string())
}

// ----- installing -----

/// A program on PATH, or at the place it usually is.
fn find(exe: &str, usual: Option<PathBuf>) -> Option<PathBuf> {
    std::env::var_os("PATH")
        .map(|p| std::env::split_paths(&p).map(|d| d.join(exe)).collect::<Vec<_>>())
        .unwrap_or_default()
        .into_iter()
        .chain(usual)
        .find(|p| p.is_file())
}

/// winget, which comes with Windows 10 and 11 as the App Installer.
fn winget() -> Option<PathBuf> {
    if !cfg!(windows) {
        return None;
    }
    let usual = std::env::var_os("LOCALAPPDATA")
        .map(|l| PathBuf::from(l).join(r"Microsoft\WindowsApps\winget.exe"));
    find("winget.exe", usual)
}

/// Whether [`install`] can install or update `id` here. On macOS only a missing git: Apple's
/// installer brings it; updates come with macOS's own software updates.
fn can_install(id: &str, installed: bool) -> bool {
    if cfg!(windows) {
        winget().is_some()
    } else if cfg!(target_os = "macos") {
        id == "git" && !installed
    } else {
        false
    }
}

/// Install or update `id` (`git` or `gcm`). Git Credential Manager comes with Git for Windows,
/// so on Windows both install or update Git. Waits for the installer; Windows asks for an
/// administrator's OK on the way.
pub fn install(ctx: &RepoCtx, id: &str) -> Result<String, String> {
    if !matches!(id, "git" | "gcm") {
        return Err(format!("\"{id}\" is not a tool Git Manager installs."));
    }
    #[cfg(windows)]
    {
        let winget = winget().ok_or(
            "winget is not available. Install Git from https://git-scm.com/downloads instead.",
        )?;
        let installed = git_version(ctx).is_ok() && git::program().is_some_and(|p| !is_desktop(&p));
        let verb = if installed { "upgrade" } else { "install" };
        let mut cmd = std::process::Command::new(winget);
        cmd.args([
            verb,
            "--id",
            "Git.Git",
            "--exact",
            "--source",
            "winget",
            "--accept-package-agreements",
            "--accept-source-agreements",
            "--disable-interactivity",
        ]);
        {
            use std::os::windows::process::CommandExt;
            const CREATE_NO_WINDOW: u32 = 0x0800_0000;
            cmd.creation_flags(CREATE_NO_WINDOW);
        }
        log::info!("winget {verb} Git.Git");
        let out = cmd
            .output()
            .map_err(|e| format!("Could not run winget: {e}"))?;
        git::forget_program();
        let text = String::from_utf8_lossy(&out.stdout);
        if out.status.success() {
            return Ok(if installed { "Git is up to date." } else { "Git is installed." }.into());
        }
        // winget's "no newer version" is an exit code, not a failure for us.
        if text.contains("No available upgrade") || text.contains("No newer package") {
            return Ok("Git is already the newest version winget has.".into());
        }
        log::warn!("winget {verb} Git.Git failed: {:?}\n{text}", out.status.code());
        Err(winget_failure(&text, out.status.code()))
    }
    #[cfg(target_os = "macos")]
    {
        // Opens Apple's installer and returns at once; git is found once it is done.
        std::process::Command::new("xcode-select")
            .arg("--install")
            .status()
            .map_err(|e| format!("Could not run xcode-select: {e}"))?;
        git::forget_program();
        Ok("Follow Apple's installer; Git Manager finds git once it is done.".into())
    }
    #[cfg(not(any(windows, target_os = "macos")))]
    {
        Err("Install git with your system's package manager, for example: sudo apt install git".into())
    }
}

/// Why winget failed, in one line: the line of its output that says so (the installer's exit
/// code, say), else its own exit code. Not the line with the log's path, which says nothing.
fn winget_failure(output: &str, code: Option<i32>) -> String {
    let said = output
        .lines()
        .map(|l| l.trim().trim_start_matches(['-', '\\', '|', '/']).trim())
        .filter(|l| !l.to_lowercase().contains("log is available") && l.chars().any(char::is_alphabetic))
        .rfind(|l| {
            let l = l.to_lowercase();
            l.contains("fail") || l.contains("error") || l.contains("exit code") || l.contains("cancel")
        });
    match (said, code) {
        (Some(line), _) => format!("winget: {line}"),
        (None, Some(c)) => format!("winget stopped with code 0x{:08X}.", c as u32),
        (None, None) => "winget stopped without saying why.".into(),
    }
}

/// Whether `git` is GitHub Desktop's own copy, which has no Git Credential Manager of its own
/// and is updated only with GitHub Desktop.
fn is_desktop(git: &std::path::Path) -> bool {
    git.to_string_lossy().contains("GitHubDesktop")
}

// ----- the status -----

/// The tools and versions; `force` asks GitHub again instead of using what it said lately, and
/// without `online` GitHub is not asked at all (update checks turned off). `prereleases`: Git
/// Manager's pre-releases count as newer versions too.
pub fn status(
    ctx: &RepoCtx,
    app_version: &str,
    online: bool,
    prereleases: bool,
    force: bool,
) -> Status {
    let git_path = git::program();
    let git = git_version(ctx).ok();
    let latest = git.as_ref().filter(|_| online).and_then(|_| latest_git(ctx, force));
    // GitHub Desktop's copy is updated with GitHub Desktop, not on its own.
    let desktop = git_path.as_deref().is_some_and(is_desktop);
    let git_outdated = match (&git, &latest) {
        (Some(v), Some(l)) => newer(l, v),
        _ => false,
    };
    let gcm = git.as_ref().and_then(|_| gcm_version(ctx));
    let tools = vec![
        Tool {
            id: "git",
            name: "Git",
            purpose: "Runs every repository operation",
            can_install: can_install("git", git.is_some() && !desktop),
            version: git,
            path: git_path.map(|p| p.to_string_lossy().into_owned()),
            latest,
            outdated: git_outdated,
            desktop_copy: desktop,
            page: "https://git-scm.com/downloads",
        },
        Tool {
            id: "gcm",
            name: "Git Credential Manager",
            purpose: "Signs in to GitHub and GitLab",
            can_install: can_install("gcm", gcm.is_some()),
            version: gcm,
            path: None,
            latest: None,
            outdated: false,
            desktop_copy: false,
            page: "https://github.com/git-ecosystem/git-credential-manager/releases/latest",
        },
    ];
    let release = if online {
        latest_cached(ctx, APP_RELEASES, prereleases, force)
    } else {
        Ok(None)
    };
    let app = match release {
        Ok(Some((tag, url))) => AppVersion {
            outdated: newer(&tag, app_version),
            latest: Some(tag.trim_start_matches('v').to_string()),
            url: Some(url),
            version: app_version.to_string(),
            error: None,
        },
        Ok(None) => AppVersion {
            version: app_version.to_string(),
            latest: None,
            outdated: false,
            url: None,
            error: None,
        },
        Err(e) => AppVersion {
            version: app_version.to_string(),
            latest: None,
            outdated: false,
            url: None,
            error: Some(e),
        },
    };
    Status { tools, app }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn compares_versions() {
        assert_eq!(numbers("2.47.1.windows.2"), [2, 47, 1, 2]);
        assert_eq!(numbers("v0.0.38"), [0, 0, 38]);
        assert_eq!(numbers("2.6.1+786ab03"), [2, 6, 1]);
        assert!(newer("v2.56.1.windows.2", "2.45.1.windows.1"));
        assert!(newer("2.47.1.windows.2", "2.47.1.windows.1"));
        assert!(!newer("2.47.1.windows.1", "2.47.1.windows.1"));
        assert!(newer("v0.0.38", "0.0.37"));
        assert!(!newer("v0.0.37", "0.0.38"));
        assert!(newer("v0.1.0", "0.0.99"));
    }

    #[test]
    fn picks_the_newest_release() {
        let list: Vec<serde_json::Value> = serde_json::from_str(
            r#"[
                {"tag_name": "dev0.0.M36", "html_url": "u36", "prerelease": true, "draft": false},
                {"tag_name": "dev0.0.M38", "html_url": "u38", "prerelease": true, "draft": true},
                {"tag_name": "dev0.0.M37", "html_url": "u37", "prerelease": true, "draft": false}
            ]"#,
        )
        .unwrap();
        // The draft is left out; the pre-release tag compares as 0.0.37.
        assert_eq!(newest(&list), Some(("dev0.0.M37".into(), "u37".into())));
        assert!(newer("dev0.0.M37", "0.0.36"));
        assert!(!newer("dev0.0.M37", "0.0.37"));
        assert!(wants_prereleases("pre"));
        assert!(!wants_prereleases("stable"));
        assert_eq!(wants_prereleases(""), PRERELEASES_BY_DEFAULT);
    }

    /// Asks GitHub for real: `cargo test --lib -- --ignored updates::tests::live`.
    #[test]
    #[ignore]
    fn live() {
        let s = status(&RepoCtx::open(std::env::temp_dir()), "0.0.36", true, true, true);
        eprintln!("{s:#?}");
        assert!(s.app.outdated, "a pre-release newer than 0.0.36 is out");
        let stable = status(&RepoCtx::open(std::env::temp_dir()), "0.0.36", true, false, true);
        assert_eq!(stable.app.error, None);
    }

    #[test]
    fn says_why_winget_failed() {
        let out = "Found Git [Git.Git] Version 2.56.1\nStarting package install...\nInstaller failed with exit code: 1\nInstaller log is available at: C:\\x.log\n";
        assert_eq!(winget_failure(out, Some(-1978335226)), "winget: Installer failed with exit code: 1");
        assert_eq!(winget_failure("", Some(-1978335226)), "winget stopped with code 0x8A150006.");
    }

    #[test]
    fn knows_github_desktops_copy() {
        assert!(is_desktop(std::path::Path::new(
            r"C:\Users\a\AppData\Local\GitHubDesktop\app-3.4.9\resources\app\git\cmd\git.exe"
        )));
        assert!(!is_desktop(std::path::Path::new(r"C:\Program Files\Git\cmd\git.exe")));
    }
}
