//! App settings, kept in `app.db`, one row per setting. Values for one repository are keyed by
//! its path (compared case-insensitively on Windows).

use std::collections::BTreeMap;

use rusqlite::Transaction;
use serde::{Deserialize, Serialize};
use serde_json::{Map, Value};

use crate::core::store::{Db, Problem};
use crate::services::branches::branching::{self, RepoBranching};
use crate::services::app::ide::{self, IdeChoice};

/// Default for [`Settings::stale_days`].
fn default_stale_days() -> u32 {
    90
}

/// Fork's default (PLAN.md M24).
fn default_fetch_minutes() -> u32 {
    10
}

/// Default for [`Settings::archive_days`].
fn default_archive_days() -> u32 {
    30
}

/// Serde default for settings that start on.
fn yes() -> bool {
    true
}

/// Default for [`Settings::theme`].
fn system() -> String {
    "system".into()
}

/// Default for [`Settings::palette`].
fn classic() -> String {
    "classic".into()
}

/// Default for [`Settings::color_vision`].
fn usual() -> String {
    "usual".into()
}

/// The sets of colours the frontend has (src/style.css).
const COLOR_VISIONS: [&str; 6] = ["usual", "universal", "protan", "deutan", "tritan", "mono"];

/// Default for [`Settings::text_scale`], in percent.
fn full() -> u32 {
    100
}

/// Default for [`Settings::density`].
fn normal() -> String {
    "normal".into()
}

/// The palettes the frontend has (src/palettes.css).
const PALETTES: [&str; 5] = ["classic", "graphite", "paper", "harbor", "violet"];

