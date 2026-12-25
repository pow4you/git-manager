//! "Open in `<IDE>`": find installed IDEs and editors, and open a repo or a file at a line.
//!
//! Detection looks in the usual install folders (Program Files, JetBrains Toolbox, per-user
//! `Programs` on Windows; `/Applications` on macOS) and on PATH. Each IDE kind knows how to open
//! a project, a file and a file at a line. A custom command with `{repo}`, `{file}` and `{line}`
//! placeholders covers everything else.

use std::env;
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};
use std::sync::Mutex;
use std::time::{Duration, Instant};

use serde::{Deserialize, Serialize};

use crate::core::repo_ctx::RepoCtx;

/// How an IDE is started and told which file and line to open.
#[derive(Serialize, Deserialize, Debug, Clone, Copy, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
pub enum Kind {
    /// IntelliJ-based IDEs (WebStorm, IDEA, …): `--line N file`.
    JetBrains,
    /// Visual Studio Code and its forks: `--goto file:line`.
    VsCode,
    /// Zed: `file:line`.
    Zed,
    /// Sublime Text: `file:line`.
    Sublime,
    /// A command line the user wrote, with placeholders.
    Custom,
}

/// An IDE found on this machine.
#[derive(Serialize, Debug, Clone, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct Ide {
    /// Stable id such as `webstorm`, `idea`, `vscode`.
    pub id: String,
    /// The product name, e.g. "WebStorm".
    pub name: String,
    /// How it is started.
    pub kind: Kind,
    /// The installed version, when it can be read.
    pub version: Option<String>,
    /// The launcher.
    pub path: String,
}

/// The IDE chosen in Settings (globally or for one repo).
#[derive(Serialize, Deserialize, Debug, Clone, PartialEq, Default)]
#[serde(rename_all = "camelCase")]
pub struct IdeChoice {
    /// The product id (`webstorm`, `vscode`, …) or `custom`.
    pub id: String,
    /// Shown on the buttons ("Open in WebStorm").
    pub name: String,
    /// Launcher of a detected IDE.
    #[serde(default)]
    pub path: Option<String>,
    /// For `custom`: the command line with placeholders.
    #[serde(default)]
    pub command: Option<String>,
}

/// An IDE product the detection knows, and where it installs itself on each system.
struct Product {
    /// Stable id, e.g. `webstorm`.
    id: &'static str,
    /// Product name.
    name: &'static str,
    /// How it is started.
    kind: Kind,
    /// Folder name prefixes (Program Files, Toolbox) and the launcher inside `bin`.
    folders: &'static [&'static str],
    /// The Windows launcher inside the install folder's `bin`.
    win_exe: &'static str,
    /// Command names on PATH (Toolbox scripts, Linux launchers, macOS shell scripts).
    path_names: &'static [&'static str],
    /// The macOS app bundle name.
    mac_app: &'static str,
    /// The macOS launcher inside the bundle.
    mac_bin: &'static str,
}

