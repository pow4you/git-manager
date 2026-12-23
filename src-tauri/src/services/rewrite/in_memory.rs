//! Picking and merging commits in memory, without touching the index or the work tree:
//! `git merge-tree --write-tree` computes the tree (or reports the conflicting files) and
//! `git commit-tree` writes the commit. No ref moves here; see `changes/engine/execute.rs`.

use crate::core::repo_ctx::RepoCtx;
use crate::services::rewrite::merge;

/// Which dates a commit written from another one gets.
#[derive(Clone, Copy, PartialEq)]
pub(crate) enum Dates {
    /// The author date it has, committed now, as `git cherry-pick` does.
    Copied,
    /// Both dates it has, so a commit made with a chosen (staggered) date keeps it throughout.
    Kept,
    /// Both now.
    Now,
}

/// A commit's author, dates, message and parents, read from the raw object.
struct CommitData {
    /// Author name.
    name: String,
    /// Author email.
    email: String,
    /// Author date, as in the commit object (`<seconds> <offset>`).
    date: String,
    /// Committer date, the same way.
    committed: String,
    /// The full message.
    message: String,
    /// The hash of its tree.
    tree: String,
    /// Parent hashes.
    parents: Vec<String>,
}

/// `Name <email> 1700000000 +0100` as name, email and date.
fn identity(line: &str) -> Option<(String, String, String)> {
    let (lt, gt) = (line.find('<')?, line.rfind('>')?);
    Some((line[..lt].trim().to_string(), line[lt + 1..gt].to_string(), line[gt + 1..].trim().to_string()))
}

impl CommitData {
    fn read(ctx: &RepoCtx, hash: &str) -> Result<Self, String> {
        let raw = ctx.run(&["cat-file", "commit", hash])?;
        let (head, message) = raw.split_once("\n\n").unwrap_or((raw.as_str(), ""));
        let field = |name: &'static str| head.lines().filter_map(move |l| l.strip_prefix(name));
        let (name, email, date) = field("author ").next().and_then(identity).unwrap_or_default();
        let (_, _, committed) = field("committer ").next().and_then(identity).unwrap_or_default();
        Ok(Self {
            name,
            email,
            date,
            committed,
            message: message.to_string(),
            tree: field("tree ").next().unwrap_or_default().trim().to_string(),
            parents: field("parent ").map(|p| p.trim().to_string()).collect(),
        })
    }

    /// The same author and message on another tree and other parents.
    fn write(&self, ctx: &RepoCtx, tree: &str, parents: &[&str], dates: Dates) -> Result<String, String> {
        let mut env = vec![("GIT_AUTHOR_NAME", self.name.as_str()), ("GIT_AUTHOR_EMAIL", self.email.as_str())];
        if dates != Dates::Now {
            env.push(("GIT_AUTHOR_DATE", &self.date));
        }
        if dates == Dates::Kept {
            env.push(("GIT_COMMITTER_DATE", &self.committed));
        }
        write_commit(ctx, tree, parents, &self.message, &env)
    }
}

fn write_commit(
    ctx: &RepoCtx,
    tree: &str,
    parents: &[&str],
    message: &str,
    env: &[(&str, &str)],
) -> Result<String, String> {
    let mut args = vec!["commit-tree", tree];
    for p in parents {
        args.extend(["-p", p]);
    }
    args.extend(["-F", "-"]);
    Ok(ctx.run_with_input_env(&args, message.as_bytes(), env)?.trim().to_string())
}

/// Write a commit object by the user, dated now.
pub(crate) fn commit_tree(ctx: &RepoCtx, tree: &str, parents: &[&str], message: &str) -> Result<String, String> {
    write_commit(ctx, tree, parents, message, &[])
}

/// `hash` with the same files on another parent (none: a first commit).
pub(crate) fn reparent(ctx: &RepoCtx, hash: &str, parent: Option<&str>, dates: Dates) -> Result<String, String> {
    let c = CommitData::read(ctx, hash)?;
    c.write(ctx, &c.tree, parent.as_slice(), dates)
}

/// `hash` with other files and another parent.
pub(crate) fn on_tree(ctx: &RepoCtx, hash: &str, tree: &str, parent: &str) -> Result<String, String> {
    CommitData::read(ctx, hash)?.write(ctx, tree, &[parent], Dates::Copied)
}

/// Merge `theirs` into `ours` in memory (with `base` as merge base if given). Returns the
/// resulting tree, or the conflicting files.
pub(crate) fn merge_trees(
    ctx: &RepoCtx,
    ours: &str,
    theirs: &str,
    base: Option<&str>,
) -> Result<Result<String, Vec<String>>, String> {
    let base_arg = base.map(|b| format!("--merge-base={b}"));
    let mut args = vec!["merge-tree", "--write-tree", "--name-only", "--no-messages"];
    if let Some(b) = &base_arg {
        args.push(b);
    }
    args.extend([ours, theirs]);
    let (code, out) = ctx.run_status(&args)?;
    let mut lines = out.lines();
    let tree = lines.next().unwrap_or_default().trim().to_string();
    if code == 0 {
        return Ok(Ok(tree));
    }
    let mut files: Vec<String> = Vec::new();
    for l in lines {
        if l.is_empty() {
            break;
        }
        if !files.iter().any(|f| f == l) {
            files.push(l.to_string());
        }
    }
    Ok(Err(files))
}

