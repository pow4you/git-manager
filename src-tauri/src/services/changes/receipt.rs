//! Receipt before a commit (M42): what looks off about what is staged. Read-only; an empty receipt
//! means there is nothing to say, and the commit goes ahead without a question.

use std::collections::{HashMap, HashSet};

use serde::Serialize;

use crate::core::repo_ctx::RepoCtx;
use crate::services::accounts::{Accounts, Profile, identity};
use crate::services::history::numstat;

/// Files from this size on (bytes) are called large.
const LARGE: u64 = 1024 * 1024;
/// Below this many changed lines a whitespace change is not worth a word.
const MIN_CHURN: u32 = 20;

/// The commit's author is not who the profiles say.
#[derive(Serialize, Debug, Clone, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct AuthorProblem {
    /// The name git would use; empty when it has none.
    pub name: String,
    /// The email git would use; empty when it has none.
    pub email: String,
    /// The profile of the account this repository uses, when one is saved.
    pub expected: Option<Profile>,
}

/// A large file in the commit.
#[derive(Serialize, Debug, Clone, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct LargeFile {
    /// The path.
    pub path: String,
    /// Bytes.
    pub size: u64,
}

/// Two paths that differ only in capitals.
#[derive(Serialize, Debug, Clone, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct CaseClash {
    /// The path as it was, or as another file has it.
    pub from: String,
    /// The path in this commit.
    pub to: String,
    /// `from` is still there: both are tracked, which Windows and macOS cannot check out.
    pub both: bool,
}

/// What looks off; everything empty when nothing does.
#[derive(Serialize, Debug, Default, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct CommitReceipt {
    /// The author against the saved profiles.
    pub author: Option<AuthorProblem>,
    /// Files where only the line endings changed on most lines.
    pub line_endings: Vec<String>,
    /// Files where most lines changed only in whitespace.
    pub whitespace: Vec<String>,
    /// Large files.
    pub large: Vec<LargeFile>,
    /// New files that a build or an install makes.
    pub generated: Vec<String>,
    /// Names that change only in capitals.
    pub case_only: Vec<CaseClash>,
}

/// Look at what is staged.
pub fn check(ctx: &RepoCtx, accounts: &Accounts) -> Result<CommitReceipt, String> {
    let staged = staged(ctx)?;
    let (line_endings, whitespace) = churn(ctx)?;
    Ok(CommitReceipt {
        author: author(ctx, &accounts.list()?),
        line_endings,
        whitespace,
        large: large(ctx, &staged)?,
        generated: staged
            .iter()
            .filter(|f| f.status == 'A' && is_generated(ctx, &f.path))
            .map(|f| f.path.clone())
            .collect(),
        case_only: case_only(ctx, &staged)?,
    })
}

/// Who git would name as the author ("Name <email> time zone").
fn author(ctx: &RepoCtx, profiles: &[Profile]) -> Option<AuthorProblem> {
    let ident = ctx.try_run(&["var", "GIT_AUTHOR_IDENT"]).unwrap_or_default();
    let (name, rest) = ident.split_once(" <").unwrap_or_default();
    let email = rest.split_once('>').map_or("", |(e, _)| e);
    let problem = |expected: Option<&Profile>| {
        Some(AuthorProblem { name: name.into(), email: email.into(), expected: expected.cloned() })
    };
    if email.is_empty() {
        return problem(None);
    }
    let used = identity(ctx, profiles);
    let login = used.login.value.unwrap_or_default();
    let account = profiles.iter().find(|p| {
        !login.is_empty() && p.login.eq_ignore_ascii_case(&login) && p.host.eq_ignore_ascii_case(&used.host)
    });
    match account {
        Some(p) if p.name == name && p.email.eq_ignore_ascii_case(email) => None,
        Some(p) => problem(Some(p)),
        // No account to go by: any saved email is fine.
        None if profiles.is_empty() || profiles.iter().any(|p| p.email.eq_ignore_ascii_case(email)) => None,
        None => problem(None),
    }
}

/// One path of the staged diff, renames taken apart.
struct Staged {
    status: char,
    path: String,
    blob: String,
}

fn staged(ctx: &RepoCtx) -> Result<Vec<Staged>, String> {
    let out = ctx.run(&["diff", "--cached", "--raw", "--no-renames", "--no-abbrev", "-z"])?;
    let mut parts = out.split('\0');
    let mut files = Vec::new();
    // ":100644 100644 <old> <new> M\0path\0"
    while let (Some(info), Some(path)) = (parts.next(), parts.next()) {
        let f: Vec<&str> = info.split(' ').collect();
        if let [_, _, _, blob, status] = f[..] {
            files.push(Staged {
                status: status.chars().next().unwrap_or('M'),
                path: path.to_string(),
                blob: blob.to_string(),
            });
        }
    }
    Ok(files)
}

