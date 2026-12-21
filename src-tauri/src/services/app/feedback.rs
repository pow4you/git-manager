//! Feedback, bug reports and crash reports, sent as issues on the app's GitHub repository.
//!
//! Nothing here sends anything on its own. The app has no server: a report becomes a GitHub
//! issue on [`ISSUES_OWNER`]/[`ISSUES_REPO`], filed with one of the user's GitHub accounts
//! ([`send`]) or, without one, opened as a prefilled issue page in the browser (built in the
//! frontend). The user sees the whole report before it goes out.
//!
//! - **Crashes**: the panic hook ([`crate::core::logging::install_panic_hook`]) calls
//!   [`record_crash`], which writes `<config dir>/crashes/crash-<ms>.json`. Release builds abort
//!   on panic, so the file is what is left to report; at the next start the frontend takes the
//!   files ([`take_crashes`]) and offers to report them, when the `offerReports` setting is on.
//! - **Privacy**: everything that can go into a report passes through [`crate::core::redact::secrets`]
//!   and [`anonymize`], which replaces the home folder with `~`. Log lines can still name
//!   repositories and branches, so the log is left out unless the user ticks it.

use std::fs;
use std::path::{Path, PathBuf};
use std::sync::OnceLock;

use serde::{Deserialize, Serialize};
use serde_json::json;

use crate::core::repo_ctx::RepoCtx;
use crate::services::forge::Host;
use crate::services::forge::http::Client;
use crate::core::{logging, redact};

/// The owner of the repository that reports are filed on.
pub const ISSUES_OWNER: &str = "pow4you";
/// The repository that reports are filed on.
pub const ISSUES_REPO: &str = "git-manager";

/// At most this many crash files are kept; older ones are deleted.
const KEEP_CRASHES: usize = 5;
/// A backtrace is cut to this many bytes.
const BACKTRACE_KEEP: usize = 8 * 1024;
/// A crash message is cut to this many bytes.
const MESSAGE_KEEP: usize = 2 * 1024;
/// GitHub refuses issue bodies longer than 65 536 characters.
pub const BODY_MAX: usize = 65_000;
/// The most log lines a report can include.
pub const LOG_LINES_MAX: usize = 500;

/// The crash folder, set by [`install`] once the config dir is known.
static CRASH_DIR: OnceLock<PathBuf> = OnceLock::new();

/// One panic, as recorded by the panic hook.
#[derive(Serialize, Deserialize, Debug, Clone, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct Crash {
    /// When it happened, ISO 8601 UTC.
    pub at: String,
    /// The app version that crashed.
    pub version: String,
    /// `windows x86_64` and the like.
    pub os: String,
    /// The thread's name.
    pub thread: String,
    /// `src/file.rs:12`.
    pub location: String,
    /// The panic message, masked.
    pub message: String,
    /// The backtrace, masked and cut.
    pub backtrace: String,
}

/// What a report can say about the app and the computer.
#[derive(Serialize, Debug, Clone)]
#[serde(rename_all = "camelCase")]
pub struct ReportContext {
    pub version: String,
    pub os: String,
    pub git_version: String,
    /// The last lines of the app's log, masked; empty when none were asked for.
    pub log: String,
}

/// An issue that was filed.
#[derive(Serialize, Debug, Clone)]
#[serde(rename_all = "camelCase")]
pub struct Sent {
    pub number: u64,
    pub url: String,
}

/// The crash folder in the config dir.
pub fn crash_dir(config_dir: &Path) -> PathBuf {
    config_dir.join("crashes")
}

/// Let the panic hook write crash files to `<config_dir>/crashes`. Call once, at start.
pub fn install(config_dir: &Path) {
    let _ = CRASH_DIR.set(crash_dir(config_dir));
}

/// `windows x86_64`.
pub fn os_label() -> String {
    format!("{} {}", std::env::consts::OS, std::env::consts::ARCH)
}

/// Write a crash file for a panic. Called from the panic hook, so it never panics itself and
/// does nothing before [`install`].
pub fn record_crash(thread: &str, location: &str, message: &str, backtrace: &str) {
    let Some(dir) = CRASH_DIR.get() else { return };
    let millis = logging::now_millis();
    let crash = Crash {
        at: logging::utc_timestamp(millis),
        version: env!("CARGO_PKG_VERSION").to_string(),
        os: os_label(),
        thread: thread.to_string(),
        location: anonymize(location),
        message: redact::truncate(&anonymize(&redact::secrets(message)), MESSAGE_KEEP),
        backtrace: redact::truncate(&anonymize(&redact::secrets(backtrace)), BACKTRACE_KEEP),
    };
    if fs::create_dir_all(dir).is_err() {
        return;
    }
    if let Ok(text) = serde_json::to_string_pretty(&crash) {
        let _ = fs::write(dir.join(format!("crash-{millis}.json")), text);
    }
    prune(dir, KEEP_CRASHES);
}

/// The crash files in `dir`, oldest first (their names hold the time).
fn crash_files(dir: &Path) -> Vec<PathBuf> {
    let mut files: Vec<PathBuf> = fs::read_dir(dir)
        .map(|it| {
            it.filter_map(|e| e.ok().map(|e| e.path()))
                .filter(|p| {
                    p.file_name()
                        .and_then(|n| n.to_str())
                        .is_some_and(|n| n.starts_with("crash-") && n.ends_with(".json"))
                })
                .collect()
        })
        .unwrap_or_default();
    files.sort_by_key(|p| {
        p.file_stem()
            .and_then(|n| n.to_str())
            .and_then(|n| n.trim_start_matches("crash-").parse::<u128>().ok())
            .unwrap_or(0)
    });
    files
}