/// Every IDE the detection looks for.
const PRODUCTS: &[Product] = &[
    Product {
        id: "webstorm",
        name: "WebStorm",
        kind: Kind::JetBrains,
        folders: &["WebStorm"],
        win_exe: "webstorm64.exe",
        path_names: &["webstorm64.exe", "webstorm.cmd", "webstorm"],
        mac_app: "WebStorm.app",
        mac_bin: "Contents/MacOS/webstorm",
    },
    Product {
        id: "idea",
        name: "IntelliJ IDEA",
        kind: Kind::JetBrains,
        folders: &["IntelliJ IDEA"],
        win_exe: "idea64.exe",
        path_names: &["idea64.exe", "idea.cmd", "idea"],
        mac_app: "IntelliJ IDEA.app",
        mac_bin: "Contents/MacOS/idea",
    },
    Product {
        id: "pycharm",
        name: "PyCharm",
        kind: Kind::JetBrains,
        folders: &["PyCharm"],
        win_exe: "pycharm64.exe",
        path_names: &["pycharm64.exe", "pycharm.cmd", "pycharm"],
        mac_app: "PyCharm.app",
        mac_bin: "Contents/MacOS/pycharm",
    },
    Product {
        id: "rustrover",
        name: "RustRover",
        kind: Kind::JetBrains,
        folders: &["RustRover"],
        win_exe: "rustrover64.exe",
        path_names: &["rustrover64.exe", "rustrover.cmd", "rustrover"],
        mac_app: "RustRover.app",
        mac_bin: "Contents/MacOS/rustrover",
    },
    Product {
        id: "phpstorm",
        name: "PhpStorm",
        kind: Kind::JetBrains,
        folders: &["PhpStorm"],
        win_exe: "phpstorm64.exe",
        path_names: &["phpstorm64.exe", "phpstorm.cmd", "phpstorm"],
        mac_app: "PhpStorm.app",
        mac_bin: "Contents/MacOS/phpstorm",
    },
    Product {
        id: "goland",
        name: "GoLand",
        kind: Kind::JetBrains,
        folders: &["GoLand"],
        win_exe: "goland64.exe",
        path_names: &["goland64.exe", "goland.cmd", "goland"],
        mac_app: "GoLand.app",
        mac_bin: "Contents/MacOS/goland",
    },
    Product {
        id: "clion",
        name: "CLion",
        kind: Kind::JetBrains,
        folders: &["CLion"],
        win_exe: "clion64.exe",
        path_names: &["clion64.exe", "clion.cmd", "clion"],
        mac_app: "CLion.app",
        mac_bin: "Contents/MacOS/clion",
    },
    Product {
        id: "rider",
        name: "Rider",
        kind: Kind::JetBrains,
        folders: &["JetBrains Rider", "Rider"],
        win_exe: "rider64.exe",
        path_names: &["rider64.exe", "rider.cmd", "rider"],
        mac_app: "Rider.app",
        mac_bin: "Contents/MacOS/rider",
    },
    Product {
        id: "vscode",
        name: "VS Code",
        kind: Kind::VsCode,
        folders: &["Microsoft VS Code"],
        win_exe: "Code.exe",
        path_names: &["code.cmd", "code"],
        mac_app: "Visual Studio Code.app",
        mac_bin: "Contents/Resources/app/bin/code",
    },
    Product {
        id: "cursor",
        name: "Cursor",
        kind: Kind::VsCode,
        folders: &["cursor", "Cursor"],
        win_exe: "Cursor.exe",
        path_names: &["cursor.cmd", "cursor"],
        mac_app: "Cursor.app",
        mac_bin: "Contents/Resources/app/bin/cursor",
    },
    Product {
        id: "zed",
        name: "Zed",
        kind: Kind::Zed,
        folders: &["Zed"],
        win_exe: "zed.exe",
        path_names: &["zed.exe", "zed", "zeditor"],
        mac_app: "Zed.app",
        mac_bin: "Contents/MacOS/cli",
    },
    Product {
        id: "sublime",
        name: "Sublime Text",
        kind: Kind::Sublime,
        folders: &["Sublime Text"],
        win_exe: "subl.exe",
        path_names: &["subl.exe", "subl"],
        mac_app: "Sublime Text.app",
        mac_bin: "Contents/SharedSupport/bin/subl",
    },
];

/// Where to look. Separate from the real environment so tests can point it at a temp folder.
pub struct Places {
    /// Folders that contain one folder per installed app (Program Files, %LOCALAPPDATA%\Programs).
    pub app_roots: Vec<PathBuf>,
    /// JetBrains Toolbox app folders (`...\Toolbox\apps`), searched a few levels deep.
    pub toolbox_roots: Vec<PathBuf>,
    /// The folders on PATH.
    pub path_dirs: Vec<PathBuf>,
    /// Folders that hold macOS app bundles.
    pub mac_apps: Vec<PathBuf>,
}

