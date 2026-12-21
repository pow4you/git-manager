//! Whether a new branch can have a name: one rule for every place that takes one (New branch,
//! Rename, the split sheet, the Resplit board, a new worktree), and the next free name for a
//! suggested one.

use crate::core::repo_ctx::RepoCtx;

/// How two branch names get in each other's way.
enum Clash {
    /// They are the same name.
    Same,
    /// Only upper and lower case differ. Git keeps refs as files, which are one file on Windows
    /// and macOS.
    Case,
    /// One is a folder of the other: `feat` and `feat/search`.
    Folder,
}

/// How `a` and `b` get in each other's way, if they do.
fn clash(a: &str, b: &str) -> Option<Clash> {
    let (low, other) = (a.to_lowercase(), b.to_lowercase());
    if a == b {
        Some(Clash::Same)
    } else if low == other {
        Some(Clash::Case)
    } else if low.starts_with(&format!("{other}/")) || other.starts_with(&format!("{low}/")) {
        Some(Clash::Folder)
    } else {
        None
    }
}

/// The local branches.
fn existing(ctx: &RepoCtx) -> Vec<String> {
    ctx.try_run(&["for-each-ref", "--format=%(refname:lstrip=2)", "refs/heads"])
        .unwrap_or_default()
        .lines()
        .map(str::to_string)
        .collect()
}

/// Why git would not take `name` for any branch, if it would not.
fn malformed(ctx: &RepoCtx, name: &str) -> Option<String> {
    if name.is_empty() {
        return Some("Enter a name.".into());
    }
    if name != name.trim() || name.starts_with('-') {
        return Some("A branch name cannot start with \"-\" or a space.".into());
    }
    if ctx.try_run(&["check-ref-format", &format!("refs/heads/{name}")]).is_none() || name == "HEAD" {
        return Some(
            "Not a valid branch name: no spaces, \"..\", \"~\", \"^\", \":\", \"?\", \"*\", \"[\", \"\\\", or a trailing \".\" or \".lock\"."
                .into(),
        );
    }
    None
}

/// How `name` clashes with a branch there is, if it does.
fn clash_with_existing(name: &str, existing: &[String]) -> Option<String> {
    existing.iter().find_map(|b| {
        Some(match clash(name, b)? {
            Clash::Same => format!("A branch named {name} already exists."),
            Clash::Case => format!("{b} already exists and differs only in case."),
            Clash::Folder => format!("{b} exists; a branch cannot be both a name and a folder of names."),
        })
    })
}

/// Why `name` cannot be used for a new branch, if it cannot. `except` is the branch being
/// renamed, which may keep its name.
pub fn problem(ctx: &RepoCtx, name: &str, except: Option<&str>) -> Option<String> {
    malformed(ctx, name).or_else(|| {
        let others: Vec<String> = existing(ctx).into_iter().filter(|b| Some(b.as_str()) != except).collect();
        clash_with_existing(name, &others)
    })
}

/// [`problem`] as a `Result`.
pub fn check(ctx: &RepoCtx, name: &str, except: Option<&str>) -> Result<(), String> {
    match problem(ctx, name, except) {
        Some(p) => Err(p),
        None => Ok(()),
    }
}

/// [`problem`] for several branches that are made together, in their order: a name also cannot
/// clash with one before it.
pub fn problems(ctx: &RepoCtx, names: &[&str]) -> Vec<Option<String>> {
    let existing = existing(ctx);
    names
        .iter()
        .enumerate()
        .map(|(i, name)| {
            malformed(ctx, name)
                .or_else(|| clash_with_existing(name, &existing))
                .or_else(|| {
                    names[..i].iter().find_map(|b| {
                        Some(match clash(name, b)? {
                            Clash::Same => format!("{name} is used twice."),
                            Clash::Case => format!("{b} is used too and differs only in case."),
                            Clash::Folder => {
                                format!("{b} is used too; a branch cannot be both a name and a folder of names.")
                            }
                        })
                    })
                })
        })
        .collect()
}

/// `wanted`, or `wanted-2`, `wanted-3` ... when a local branch or a name in `also` is the same,
/// upper or lower case, or is in a folder of that name.
pub fn free(ctx: &RepoCtx, wanted: &str, also: &[String]) -> String {
    let taken: Vec<String> = existing(ctx).iter().chain(also).map(|b| b.to_lowercase()).collect();
    let mut name = wanted.to_string();
    let mut n = 2;
    loop {
        let low = name.to_lowercase();
        let folder = format!("{low}/");
        if !taken.iter().any(|b| *b == low || b.starts_with(&folder)) {
            return name;
        }
        name = format!("{wanted}-{n}");
        n += 1;
    }
}