/// Delete all but the newest `keep` crash files.
fn prune(dir: &Path, keep: usize) {
    let files = crash_files(dir);
    let extra = files.len().saturating_sub(keep);
    for f in &files[..extra] {
        let _ = fs::remove_file(f);
    }
}

/// The crashes recorded since the last call, oldest first. Their files are deleted, so each
/// crash is offered once; unreadable files are deleted too.
pub fn take_crashes(config_dir: &Path) -> Vec<Crash> {
    crash_files(&crash_dir(config_dir))
        .into_iter()
        .filter_map(|f| {
            let crash = fs::read_to_string(&f)
                .ok()
                .and_then(|t| serde_json::from_str(&t).ok());
            let _ = fs::remove_file(&f);
            crash
        })
        .collect()
}

/// Replace the user's home folder with `~`, in both slash styles, so paths in a report do not
/// carry the user name.
pub fn anonymize(text: &str) -> String {
    let home = std::env::var("USERPROFILE")
        .or_else(|_| std::env::var("HOME"))
        .unwrap_or_default();
    anonymize_home(text, &home)
}

/// [`anonymize`] with the home folder given.
fn anonymize_home(text: &str, home: &str) -> String {
    let home = home.trim_end_matches(['/', '\\']);
    if home.len() < 3 {
        return text.to_string();
    }
    let forward = home.replace('\\', "/");
    let backward = home.replace('/', "\\");
    let doubled = backward.replace('\\', "\\\\");
    // Longest first, so `C:\\Users\\x` in JSON is not half replaced.
    text.replace(&doubled, "~")
        .replace(&backward, "~")
        .replace(&forward, "~")
}

/// The last `lines` lines of the app's current log file, masked and anonymized.
pub fn log_tail(config_dir: &Path, lines: usize) -> String {
    if lines == 0 {
        return String::new();
    }
    let file = logging::log_dir(config_dir).join("git-manager.log");
    let text = fs::read_to_string(file).unwrap_or_default();
    let all: Vec<&str> = text.lines().collect();
    let start = all.len().saturating_sub(lines.min(LOG_LINES_MAX));
    anonymize(&redact::secrets(&all[start..].join("\n")))
}

/// File an issue on the app's repository as `login` on github.com. GCM shows its sign-in when
/// it has no token for the login yet.
pub fn send(ctx: &RepoCtx, login: &str, title: &str, body: &str) -> Result<Sent, String> {
    if !crate::services::accounts::sign_in::valid_login(login) {
        return Err(format!("\"{login}\" is not a GitHub login."));
    }
    let title = title.trim();
    if title.is_empty() {
        return Err("The report needs a title.".into());
    }
    if body.chars().count() > BODY_MAX {
        return Err(format!(
            "The report is longer than GitHub takes ({BODY_MAX} characters). Leave out the log."
        ));
    }
    let client = Client::for_login(&Host::github_com(), ctx, login)?;
    let v = client.post(
        &format!("/repos/{ISSUES_OWNER}/{ISSUES_REPO}/issues"),
        &json!({ "title": title, "body": body }),
    )?;
    let number = v["number"].as_u64().ok_or("GitHub did not say which issue it made.")?;
    let url = v["html_url"].as_str().unwrap_or_default().to_string();
    log::info!("feedback sent as issue #{number}");
    Ok(Sent { number, url })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn replaces_the_home_folder_in_any_slash_style() {
        let home = r"C:\Users\lea";
        assert_eq!(anonymize_home(r"at C:\Users\lea\repo\x.rs:3", home), r"at ~\repo\x.rs:3");
        assert_eq!(anonymize_home("at C:/Users/lea/repo", home), "at ~/repo");
        assert_eq!(anonymize_home(r#""C:\\Users\\lea\\repo""#, home), r#""~\\repo""#);
        assert_eq!(anonymize_home("/home/lea/x", "/home/lea/"), "~/x");
        assert_eq!(anonymize_home("a/b", ""), "a/b");
    }

    #[test]
    fn crash_files_are_taken_once_and_kept_few() {
        let dir = std::env::temp_dir().join(format!("gm-crash-test-{}", logging::now_millis()));
        let crashes = crash_dir(&dir);
        fs::create_dir_all(&crashes).unwrap();
        for n in 1..=7u32 {
            let crash = Crash {
                at: String::new(),
                version: "0.1.0".into(),
                os: os_label(),
                thread: "main".into(),
                location: "x.rs:1".into(),
                message: format!("boom {n}"),
                backtrace: String::new(),
            };
            fs::write(
                crashes.join(format!("crash-{n}.json")),
                serde_json::to_string(&crash).unwrap(),
            )
            .unwrap();
        }
        fs::write(crashes.join("crash-8.json"), "not json").unwrap();
        prune(&crashes, KEEP_CRASHES);
        let taken = take_crashes(&dir);
        let messages: Vec<&str> = taken.iter().map(|c| c.message.as_str()).collect();
        assert_eq!(messages, ["boom 4", "boom 5", "boom 6", "boom 7"]);
        assert!(take_crashes(&dir).is_empty());
        fs::remove_dir_all(&dir).unwrap();
    }

    #[test]
    fn refuses_reports_without_a_title_or_login() {
        let anywhere = RepoCtx::open(std::env::temp_dir());
        assert!(send(&anywhere, "", "t", "b").is_err());
        assert!(send(&anywhere, "lea", "  ", "b").unwrap_err().contains("title"));
    }
}