impl Places {
    /// The real places on this machine.
    pub fn system() -> Places {
        let mut p = Places {
            app_roots: Vec::new(),
            toolbox_roots: Vec::new(),
            path_dirs: env::var_os("PATH")
                .map(|v| env::split_paths(&v).collect())
                .unwrap_or_default(),
            mac_apps: Vec::new(),
        };
        if cfg!(windows) {
            for var in ["ProgramFiles", "ProgramFiles(x86)"] {
                if let Some(pf) = env::var_os(var).map(PathBuf::from) {
                    p.app_roots.push(pf.join("JetBrains"));
                    p.app_roots.push(pf);
                }
            }
            if let Some(local) = env::var_os("LOCALAPPDATA").map(PathBuf::from) {
                p.app_roots.push(local.join("Programs"));
                p.toolbox_roots
                    .push(local.join("JetBrains").join("Toolbox").join("apps"));
                p.path_dirs
                    .push(local.join("JetBrains").join("Toolbox").join("scripts"));
            }
        } else if cfg!(target_os = "macos") {
            p.mac_apps.push(PathBuf::from("/Applications"));
            if let Some(home) = env::var_os("HOME").map(PathBuf::from) {
                p.mac_apps.push(home.join("Applications"));
                p.path_dirs
                    .push(home.join("Library/Application Support/JetBrains/Toolbox/scripts"));
            }
        } else if let Some(home) = env::var_os("HOME").map(PathBuf::from) {
            p.path_dirs
                .push(home.join(".local/share/JetBrains/Toolbox/scripts"));
            p.toolbox_roots
                .push(home.join(".local/share/JetBrains/Toolbox/apps"));
            p.path_dirs.push(PathBuf::from("/snap/bin"));
        }
        p
    }
}

/// `version` from a JetBrains `product-info.json` or a VS Code style `package.json`.
fn version_near(launcher: &Path) -> Option<String> {
    let mut dir = launcher.parent();
    for _ in 0..4 {
        let d = dir?;
        let mut candidates = vec![
            d.join("product-info.json"),
            d.join("Resources").join("product-info.json"),
            d.join("resources").join("app").join("package.json"),
        ];
        // Newer VS Code builds keep their resources in a folder named after the commit.
        candidates.extend(
            children(d)
                .into_iter()
                .map(|c| c.join("resources").join("app").join("package.json")),
        );
        for candidate in candidates {
            if let Ok(text) = std::fs::read_to_string(&candidate)
                && let Ok(v) = serde_json::from_str::<serde_json::Value>(&text)
                && let Some(ver) = v["version"].as_str()
            {
                return Some(ver.to_string());
            }
        }
        dir = d.parent();
    }
    None
}

/// A folder's entries, sorted; empty when it cannot be read.
fn children(dir: &Path) -> Vec<PathBuf> {
    let mut out: Vec<PathBuf> = std::fs::read_dir(dir)
        .map(|r| r.filter_map(|e| e.ok()).map(|e| e.path()).collect())
        .unwrap_or_default();
    out.sort();
    out
}

/// Whether a path's file name starts with any of the prefixes, case ignored.
fn starts_with_any(path: &Path, prefixes: &[&str]) -> bool {
    let name = path
        .file_name()
        .map(|n| n.to_string_lossy().to_lowercase())
        .unwrap_or_default();
    prefixes.iter().any(|p| name.starts_with(&p.to_lowercase()))
}