/// Everything in Settings, as saved. Missing keys load as their defaults,
/// so files from older versions keep working.
#[derive(Serialize, Deserialize, Debug, Clone, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct Settings {
    /// Remote branches without commits for this many days count as stale in Clean up.
    #[serde(default = "default_stale_days")]
    pub stale_days: u32,
    /// Reload branches, history and changes when the window gets focus.
    #[serde(default = "yes")]
    pub refresh_on_focus: bool,
    /// Also reload PRs and checks on focus (at most every two minutes).
    #[serde(default = "yes")]
    pub github_on_focus: bool,
    /// Fetch every remote this often while the window has focus; 0 turns automatic fetching
    /// off, including the quick check for remote changes on focus and every minute.
    #[serde(default = "default_fetch_minutes")]
    pub fetch_minutes: u32,
    /// Deleted branches and dropped stashes stay in the Archive this many days; 0 keeps them
    /// until they are deleted by hand.
    #[serde(default = "default_archive_days")]
    pub archive_days: u32,
    /// `system`, `light` or `dark`.
    #[serde(default = "system")]
    pub theme: String,
    /// The colour palette: `classic`, `graphite`, `paper`, `harbor` or `violet`.
    #[serde(default = "classic")]
    pub palette: String,
    /// Colours that stay apart for someone's eyes: `usual`, `universal` for everyone, `protan`,
    /// `deutan` or `tritan` without red, green or blue, `mono` without any.
    #[serde(default = "usual")]
    pub color_vision: String,
    /// A shape per lane for the dots of the graph.
    #[serde(default)]
    pub lane_shapes: bool,
    /// Stronger text and lines.
    #[serde(default)]
    pub high_contrast: bool,
    /// In percent: the text only, where zoom scales the whole window.
    #[serde(default = "full")]
    pub text_scale: u32,
    /// Which of `colorVision`, `laneShapes`, `highContrast` and `textScale` were picked by hand; the
    /// others follow the system's accessibility settings.
    #[serde(default)]
    pub own_display: Vec<String>,
    /// The sign-in's chime and the keys of a progress bar.
    #[serde(default = "yes")]
    pub sounds: bool,
    /// The height of rows: `compact`, `normal` or `comfortable`.
    #[serde(default = "normal")]
    pub density: String,
    /// Global IDE; `None` means WebStorm if installed, else the first IDE found.
    #[serde(default)]
    pub ide: Option<IdeChoice>,
    /// Per-repo IDE overrides, keyed by repo path.
    #[serde(default)]
    pub repo_ide: BTreeMap<String, IdeChoice>,
    /// Per-repo default branch, branch naming and layout, keyed by repo path.
    #[serde(default)]
    pub repo_branching: BTreeMap<String, RepoBranching>,
    /// The command last run on a commit, keyed by repo path.
    #[serde(default)]
    pub repo_command: BTreeMap<String, String>,
    /// Authors' GitHub pictures in the graph; initials only when off.
    #[serde(default = "yes")]
    pub author_pictures: bool,
    /// Stashes as rows of their own in the graph (they stay in the sidebar either way).
    #[serde(default = "yes")]
    pub graph_stashes: bool,
    /// How much goes into the log files: `error`, `warn`, `info`, `debug` or `trace`. Empty
    /// means the build's default (`info`, `debug` in development builds). The
    /// `GIT_MANAGER_LOG` environment variable overrides it.
    #[serde(default)]
    pub log_level: String,
    /// What runs on hosts other than github.com and gitlab.com (GitHub Enterprise, self-hosted
    /// GitLab, Gitea or Forgejo): host name to `github`, `gitlab` or `gitea`. Hosts are never guessed.
    #[serde(default)]
    pub forge_hosts: BTreeMap<String, String>,
    /// Offer to report a crash at the next start, and an uncaught error when it happens. A
    /// report is only ever sent from the feedback dialog, after the user has seen it.
    #[serde(default = "yes")]
    pub offer_reports: bool,
    /// Look for newer versions of Git Manager and of git now and then (Settings › Updates).
    #[serde(default = "yes")]
    pub check_updates: bool,
    /// At start, offer to install missing tools and newer versions found.
    #[serde(default = "yes")]
    pub ask_at_startup: bool,
    /// Which Git Manager releases the update check offers: `pre` (pre-releases too), `stable`
    /// (full releases only), or empty for the build's default
    /// ([`crate::services::app::updates::PRERELEASES_BY_DEFAULT`]), so changing that default reaches everyone
    /// who never picked.
    #[serde(default)]
    pub release_channel: String,
    /// Mention Git Manager at the end of new pull requests and releases. Off until someone wants it.
    #[serde(default)]
    pub support_requests: bool,
    /// The same in new commits, as a trailer.
    #[serde(default)]
    pub support_commits: bool,
    /// The whole window's zoom, 1.0 for 100 % (Ctrl+= and Ctrl+-, like a browser's page zoom).
    #[serde(default = "default_zoom")]
    pub zoom: f64,
}

fn default_zoom() -> f64 {
    1.0
}

impl Default for Settings {
    fn default() -> Self {
        Settings {
            stale_days: default_stale_days(),
            refresh_on_focus: true,
            github_on_focus: true,
            fetch_minutes: default_fetch_minutes(),
            archive_days: default_archive_days(),
            theme: system(),
            palette: classic(),
            color_vision: usual(),
            lane_shapes: false,
            high_contrast: false,
            text_scale: full(),
            own_display: Vec::new(),
            sounds: true,
            density: normal(),
            ide: None,
            repo_ide: BTreeMap::new(),
            repo_branching: BTreeMap::new(),
            repo_command: BTreeMap::new(),
            author_pictures: true,
            graph_stashes: true,
            log_level: String::new(),
            forge_hosts: BTreeMap::new(),
            offer_reports: true,
            check_updates: true,
            ask_at_startup: true,
            release_channel: String::new(),
            support_requests: false,
            support_commits: false,
            zoom: default_zoom(),
        }
    }
}

