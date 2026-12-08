//! Thin wrapper around the git CLI. Every repository operation goes through `run`.

use std::path::Path;
use std::process::Command;

/// Run `git -C <repo> <args>` and return stdout, or stderr as the error.
pub fn run(repo: &Path, args: &[&str]) -> Result<String, String> {
    let mut cmd = Command::new("git");
    cmd.arg("-C")
        .arg(repo)
        .args(["-c", "core.quotepath=false", "-c", "color.ui=never"])
        .args(args)
        // Never block on a terminal prompt; credential helpers with a GUI still work.
        .env("GIT_TERMINAL_PROMPT", "0");
    #[cfg(windows)]
    {
        use std::os::windows::process::CommandExt;
        const CREATE_NO_WINDOW: u32 = 0x0800_0000;
        cmd.creation_flags(CREATE_NO_WINDOW);
    }
    let out = cmd
        .output()
        .map_err(|e| format!("Could not run git (is it installed and on PATH?): {e}"))?;
    if out.status.success() {
        Ok(String::from_utf8_lossy(&out.stdout).into_owned())
    } else {
        let err = String::from_utf8_lossy(&out.stderr).trim().to_string();
        Err(if err.is_empty() {
            format!("git {} failed", args.join(" "))
        } else {
            err
        })
    }
}

/// Like `run`, but a failing command yields `None` instead of an error.
pub fn try_run(repo: &Path, args: &[&str]) -> Option<String> {
    run(repo, args).ok()
}

/// Split git output on a record separator, dropping empty records.
pub fn records(out: &str, sep: char) -> impl Iterator<Item = &str> {
    out.split(sep)
        .map(|r| r.trim_start_matches('\n'))
        .filter(|r| !r.trim().is_empty())
}
