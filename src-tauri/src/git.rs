//! Thin wrapper around the git CLI. Every repository operation goes through here.

use std::io::Write;
use std::path::Path;
use std::process::{Command, Stdio};

fn command(repo: &Path, args: &[&str]) -> Command {
    let mut cmd = Command::new("git");
    cmd.arg("-C")
        .arg(repo)
        .args([
            "-c",
            "core.quotepath=false",
            "-c",
            "color.ui=never",
            "-c",
            "diff.noprefix=false",
            "-c",
            "diff.mnemonicPrefix=false",
        ])
        .args(args)
        // Never block on a terminal prompt; credential helpers with a GUI still work.
        .env("GIT_TERMINAL_PROMPT", "0");
    #[cfg(windows)]
    {
        use std::os::windows::process::CommandExt;
        const CREATE_NO_WINDOW: u32 = 0x0800_0000;
        cmd.creation_flags(CREATE_NO_WINDOW);
    }
    cmd
}

fn finish(args: &[&str], out: std::process::Output) -> Result<Vec<u8>, String> {
    if out.status.success() {
        Ok(out.stdout)
    } else {
        let err = String::from_utf8_lossy(&out.stderr).trim().to_string();
        Err(if err.is_empty() {
            format!("git {} failed", args.join(" "))
        } else {
            err
        })
    }
}

const SPAWN_ERROR: &str = "Could not run git (is it installed and on PATH?)";

/// Run `git -C <repo> <args>` and return raw stdout, or stderr as the error.
pub fn run_raw(repo: &Path, args: &[&str]) -> Result<Vec<u8>, String> {
    let out = command(repo, args)
        .output()
        .map_err(|e| format!("{SPAWN_ERROR}: {e}"))?;
    finish(args, out)
}

/// Run `git -C <repo> <args>` and return stdout as text, or stderr as the error.
pub fn run(repo: &Path, args: &[&str]) -> Result<String, String> {
    run_raw(repo, args).map(|b| String::from_utf8_lossy(&b).into_owned())
}

/// Run git with extra environment variables (editors for `git rebase -i`). Rebase reports
/// conflicts on stdout, so the error carries stdout and stderr together.
pub fn run_env(repo: &Path, args: &[&str], env: &[(&str, &str)]) -> Result<String, String> {
    let out = command(repo, args)
        .envs(env.iter().copied())
        .output()
        .map_err(|e| format!("{SPAWN_ERROR}: {e}"))?;
    let stdout = String::from_utf8_lossy(&out.stdout).into_owned();
    if out.status.success() {
        Ok(stdout)
    } else {
        let stderr = String::from_utf8_lossy(&out.stderr);
        Err(format!("{}\n{}", stdout.trim(), stderr.trim())
            .trim()
            .to_string())
    }
}

/// Run git with `input` on stdin (patches for `git apply`, messages for `git commit -F -`).
pub fn run_with_input(repo: &Path, args: &[&str], input: &[u8]) -> Result<String, String> {
    run_with_input_env(repo, args, input, &[])
}

/// `run_with_input` with extra environment variables (author identity for `git commit-tree`).
pub fn run_with_input_env(
    repo: &Path,
    args: &[&str],
    input: &[u8],
    env: &[(&str, &str)],
) -> Result<String, String> {
    let mut child = command(repo, args)
        .envs(env.iter().copied())
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .spawn()
        .map_err(|e| format!("{SPAWN_ERROR}: {e}"))?;
    child
        .stdin
        .take()
        .ok_or("no stdin")?
        .write_all(input)
        .map_err(|e| e.to_string())?;
    let out = child.wait_with_output().map_err(|e| e.to_string())?;
    finish(args, out).map(|b| String::from_utf8_lossy(&b).into_owned())
}

/// Run git and return `(exit code, stdout)` without treating a non-zero exit as an error.
/// For commands whose exit code carries meaning, like `git merge-tree` (1 = conflicts).
pub fn run_status(repo: &Path, args: &[&str]) -> Result<(i32, String), String> {
    let out = command(repo, args)
        .output()
        .map_err(|e| format!("{SPAWN_ERROR}: {e}"))?;
    let code = out.status.code().unwrap_or(-1);
    if code > 1 {
        return finish(args, out).map(|_| (code, String::new()));
    }
    Ok((code, String::from_utf8_lossy(&out.stdout).into_owned()))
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