fn large(ctx: &RepoCtx, staged: &[Staged]) -> Result<Vec<LargeFile>, String> {
    let there: Vec<&Staged> = staged.iter().filter(|f| f.status != 'D').collect();
    if there.is_empty() {
        return Ok(Vec::new());
    }
    let ids: String = there.iter().map(|f| format!("{}\n", f.blob)).collect();
    let sizes = ctx.run_with_input(&["cat-file", "--batch-check=%(objectsize)"], ids.as_bytes())?;
    // A submodule's commit is not in this repository ("<id> missing"), which is no size.
    Ok(there
        .iter()
        .zip(sizes.lines())
        .filter_map(|(f, size)| Some(LargeFile { path: f.path.clone(), size: size.parse().ok()? }))
        .filter(|f| f.size >= LARGE)
        .collect())
}

/// Files whose change is mostly line endings, and those whose change is mostly whitespace.
fn churn(ctx: &RepoCtx) -> Result<(Vec<String>, Vec<String>), String> {
    let counts = |ignore: &[&str]| -> Result<HashMap<String, u32>, String> {
        let base = ["diff", "--cached", "-M", "--numstat", "-z", "--no-ext-diff"];
        let stat = numstat::parse(&ctx.run(&[&base[..], ignore].concat())?);
        Ok(stat.into_iter().filter(|(_, n)| !n.binary).map(|(p, n)| (p, n.added.max(n.deleted))).collect())
    };
    let all = counts(&[])?;
    // Nothing big enough: the other two diffs have nothing to tell.
    if all.values().all(|n| *n == 0) {
        return Ok(Default::default());
    }
    let without_eol = counts(&["--ignore-cr-at-eol"])?;
    let without_space = counts(&["-w", "--ignore-blank-lines"])?;
    let left = |m: &HashMap<String, u32>, p: &str| m.get(p).copied().unwrap_or(0);
    let (mut endings, mut space) = (Vec::new(), Vec::new());
    for (path, n) in &all {
        let eol = left(&without_eol, path);
        if *n > 0 && (eol == 0 || (*n >= MIN_CHURN && eol * 5 <= *n)) {
            endings.push(path.clone());
        } else if *n >= MIN_CHURN && left(&without_space, path) * 5 <= *n && *n * 5 >= lines(ctx, path) * 4 {
            space.push(path.clone());
        }
    }
    endings.sort();
    space.sort();
    Ok((endings, space))
}

/// How many lines the staged file has.
fn lines(ctx: &RepoCtx, path: &str) -> u32 {
    ctx.try_run(&["show", &format!(":{path}")]).map_or(0, |t| t.lines().count() as u32)
}

/// Folders that only ever hold what a tool put there.
const TOOL_FOLDERS: &[&str] = &["node_modules", "__pycache__", ".venv", ".next", ".nuxt", ".gradle", ".pytest_cache"];
/// Folders a build writes to, when they sit next to one of [`MANIFESTS`]. Elsewhere they can be
/// sources.
const BUILD_FOLDERS: &[&str] = &["dist", "build", "target", "out", "coverage"];
const MANIFESTS: &[&str] = &["package.json", "Cargo.toml", "pom.xml", "build.gradle", "build.gradle.kts", "pyproject.toml"];
/// Endings of files that are made from others.
const MADE: &[&str] = &[".pyc", ".class", ".o", ".obj", ".min.js", ".min.css", ".js.map", ".css.map", ".log", "/.ds_store", "/thumbs.db"];

/// Whether a path looks like something a tool made.
fn is_generated(ctx: &RepoCtx, path: &str) -> bool {
    let lower = format!("/{}", path.to_lowercase());
    if MADE.iter().any(|end| lower.ends_with(end)) {
        return true;
    }
    let parts: Vec<&str> = path.split('/').collect();
    let folders = &parts[..parts.len() - 1];
    folders.iter().enumerate().any(|(i, name)| {
        TOOL_FOLDERS.contains(name)
            || BUILD_FOLDERS.contains(name) && {
                let parent = ctx.path().join(folders[..i].join("/"));
                MANIFESTS.iter().any(|m| parent.join(m).is_file())
            }
    })
}

/// Added paths that another path, removed here or still tracked, equals but for its capitals.
fn case_only(ctx: &RepoCtx, staged: &[Staged]) -> Result<Vec<CaseClash>, String> {
    let added: Vec<&str> = staged.iter().filter(|f| f.status == 'A').map(|f| f.path.as_str()).collect();
    if added.is_empty() {
        return Ok(Vec::new());
    }
    let index = ctx.run(&["ls-files", "-z"])?;
    let new: HashSet<&str> = added.iter().copied().collect();
    let mut before: HashMap<String, (&str, bool)> = HashMap::new();
    for p in index.split('\0').filter(|p| !p.is_empty() && !new.contains(p)) {
        before.insert(p.to_lowercase(), (p, true));
    }
    for f in staged.iter().filter(|f| f.status == 'D') {
        before.insert(f.path.to_lowercase(), (f.path.as_str(), false));
    }
    Ok(added
        .iter()
        .filter_map(|p| {
            let (from, both) = before.get(&p.to_lowercase())?;
            Some(CaseClash { from: from.to_string(), to: p.to_string(), both: *both })
        })
        .collect())
}