/// Read the settings; ones that are not saved keep their defaults, and all do when what is
/// saved cannot be read.
pub fn load(db: &Db) -> Settings {
    import(db);
    let rows = db.read(|c| {
        let mut q = c.prepare("SELECT name, value FROM setting")?;
        let rows = q.query_map([], |r| Ok((r.get(0)?, r.get::<_, String>(1)?)))?;
        let mut all = Map::new();
        for row in rows {
            let (name, value) = row?;
            all.insert(name, serde_json::from_str(&value)?);
        }
        carry_over(&mut all);
        Ok(serde_json::from_value(Value::Object(all))?)
    });
    rows.unwrap_or_else(|e| {
        log::warn!("could not read the settings, using the defaults: {e}");
        Settings::default()
    })
}

/// Choices saved under the names they had before Settings › Accessibility: the colour-blind-safe
/// lanes came with shapes, and the text had three sizes.
fn carry_over(all: &mut Map<String, Value>) {
    if all.remove("laneColors").is_some_and(|v| v == "safe") {
        all.entry("colorVision").or_insert("universal".into());
        all.entry("laneShapes").or_insert(true.into());
    }
    let scale = match all.remove("textSize").as_ref().and_then(Value::as_str) {
        Some("large") => 113,
        Some("larger") => 125,
        _ => 0,
    };
    if scale > 0 {
        all.entry("textScale").or_insert(scale.into());
    }
    // From before these followed the system: what is not the usual was picked by hand.
    if !all.contains_key("ownDisplay") {
        let usual = [("colorVision", "usual".into()), ("laneShapes", false.into()), ("highContrast", false.into()), ("textScale", 100.into())];
        let own: Vec<Value> = usual
            .iter()
            .filter(|(name, value): &&(&str, Value)| all.get(*name).is_some_and(|v| v != value))
            .map(|(name, _)| (*name).into())
            .collect();
        all.insert("ownDisplay".into(), own.into());
    }
}

/// Read `settings.json`, from before the store. One that is not valid counts as none.
fn import(db: &Db) {
    if let Err(e) = db.import("settings.json", |tx, all| write(tx, &all)) {
        log::warn!("the settings from before were not taken over: {e}");
    }
}

/// Make these the only settings that are saved.
fn write(tx: &Transaction, all: &Map<String, Value>) -> Result<(), Problem> {
    tx.execute("DELETE FROM setting", [])?;
    let mut q = tx.prepare("INSERT INTO setting (name, value) VALUES (?1, ?2)")?;
    for (name, value) in all {
        q.execute((name, value.to_string()))?;
    }
    Ok(())
}

/// Validate and write the settings, dropping empty per-repo overrides. Returns what was saved.
pub fn save(db: &Db, s: &Settings) -> Result<Settings, String> {
    if !(1..=3650).contains(&s.stale_days) {
        return Err("Stale age must be between 1 and 3650 days.".into());
    }
    if s.fetch_minutes > 1440 {
        return Err("Fetch interval must be between 0 and 1440 minutes.".into());
    }
    if s.archive_days > 3650 {
        return Err("Archive days must be between 0 and 3650.".into());
    }
    if !["system", "light", "dark"].contains(&s.theme.as_str()) {
        return Err(format!("Unknown theme \"{}\".", s.theme));
    }
    if !PALETTES.contains(&s.palette.as_str()) {
        return Err(format!("Unknown palette \"{}\".", s.palette));
    }
    if !COLOR_VISIONS.contains(&s.color_vision.as_str()) {
        return Err(format!("Unknown colours \"{}\".", s.color_vision));
    }
    if !(80..=200).contains(&s.text_scale) {
        return Err("Text size must be between 80 and 200 percent.".into());
    }
    if !["compact", "normal", "comfortable"].contains(&s.density.as_str()) {
        return Err(format!("Unknown density \"{}\".", s.density));
    }
    if !s.log_level.is_empty() && crate::core::logging::parse_level(&s.log_level).is_none() {
        return Err(format!("Unknown log level \"{}\".", s.log_level));
    }
    if !["", "pre", "stable"].contains(&s.release_channel.as_str()) {
        return Err(format!("Unknown release channel \"{}\".", s.release_channel));
    }
    let mut s = s.clone();
    // Drop overrides without a usable IDE, and branching rules left at their defaults.
    s.repo_ide.retain(|_, c| !c.id.is_empty());
    s.repo_command.retain(|_, c| !c.trim().is_empty());
    s.repo_branching.retain(|_, b| !b.is_default());
    if let Some(p) = s.repo_branching.values().find_map(branching::problem) {
        return Err(p);
    }
    s.forge_hosts = clean_hosts(&s.forge_hosts)?;
    import(db);
    let Value::Object(all) = serde_json::to_value(&s).map_err(|e| e.to_string())? else {
        unreachable!("settings are a struct");
    };
    db.change(|tx| write(tx, &all))?;
    Ok(s)
}

