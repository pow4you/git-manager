//! The graph as it was: laid out from refs the timeline remembers instead of the ones there now
//! (M48). Read on its own; the walk of the graph on screen is not touched.

use std::collections::{BTreeMap, BTreeSet, HashMap};

use super::{Graph, Laid, Layout, Options, Walk, fetch, lay, ref_labels, width};
use crate::core::repo_ctx::RepoCtx;
use crate::services::branches;
use crate::services::undo::timeline::Head;

/// The commit behind each ref's object, tags peeled; without the ones git has cleaned up.
fn commits(ctx: &RepoCtx, objects: BTreeSet<&str>) -> Result<HashMap<String, String>, String> {
    let objects: Vec<&str> = objects.into_iter().collect();
    let input: String = objects.iter().map(|h| format!("{h}^{{commit}}\n")).collect();
    let args = ["cat-file", "--batch-check=%(objectname) %(objecttype)"];
    let out = ctx.run_with_input(&args, input.as_bytes())?;
    // One line for each, in the same order; "missing" ones end in that word.
    let found = objects.iter().zip(out.lines());
    Ok(found
        .filter_map(|(object, line)| Some((object.to_string(), line.strip_suffix(" commit")?.to_string())))
        .collect())
}

/// Up to `limit` rows of the history that `refs` (full names) and `head` had; `changes`: there was
/// uncommitted work, which gets its row above HEAD.
pub fn at(
    ctx: &RepoCtx,
    refs: &BTreeMap<String, String>,
    head: &Head,
    changes: bool,
    limit: usize,
) -> Result<Graph, String> {
    let objects = refs.values().map(String::as_str).chain([head.hash.as_str()]).collect();
    let commits = commits(ctx, objects)?;
    let checked_out = head.branch.as_ref().map(|b| format!("refs/heads/{b}"));
    let mut lines = String::new();
    let mut from: BTreeSet<String> = commits.get(&head.hash).cloned().into_iter().collect();
    for (name, object) in refs {
        let Some(commit) = commits.get(object) else { continue };
        let short = ["refs/heads/", "refs/remotes/", "refs/tags/"].iter().find_map(|p| name.strip_prefix(p));
        let mark = if checked_out.as_ref() == Some(name) { "*" } else { "" };
        // As `for-each-ref` gives them to `ref_labels`.
        lines.push_str(&format!("{commit}\x1f\x1f{name}\x1f{}\x1f{mark}\x1f\n", short.unwrap_or(name)));
        from.insert(commit.clone());
    }
    let trunk = branches::default_branch(ctx)
        .and_then(|b| refs.get(&format!("refs/heads/{b}")).cloned())
        .filter(|t| from.contains(t));
    let head = commits.get(&head.hash).cloned();
    let detached = head.as_deref().filter(|_| checked_out.is_none());
    let mut laid = Laid {
        key: 0,
        rows: Vec::new(),
        layout: Layout::with_trunk(trunk),
        next: 0,
        work_tree: head.clone().filter(|_| changes),
        labels: ref_labels(&lines, detached, None),
        stashes: Vec::new(),
    };
    let mut walk = Walk { from: Some(from.into_iter().collect()), ..Walk::default() };
    fetch(ctx, &mut walk, limit)?;
    ctx.compute(|| lay(&walk.commits, &mut laid, &Options::default(), &walk.shallow));
    Ok(Graph {
        max_cols: laid.rows.iter().map(width).max().unwrap_or(0),
        rows: laid.rows,
        truncated: !walk.done,
    })
}