/// Launchers of one product, newest install folder last.
fn find_product(p: &Product, places: &Places) -> Vec<PathBuf> {
    let mut found = Vec::new();
    let exe_in = |dir: &Path| -> Option<PathBuf> {
        [dir.join("bin").join(p.win_exe), dir.join(p.win_exe)]
            .into_iter()
            .find(|f| f.is_file())
    };
    for root in &places.app_roots {
        for dir in children(root) {
            if starts_with_any(&dir, p.folders)
                && let Some(exe) = exe_in(&dir)
            {
                found.push(exe);
            }
        }
    }
    // Toolbox: apps/<Product>/<channel>/<build>/bin/<exe>, or apps/<product> for Toolbox 2.
    for root in &places.toolbox_roots {
        for product_dir in children(root) {
            if !starts_with_any(&product_dir, p.folders) {
                continue;
            }
            let mut stack = vec![(product_dir, 0)];
            while let Some((dir, depth)) = stack.pop() {
                if let Some(exe) = exe_in(&dir) {
                    found.push(exe);
                } else if depth < 3 {
                    stack.extend(children(&dir).into_iter().map(|c| (c, depth + 1)));
                }
            }
        }
    }
    for app_dir in &places.mac_apps {
        let bin = app_dir.join(p.mac_app).join(p.mac_bin);
        if bin.is_file() {
            found.push(bin);
        }
    }
    if found.is_empty() {
        for dir in &places.path_dirs {
            if let Some(f) = p
                .path_names
                .iter()
                .map(|n| dir.join(n))
                .find(|f| f.is_file())
            {
                found.push(f);
                break;
            }
        }
    }
    found
}

/// The IDEs installed in `places`, the newest version of each product.
pub fn detect_in(places: &Places) -> Vec<Ide> {
    let mut out = Vec::new();
    for p in PRODUCTS {
        let found = find_product(p, places);
        // One entry per product: the newest version found.
        let best = found
            .into_iter()
            .map(|f| (version_near(&f), f))
            .max_by(|a, b| compare_versions(a.0.as_deref(), b.0.as_deref()));
        if let Some((version, path)) = best {
            out.push(Ide {
                id: p.id.to_string(),
                name: p.name.to_string(),
                kind: p.kind,
                version,
                path: path.to_string_lossy().into_owned(),
            });
        }
    }
    out
}

/// Compare version strings by their numeric parts.
fn compare_versions(a: Option<&str>, b: Option<&str>) -> std::cmp::Ordering {
    let parts = |v: Option<&str>| -> Vec<u64> {
        v.unwrap_or("")
            .split(|c: char| !c.is_ascii_digit())
            .filter_map(|x| x.parse().ok())
            .collect()
    };
    parts(a).cmp(&parts(b))
}

/// The session's detection result; None until the first detection.
#[derive(Default)]
struct Detected(Mutex<Option<Vec<Ide>>>);

/// Installed IDEs, cached for the session; `rescan` looks again.
pub fn detect(ctx: &RepoCtx, rescan: bool) -> Vec<Ide> {
    let detected = ctx.shared::<Detected>();
    let mut c = detected.0.lock().unwrap();
    if rescan || c.is_none() {
        *c = Some(detect_in(&Places::system()));
    }
    c.clone().unwrap_or_default()
}

/// The kind of a chosen IDE, from its product id.
fn kind_of(choice: &IdeChoice) -> Kind {
    if choice.id == "custom" {
        return Kind::Custom;
    }
    PRODUCTS
        .iter()
        .find(|p| p.id == choice.id)
        .map(|p| p.kind)
        .unwrap_or(Kind::JetBrains)
}

/// Split a command line into words; double quotes group words with spaces.
pub fn split_command(cmd: &str) -> Vec<String> {
    let mut words = Vec::new();
    let mut cur = String::new();
    let mut quoted = false;
    let mut has = false;
    for c in cmd.chars() {
        match c {
            '"' => {
                quoted = !quoted;
                has = true;
            }
            c if c.is_whitespace() && !quoted => {
                if has {
                    words.push(std::mem::take(&mut cur));
                    has = false;
                }
            }
            c => {
                cur.push(c);
                has = true;
            }
        }
    }
    if has {
        words.push(cur);
    }
    words
}

