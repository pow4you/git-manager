//! What a partial clone has not downloaded of some commits or of the uncommitted changes, counted
//! without downloading it, and fetched in one go (M44).
//!
//! Reads run with `GIT_NO_LAZY_FETCH=1`, so one that needs such contents fails. Left to itself
//! git would fetch them commit by commit, or file by file. So whoever reads many contents calls
//! [`ensure`] first: it fails with [`git::NOT_DOWNLOADED`] and the number of missing versions of
//! files, which the window asks about; after a yes it runs again with a context that downloads
//! ([`RepoCtx::downloading`]), and one fetch gets them all.

use std::collections::HashSet;

use crate::core::git;
use crate::core::repo_ctx::RepoCtx;

/// What is about to be read.
pub enum Of<'a> {
    /// Both sides of what these commits change, against their first parents.
    Commits(&'a [String]),
    /// What is staged (`true`) or uncommitted, and what it replaces.
    Changes(bool),
}

/// The remote a partial clone gets its missing contents from; `None` for a full clone.
fn promisor(ctx: &RepoCtx) -> Option<String> {
    let out = ctx.try_run(&["config", "--get-regexp", r"^remote\..*\.promisor$"])?;
    out.lines().find_map(|l| {
        let (key, value) = l.split_once(' ')?;
        let name = key.strip_prefix("remote.")?.strip_suffix(".promisor")?;
        (value.trim() == "true").then(|| name.to_string())
    })
}

/// The contents named in `--raw -z` output, both sides. Submodules are commits elsewhere, and
/// all zeros stand for no file, or one that only the work tree has.
fn contents(raw: &str) -> HashSet<String> {
    let mut out = HashSet::new();
    let mut fields = raw.split('\0');
    while let Some(field) = fields.next() {
        let Some(record) = field.trim_start().strip_prefix(':') else {
            continue;
        };
        let f: Vec<&str> = record.split(' ').collect();
        let &[old_mode, new_mode, old, new, _status] = f.as_slice() else {
            continue;
        };
        // Its path, which may look like a record.
        fields.next();
        for (mode, id) in [(old_mode, old), (new_mode, new)] {
            if mode != "160000" && !id.bytes().all(|b| b == b'0') {
                out.insert(id.to_string());
            }
        }
    }
    out
}

/// The contents `of` needs that are not here. Reads trees only, which partial clones have.
fn find(ctx: &RepoCtx, of: &Of) -> Result<Vec<String>, String> {
    let raw = ["--raw", "--no-abbrev", "--no-renames", "-z"];
    let mut args: Vec<&str>;
    match of {
        Of::Commits([]) => return Ok(Vec::new()),
        Of::Commits(commits) => {
            args = vec!["show", "--first-parent", "--format="];
            args.extend(raw);
            args.extend(commits.iter().map(String::as_str));
        }
        Of::Changes(staged) => {
            args = vec!["diff"];
            args.extend(raw);
            args.extend(staged.then_some("--cached"));
            // Without commits there is nothing to download.
            args.extend(ctx.rev("HEAD").is_some().then_some("HEAD"));
        }
    }
    let needed = contents(&ctx.run(&args)?);
    if needed.is_empty() {
        return Ok(Vec::new());
    }
    let input = needed.into_iter().collect::<Vec<_>>().join("\n") + "\n";
    let out = ctx.run_with_input_raw(&["cat-file", "--batch-check"], input.as_bytes())?;
    Ok(String::from_utf8_lossy(&out)
        .lines()
        .filter_map(|l| l.strip_suffix(" missing"))
        .map(str::to_string)
        .collect())
}

/// How many versions of files a commit needs that are not here.
pub fn count(ctx: &RepoCtx, commit: &str) -> usize {
    find(ctx, &Of::Commits(&[commit.to_string()])).map_or(0, |m| m.len())
}

/// Fetch these contents in one go, as git itself does for one command's (`promisor-remote.c`).
fn fetch(ctx: &RepoCtx, remote: &str, contents: &[String]) -> Result<(), String> {
    let _lane = ctx.fetch_lane();
    let args = [
        "-c",
        "fetch.negotiationAlgorithm=noop",
        "fetch",
        remote,
        "--no-tags",
        "--no-write-fetch-head",
        "--recurse-submodules=no",
        "--filter=blob:none",
        "--stdin",
    ];
    ctx.run_with_input(&args, (contents.join("\n") + "\n").as_bytes())
        .map(|_| ())
}

/// See to it that everything `of` needs is here: with a context that downloads, fetch what is
/// missing; else fail with [`git::NOT_DOWNLOADED`] and how many versions of files that is.
pub fn ensure(ctx: &RepoCtx, of: Of) -> Result<(), String> {
    let Some(remote) = promisor(ctx) else {
        return Ok(());
    };
    let missing = find(ctx, &of)?;
    if missing.is_empty() {
        Ok(())
    } else if ctx.is_downloading() {
        fetch(ctx, &remote, &missing)
    } else {
        Err(format!("{}: {}", git::NOT_DOWNLOADED, missing.len()))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn reads_both_sides_of_a_raw_diff() {
        let zero = "0".repeat(40);
        let (a, b, c) = ("a".repeat(40), "b".repeat(40), "c".repeat(40));
        let raw = format!(
            ":100644 100644 {a} {b} M\0src/x.rs\0\n:000000 100644 {zero} {c} A\0:odd name\0:160000 160000 {a} {zero} M\0module\0"
        );
        assert_eq!(contents(&raw), HashSet::from([a, b, c]));
    }
}
