//! "Open in WebStorm": locate the launcher and open a repo, optionally at a file.

use std::env;
use std::path::{Path, PathBuf};
use std::process::Command;

fn on_path(names: &[&str]) -> Option<PathBuf> {
    let path = env::var_os("PATH")?;
    env::split_paths(&path)
        .flat_map(|dir| names.iter().map(move |n| dir.join(n)))
        .find(|p| p.is_file())
}

fn find() -> Option<PathBuf> {
    if let Some(p) = env::var_os("WEBSTORM_PATH")
        .map(PathBuf::from)
        .filter(|p| p.is_file())
    {
        return Some(p);
    }
    if cfg!(windows) {
        if let Some(p) = on_path(&["webstorm64.exe", "webstorm.exe"]) {
            return Some(p);
        }
        // Default install location; pick the newest version.
        let base = Path::new(r"C:\Program Files\JetBrains");
        let mut found: Vec<PathBuf> = std::fs::read_dir(base)
            .ok()?
            .filter_map(|e| e.ok())
            .filter(|e| e.file_name().to_string_lossy().starts_with("WebStorm"))
            .map(|e| e.path().join("bin").join("webstorm64.exe"))
            .filter(|p| p.is_file())
            .collect();
        found.sort();
        found.pop()
    } else {
        on_path(&["webstorm"]).or_else(|| {
            let mac = PathBuf::from("/Applications/WebStorm.app/Contents/MacOS/webstorm");
            mac.is_file().then_some(mac)
        })
    }
}

/// Open `repo` as a project in WebStorm, and `file` (relative to the repo) inside it.
pub fn open(repo: &str, file: Option<&str>) -> Result<(), String> {
    let exe = find().ok_or(
        "WebStorm launcher not found. Add WebStorm's bin folder to PATH or set WEBSTORM_PATH.",
    )?;
    let mut cmd = Command::new(exe);
    cmd.arg(repo);
    if let Some(f) = file {
        cmd.arg(Path::new(repo).join(f));
    }
    cmd.spawn()
        .map_err(|e| format!("Could not start WebStorm: {e}"))?;
    Ok(())
}