/// Copy `hash` onto `onto`. Returns the new commit, or the conflicting files. A commit already on
/// top of `onto` is reused as it is.
pub(crate) fn pick(
    ctx: &RepoCtx,
    hash: &str,
    onto: &str,
    dates: Dates,
) -> Result<Result<String, Vec<String>>, String> {
    let c = CommitData::read(ctx, hash)?;
    let parent = c
        .parents
        .first()
        .ok_or("Root commits cannot be moved to another branch.")?;
    if parent == onto {
        return Ok(Ok(hash.to_string()));
    }
    let tree = match merge_trees(ctx, onto, hash, Some(parent))? {
        Ok(t) => t,
        Err(files) => return Ok(Err(files)),
    };
    c.write(ctx, &tree, &[onto], dates).map(Ok)
}

/// [`pick`] for any commit, a merge too: it keeps its other parents and what it brought in from
/// them, and only its first parent becomes `onto`.
pub(crate) fn replay(
    ctx: &RepoCtx,
    hash: &str,
    onto: &str,
    dates: Dates,
) -> Result<Result<String, Vec<String>>, String> {
    let c = CommitData::read(ctx, hash)?;
    let [parent, others @ ..] = &c.parents[..] else {
        return Err("The first commit of a repository goes on top of no other.".into());
    };
    if others.is_empty() || parent == onto {
        return pick(ctx, hash, onto, dates);
    }
    let tree = match merge_trees(ctx, onto, hash, Some(parent))? {
        Ok(t) => t,
        Err(files) => return Ok(Err(files)),
    };
    let parents: Vec<&str> = std::iter::once(onto).chain(others.iter().map(String::as_str)).collect();
    c.write(ctx, &tree, &parents, dates).map(Ok)
}

/// `hash` with other files, where it is.
pub(crate) fn amend(ctx: &RepoCtx, hash: &str, tree: &str, dates: Dates) -> Result<String, String> {
    let c = CommitData::read(ctx, hash)?;
    let parents: Vec<&str> = c.parents.iter().map(String::as_str).collect();
    c.write(ctx, tree, &parents, dates)
}

/// A commit or branch that conflicts with what is there already.
#[derive(Debug, Clone, PartialEq)]
pub(crate) struct Stopped {
    /// The commit's hash, or the branch's name.
    pub at: String,
    /// The files that conflict.
    pub files: Vec<String>,
}

/// Copy `commits` onto `base` one after another. Returns the last copy, or the first commit that
/// does not apply.
pub(crate) fn copy_onto<'a>(
    ctx: &RepoCtx,
    commits: impl IntoIterator<Item = &'a str>,
    base: &str,
    dates: Dates,
) -> Result<Result<String, Stopped>, String> {
    let mut tip = base.to_string();
    for c in commits {
        match pick(ctx, c, &tip, dates)? {
            Ok(new) => tip = new,
            Err(files) => return Ok(Err(Stopped { at: c.to_string(), files })),
        }
    }
    Ok(Ok(tip))
}

/// What merging branches one after another gave.
pub(crate) struct Merged {
    /// The last merge commit; where it started when nothing was merged.
    pub tip: String,
    /// The branches merged; those `tip` had already are left out.
    pub names: Vec<String>,
    /// The branch whose merge conflicts. It and the ones after it are not merged.
    pub stopped: Option<Stopped>,
}

/// Merge `branches` (name and tip) into `tip`, the tip of `into`, with a merge commit each.
pub(crate) fn merge_onto(
    ctx: &RepoCtx,
    tip: &str,
    branches: &[(&str, &str)],
    into: &str,
) -> Result<Merged, String> {
    let mut out = Merged { tip: tip.to_string(), names: Vec::new(), stopped: None };
    for (name, theirs) in branches {
        if ctx.is_ancestor(theirs, &out.tip).unwrap_or(false) {
            continue;
        }
        match merge_trees(ctx, &out.tip, theirs, None)? {
            Ok(tree) => {
                let message = merge::default_message(ctx, &format!("refs/heads/{name}"), name, into);
                out.tip = commit_tree(ctx, &tree, &[&out.tip, theirs], &format!("{message}\n"))?;
                out.names.push(name.to_string());
            }
            Err(files) => {
                out.stopped = Some(Stopped { at: name.to_string(), files });
                break;
            }
        }
    }
    Ok(out)
}
