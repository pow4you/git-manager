//! "Open in" a terminal, the file manager or the file's own application. IDEs are in `ide.rs`. Each takes the path of a file
//! or a folder.

use std::path::{Path, PathBuf};
use std::process::Command;

/// The path with the system's own separators; an error when nothing is there.
fn existing(path: &str) -> Result<PathBuf, String> {
    let native: PathBuf = Path::new(path).components().collect();
    if native.exists() {
        Ok(native)
    } else {
        Err(format!("{path} does not exist."))
    }
}

/// The folder itself, or the folder a file is in.
fn folder_of(path: &Path) -> &Path {
    if path.is_dir() {
        path
    } else {
        path.parent().unwrap_or(path)
    }
}

/// Show a folder in the file manager, or a file selected in its folder.
pub fn folder(path: &str) -> Result<(), String> {
    let path = existing(path)?;
    if path.is_dir() {
        tauri_plugin_opener::open_path(&path, None::<&str>)
    } else {
        tauri_plugin_opener::reveal_item_in_dir(&path)
    }
    .map_err(|e| e.to_string())
}

/// Endings of files that only show or play something. A list of the dangerous ones would never be
/// complete, so any other file is shown in its folder. Left out on purpose: web pages and SVG
/// (scripts), and Office files that can hold macros.
const OPENS: &[&str] = &[
    "png", "jpg", "jpeg", "gif", "webp", "avif", "heic", "bmp", "ico", "icns", "tif", "tiff", "psd", "mp3", "wav",
    "ogg", "oga", "opus", "flac", "m4a", "aac", "aif", "aiff", "mp4", "m4v", "mov", "webm", "mkv", "avi", "pdf", "docx",
    "xlsx", "pptx", "odt", "ods", "odp", "epub", "zip", "ttf", "otf", "txt", "md", "csv", "log",
];

/// Whether the file only shows or plays something when it is opened.
fn harmless(file: &Path) -> bool {
    file.extension()
        .is_some_and(|e| OPENS.contains(&e.to_string_lossy().to_lowercase().as_str()))
}

/// Open a file in the application the system has for it. A file in a repository can be anyone's, so
/// one that is not known to be harmless is shown in its folder instead, and the answer is false.
pub fn file(path: &str) -> Result<bool, String> {
    // Where a link leads is what would be opened.
    let real = existing(path)?.canonicalize().map_err(|e| e.to_string())?;
    if !real.is_file() || !harmless(&real) {
        folder(path)?;
        return Ok(false);
    }
    tauri_plugin_opener::open_path(plain(&real), None::<&str>).map_err(|e| e.to_string())?;
    Ok(true)
}

/// Without the `\\?\` that Windows puts before a resolved path: many applications do not take it.
fn plain(path: &Path) -> PathBuf {
    let text = path.to_string_lossy();
    match text.strip_prefix(r"\\?\") {
        Some(rest) if !rest.starts_with("UNC") => PathBuf::from(rest),
        _ => path.to_path_buf(),
    }
}

/// Open a terminal in a folder, or in the folder a file is in: the first of [`terminals`] that
/// starts.
pub fn terminal(path: &str) -> Result<(), String> {
    let path = existing(path)?;
    let dir = folder_of(&path);
    log::info!("opening a terminal in {}", dir.display());
    let mut last = String::from("none is known for this system");
    for mut cmd in terminals(dir) {
        match cmd.current_dir(dir).spawn() {
            Ok(_) => return Ok(()),
            Err(e) => last = e.to_string(),
        }
    }
    Err(format!("Could not start a terminal: {last}"))
}

/// Windows Terminal, else PowerShell in a console window of its own.
#[cfg(windows)]
fn terminals(_dir: &Path) -> Vec<Command> {
    use std::os::windows::process::CommandExt;
    const CREATE_NO_WINDOW: u32 = 0x0800_0000;
    // Both start in the current folder, so the path needs no quoting (`;` separates commands in wt).
    let mut wt = Command::new("wt.exe");
    wt.args(["-d", "."]);
    // Only cmd's own console is hidden: `start` gives PowerShell a new one.
    let mut powershell = Command::new("cmd");
    powershell
        .args(["/C", "start", "powershell.exe"])
        .creation_flags(CREATE_NO_WINDOW);
    vec![wt, powershell]
}

/// The Terminal app.
#[cfg(target_os = "macos")]
fn terminals(dir: &Path) -> Vec<Command> {
    let mut open = Command::new("open");
    open.args(["-a", "Terminal"]).arg(dir);
    vec![open]
}

/// The system's default terminal where there is one, else the common ones.
#[cfg(all(unix, not(target_os = "macos")))]
fn terminals(_dir: &Path) -> Vec<Command> {
    ["x-terminal-emulator", "gnome-terminal", "konsole", "xterm"]
        .into_iter()
        .map(Command::new)
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn only_harmless_files_open() {
        for name in ["photo.png", "PHOTO.JPG", "report.docx", "song.wav", "paper.v2.pdf"] {
            assert!(harmless(Path::new(name)), "{name}");
        }
        for name in [
            "a.exe", "photo.png.bat", "a.exe. ", "photo.png ", "x.command", "x.desktop", "x.lnk", "x.docm", "x.svg", "x.html",
            "x.ipa", "tool", ".png", "x.unknown",
        ] {
            assert!(!harmless(Path::new(name)), "{name}");
        }
    }

    #[test]
    fn a_file_stands_for_its_folder() {
        let dir = Path::new(env!("CARGO_MANIFEST_DIR"));
        assert_eq!(folder_of(dir), dir);
        assert_eq!(folder_of(&dir.join("Cargo.toml")), dir);
    }
}