/// Program and arguments to open `repo`, or `file` (absolute) at `line` inside it.
pub fn command_for(
    choice: &IdeChoice,
    repo: &str,
    file: Option<&str>,
    line: Option<u32>,
) -> Result<(String, Vec<String>), String> {
    let kind = kind_of(choice);
    if kind == Kind::Custom {
        let template = choice
            .command
            .as_deref()
            .filter(|c| !c.trim().is_empty())
            .ok_or("The custom IDE command is empty. Set it in Settings.")?;
        let words = split_command(template);
        let mut out: Vec<String> = Vec::new();
        for (i, w) in words.iter().enumerate() {
            let needs_file = w.contains("{file}") || w.contains("{line}");
            if needs_file && file.is_none() {
                // Without a file, drop the word and a flag right before it (e.g. `-g {file}:{line}`).
                if i > 0 && words[i - 1].starts_with('-') && out.last() == Some(&words[i - 1]) {
                    out.pop();
                }
                continue;
            }
            out.push(
                w.replace("{repo}", repo)
                    .replace("{file}", file.unwrap_or(""))
                    .replace("{line}", &line.unwrap_or(1).to_string()),
            );
        }
        if out.is_empty() {
            return Err("The custom IDE command is empty. Set it in Settings.".into());
        }
        let program = out.remove(0);
        return Ok((program, out));
    }
    let program = choice
        .path
        .clone()
        .filter(|p| !p.is_empty())
        .ok_or(format!(
            "No launcher is set for {}. Choose it again in Settings.",
            choice.name
        ))?;
    let mut args = vec![repo.to_string()];
    if let Some(f) = file {
        match (kind, line) {
            (Kind::JetBrains, Some(l)) => {
                args.extend(["--line".to_string(), l.to_string(), f.to_string()]);
            }
            (Kind::VsCode, Some(l)) => args.extend(["-g".to_string(), format!("{f}:{l}")]),
            (Kind::Zed | Kind::Sublime, Some(l)) => args.push(format!("{f}:{l}")),
            _ => args.push(f.to_string()),
        }
    }
    Ok((program, args))
}

/// The folder an IDE opens for `path`: the repository or worktree it is in (the nearest folder
/// with a `.git`), else the path itself.
pub fn project_of(path: &Path) -> &Path {
    path.ancestors()
        .find(|dir| dir.join(".git").exists())
        .unwrap_or(path)
}

/// Start an IDE without a console window, its output discarded.
fn spawn(program: &str, args: &[String]) -> Result<std::process::Child, String> {
    log::info!("starting {program} {}", crate::core::redact::secrets(&args.join(" ")));
    // Also a `.cmd` or `.bat` launcher: the standard library then quotes each argument for cmd, so
    // that `&` or `%` in a file's name stays part of the name. Through `cmd /C` it would not be.
    let mut cmd = Command::new(program);
    cmd.args(args)
        .stdin(Stdio::null())
        .stdout(Stdio::null())
        .stderr(Stdio::null());
    #[cfg(windows)]
    {
        use std::os::windows::process::CommandExt;
        const CREATE_NO_WINDOW: u32 = 0x0800_0000;
        cmd.creation_flags(CREATE_NO_WINDOW);
    }
    cmd.spawn().map_err(|e| {
        let e = format!("Could not start {program}: {e}");
        log::warn!("{e}");
        e
    })
}

/// Open the repo (and a file in it) in the chosen IDE. Waits briefly so a launcher that fails
/// right away (wrong path, IDE not responding) is reported instead of silently ignored.
pub fn open(
    choice: &IdeChoice,
    repo: &str,
    file: Option<&str>,
    line: Option<u32>,
) -> Result<(), String> {
    let file = file.map(|f| Path::new(repo).join(f).to_string_lossy().into_owned());
    let (program, args) = command_for(choice, repo, file.as_deref(), line)?;
    let mut child = spawn(&program, &args)?;
    let start = Instant::now();
    while start.elapsed() < Duration::from_millis(2000) {
        match child.try_wait() {
            Ok(Some(status)) if !status.success() => {
                return Err(format!(
                    "{} stopped right after starting (exit code {}). If it is already open, it may be busy or showing a dialog; try again.",
                    choice.name,
                    status.code().map_or("unknown".into(), |c| c.to_string())
                ));
            }
            Ok(Some(_)) => return Ok(()),
            Ok(None) => std::thread::sleep(Duration::from_millis(100)),
            Err(e) => return Err(e.to_string()),
        }
    }
    Ok(())
}