/// Host rules with lower-case host names, empty rows dropped; an odd host or kind is refused.
fn clean_hosts(rules: &BTreeMap<String, String>) -> Result<BTreeMap<String, String>, String> {
    let mut out = BTreeMap::new();
    for (host, kind) in rules {
        let host = host.trim().trim_start_matches("https://").trim_end_matches('/').to_lowercase();
        if host.is_empty() {
            continue;
        }
        if host.contains(['/', '@', ' ']) {
            return Err(format!("\"{host}\" is not a host name."));
        }
        let kind = kind.trim().to_lowercase();
        if !["github", "gitlab", "gitea"].contains(&kind.as_str()) {
            return Err(format!("Choose GitHub, GitLab or Gitea for {host}."));
        }
        out.insert(host, kind);
    }
    Ok(out)
}

/// Whether two repo paths name the same folder (slashes and a trailing slash ignored; case
/// ignored on Windows).
fn same_path(a: &str, b: &str) -> bool {
    let norm = |p: &str| p.replace('\\', "/").trim_end_matches('/').to_string();
    if cfg!(windows) {
        norm(a).eq_ignore_ascii_case(&norm(b))
    } else {
        norm(a) == norm(b)
    }
}

/// Where the IDE for a repo comes from.
#[derive(Serialize, Debug, Clone, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct ResolvedIde {
    /// The IDE to use; None when nothing is chosen or installed.
    pub choice: Option<IdeChoice>,
    /// `repo`, `default` or `detected`; `none` when nothing is installed or chosen.
    pub source: String,
}

/// The IDE for `repo`: its own override, else the global choice, else the first detected IDE.
pub fn resolve(s: &Settings, repo: &str, detected: &[ide::Ide]) -> ResolvedIde {
    if let Some((_, c)) = s.repo_ide.iter().find(|(k, _)| same_path(k, repo)) {
        return ResolvedIde {
            choice: Some(c.clone()),
            source: "repo".into(),
        };
    }
    if let Some(c) = &s.ide {
        return ResolvedIde {
            choice: Some(c.clone()),
            source: "default".into(),
        };
    }
    match ide::fallback(detected) {
        Some(c) => ResolvedIde {
            choice: Some(c),
            source: "detected".into(),
        },
        None => ResolvedIde {
            choice: None,
            source: "none".into(),
        },
    }
}

#[cfg(test)]
mod tests {
    use std::fs;

    use super::*;

    fn choice(id: &str) -> IdeChoice {
        IdeChoice {
            id: id.into(),
            name: id.into(),
            path: Some(format!("{id}.exe")),
            command: None,
        }
    }

    #[test]
    fn every_kind_of_server_that_settings_offers_can_be_saved() {
        let rules = |kind: &str| BTreeMap::from([("https://Git.Example.org/".to_string(), kind.to_string())]);
        for kind in ["github", "gitlab", "gitea"] {
            assert_eq!(clean_hosts(&rules(kind)).unwrap(), BTreeMap::from([("git.example.org".into(), kind.into())]));
        }
        assert!(clean_hosts(&rules("svn")).is_err());
    }