/// The choice used when nothing is set: WebStorm if installed, else the first IDE found.
pub fn fallback(detected: &[Ide]) -> Option<IdeChoice> {
    detected
        .iter()
        .find(|i| i.id == "webstorm")
        .or_else(|| detected.first())
        .map(|i| IdeChoice {
            id: i.id.clone(),
            name: i.name.clone(),
            path: Some(i.path.clone()),
            command: None,
        })
}

#[cfg(test)]
mod tests {
    use super::*;

    fn choice(id: &str, path: &str) -> IdeChoice {
        IdeChoice {
            id: id.into(),
            name: id.into(),
            path: Some(path.into()),
            command: None,
        }
    }

    #[test]
    fn arguments_per_kind() {
        let ws = choice("webstorm", "ws.exe");
        assert_eq!(command_for(&ws, "R", None, None).unwrap().1, ["R"]);
        assert_eq!(
            command_for(&ws, "R", Some("R/a.ts"), Some(12)).unwrap().1,
            ["R", "--line", "12", "R/a.ts"]
        );
        assert_eq!(
            command_for(&ws, "R", Some("R/a.ts"), None).unwrap().1,
            ["R", "R/a.ts"]
        );
        let code = choice("vscode", "Code.exe");
        assert_eq!(
            command_for(&code, "R", Some("R/a.ts"), Some(3)).unwrap().1,
            ["R", "-g", "R/a.ts:3"]
        );
        let zed = choice("zed", "zed.exe");
        assert_eq!(
            command_for(&zed, "R", Some("R/a.ts"), Some(3)).unwrap().1,
            ["R", "R/a.ts:3"]
        );
        let mut none = choice("webstorm", "");
        none.path = None;
        assert!(command_for(&none, "R", None, None).is_err());
    }