    #[test]
    fn mentioning_the_app_starts_off() {
        let s: Settings = serde_json::from_str("{}").unwrap();
        assert!(!s.support_requests && !s.support_commits);
    }

    #[test]
    fn older_colours_and_text_sizes_are_kept() {
        let mut all = Map::new();
        all.insert("laneColors".into(), "safe".into());
        all.insert("textSize".into(), "larger".into());
        carry_over(&mut all);
        let s: Settings = serde_json::from_value(Value::Object(all)).unwrap();
        assert_eq!((s.color_vision.as_str(), s.lane_shapes, s.text_scale), ("universal", true, 125));
        assert_eq!(s.own_display, ["colorVision", "laneShapes", "textScale"]);

        // A newer choice wins.
        let mut all = Map::new();
        all.insert("laneColors".into(), "safe".into());
        all.insert("colorVision".into(), "mono".into());
        carry_over(&mut all);
        assert_eq!(all["colorVision"], "mono");
    }

    #[test]
    fn defaults_save_and_resolve() {
        let dir = std::env::temp_dir().join(format!("gm-settings-{}", std::process::id()));
        let _ = fs::remove_dir_all(&dir);
        let s = load(&Db::app(&dir));
        assert_eq!(s, Settings::default());
        // The file from before the store is taken over; missing keys keep their defaults.
        fs::create_dir_all(&dir).unwrap();
        fs::write(dir.join("settings.json"), r#"{"staleDays": 30}"#).unwrap();
        let db = Db::app(&dir);
        let s = load(&db);
        assert_eq!((s.stale_days, s.refresh_on_focus), (30, true));

        let mut s = Settings::default();
        assert!(
            save(
                &db,
                &Settings {
                    stale_days: 0,
                    ..s.clone()
                }
            )
            .is_err()
        );
        let blue = Settings {
            theme: "blue".into(),
            ..s.clone()
        };
        assert!(save(&db, &blue).is_err());
        let neon = Settings {
            palette: "neon".into(),
            ..s.clone()
        };
        assert!(save(&db, &neon).is_err());
        for wrong in [
            Settings {
                color_vision: "sepia".into(),
                ..s.clone()
            },
            Settings {
                text_scale: 500,
                ..s.clone()
            },
            Settings {
                density: "loose".into(),
                ..s.clone()
            },
        ] {
            assert!(save(&db, &wrong).is_err());
        }
        let loud = Settings {
            log_level: "loud".into(),
            ..s.clone()
        };
        assert!(save(&db, &loud).is_err());
        assert_eq!(load(&db).theme, "system");
        assert_eq!(load(&db).palette, "classic");
        s.ide = Some(choice("vscode"));
        s.repo_ide.insert("C:/work/card".into(), choice("webstorm"));
        save(&db, &s).unwrap();
        let s = load(&db);
        let detected = vec![ide::Ide {
            id: "zed".into(),
            name: "Zed".into(),
            kind: ide::Kind::Zed,
            version: None,
            path: "zed.exe".into(),
        }];
        let r = resolve(
            &s,
            if cfg!(windows) {
                r"C:\Work\card\"
            } else {
                "C:/work/card/"
            },
            &detected,
        );
        assert_eq!(
            (r.source.as_str(), r.choice.unwrap().id.as_str()),
            ("repo", "webstorm")
        );
        let r = resolve(&s, "C:/work/other", &detected);
        assert_eq!(
            (r.source.as_str(), r.choice.unwrap().id.as_str()),
            ("default", "vscode")
        );
        let r = resolve(&Settings::default(), "C:/work/other", &detected);
        assert_eq!(
            (r.source.as_str(), r.choice.unwrap().id.as_str()),
            ("detected", "zed")
        );
        assert_eq!(resolve(&Settings::default(), "x", &[]).source, "none");
        let _ = fs::remove_dir_all(&dir);
    }
}