    #[test]
    fn custom_commands_fill_placeholders() {
        let c = IdeChoice {
            id: "custom".into(),
            name: "Helix".into(),
            path: None,
            command: Some(r#""C:\Tools\my editor.exe" --project {repo} -g {file}:{line}"#.into()),
        };
        let (prog, args) = command_for(&c, "C:/r", Some("C:/r/a.ts"), Some(7)).unwrap();
        assert_eq!(prog, r"C:\Tools\my editor.exe");
        assert_eq!(args, ["--project", "C:/r", "-g", "C:/r/a.ts:7"]);
        // Without a file, the file argument and its flag are left out.
        let (_, args) = command_for(&c, "C:/r", None, None).unwrap();
        assert_eq!(args, ["--project", "C:/r"]);
        let empty = IdeChoice {
            command: Some("  ".into()),
            ..c
        };
        assert!(command_for(&empty, "C:/r", None, None).is_err());
    }

    #[test]
    fn detects_installs_and_picks_the_newest() {
        let root = std::env::temp_dir().join(format!("gm-ide-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&root);
        let jb = root.join("pf").join("JetBrains");
        for (dir, ver) in [
            ("WebStorm 2025.3.1", "2025.3.1"),
            ("WebStorm 2026.2.3", "2026.2.3"),
        ] {
            let bin = jb.join(dir).join("bin");
            std::fs::create_dir_all(&bin).unwrap();
            std::fs::write(bin.join("webstorm64.exe"), "").unwrap();
            std::fs::write(
                jb.join(dir).join("product-info.json"),
                format!(r#"{{"name":"WebStorm","version":"{ver}"}}"#),
            )
            .unwrap();
        }
        let code = root.join("local").join("Microsoft VS Code");
        std::fs::create_dir_all(code.join("resources").join("app")).unwrap();
        std::fs::write(code.join("Code.exe"), "").unwrap();
        std::fs::write(
            code.join("resources").join("app").join("package.json"),
            r#"{"version":"1.107.0"}"#,
        )
        .unwrap();
        let tb = root
            .join("toolbox")
            .join("PyCharm")
            .join("ch-0")
            .join("252.1")
            .join("bin");
        std::fs::create_dir_all(&tb).unwrap();
        std::fs::write(tb.join("pycharm64.exe"), "").unwrap();
        let path_dir = root.join("path");
        std::fs::create_dir_all(&path_dir).unwrap();
        std::fs::write(path_dir.join("subl"), "").unwrap();

        let found = detect_in(&Places {
            app_roots: vec![jb.clone(), root.join("local")],
            toolbox_roots: vec![root.join("toolbox")],
            path_dirs: vec![path_dir],
            mac_apps: vec![],
        });
        let ids: Vec<&str> = found.iter().map(|i| i.id.as_str()).collect();
        assert_eq!(ids, ["webstorm", "pycharm", "vscode", "sublime"]);
        assert_eq!(found[0].version.as_deref(), Some("2026.2.3"));
        assert!(found[0].path.contains("WebStorm 2026.2.3"));
        assert_eq!(found[2].version.as_deref(), Some("1.107.0"));
        assert_eq!(fallback(&found).unwrap().id, "webstorm");
        let _ = std::fs::remove_dir_all(&root);
    }

    #[test]
    fn a_file_opens_in_the_repository_it_is_in() {
        let root = std::env::temp_dir().join(format!("gm-project-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&root);
        let (repo, linked) = (root.join("repo"), root.join("linked"));
        std::fs::create_dir_all(repo.join(".git")).unwrap();
        // A worktree's `.git` is a file.
        std::fs::create_dir_all(&linked).unwrap();
        std::fs::write(linked.join(".git"), "gitdir: x").unwrap();
        assert_eq!(project_of(&repo), repo);
        assert_eq!(project_of(&repo.join("src").join("a.ts")), repo);
        assert_eq!(project_of(&linked.join("a.ts")), linked);
        let _ = std::fs::remove_dir_all(&root);
    }

    /// Launchers such as VS Code's are batch files, which cmd reads.
    #[cfg(windows)]
    #[test]
    fn a_file_name_is_no_command_for_a_batch_launcher() {
        let dir = std::env::temp_dir().join(format!("gm-ide-cmd-{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        let (launcher, made) = (dir.join("code.cmd"), dir.join("PWNED"));
        std::fs::write(&launcher, "@exit /b 0\r\n").unwrap();
        for name in ["a&type nul>PWNED", "a\"&type nul>PWNED", "a|type nul>PWNED", "%CD%&type nul>PWNED"] {
            let arg = name.replace("PWNED", &made.to_string_lossy());
            // Refusing to start is fine too.
            if let Ok(mut child) = spawn(&launcher.to_string_lossy(), &[arg]) {
                child.wait().unwrap();
            }
            assert!(!made.exists(), "{name}");
        }
        std::fs::remove_dir_all(&dir).unwrap();
    }

    #[test]
    fn command_lines_split_on_quotes() {
        assert_eq!(split_command(r#"a "b c" d"#), ["a", "b c", "d"]);
        assert_eq!(split_command(r#"  "" x "#), ["", "x"]);
    }
}

/// `cargo test show_detected_ides -- --ignored --nocapture` lists what this machine has.
#[cfg(test)]
#[test]
#[ignore]
fn show_detected_ides() {
    for i in detect_in(&Places::system()) {
        println!(
            "{:<10} {:<14} {:<12} {}",
            i.id,
            i.name,
            i.version.unwrap_or_default(),
            i.path
        );
    }
}
