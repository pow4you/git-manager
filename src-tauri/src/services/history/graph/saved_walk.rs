//! The start of each repository's walk in `cache.db`, so its graph is there when it opens
//! (backend rework, step 6).

use rusqlite::OptionalExtension;

use super::{PAGE, Walk};
use crate::core::repo_ctx::RepoCtx;
use crate::core::store::repo_key;

/// The walk from `tips` in `cache.db`.
pub fn load(ctx: &RepoCtx, tips: u64) -> Option<Walk> {
    let found: Result<Option<String>, String> = ctx.cache().read(|c| {
        let sql = "SELECT walk FROM graph_walk WHERE repo = ?1 AND tips = ?2";
        let row = (repo_key(ctx.path()), tips as i64);
        Ok(c.query_row(sql, row, |r| r.get(0)).optional()?)
    });
    let walk: Walk = serde_json::from_str(&found.ok()??).ok()?;
    (!walk.commits.is_empty()).then_some(walk)
}

/// Save the start of the walk, [`PAGE`] commits: what the graph shows first.
pub fn save(ctx: &RepoCtx, walk: &Walk) {
    let start = Walk {
        tips: walk.tips,
        from: None,
        has_head: walk.has_head,
        shallow: walk.shallow.clone(),
        tags: walk.tags.clone(),
        commits: walk.commits.iter().take(PAGE).cloned().collect(),
        done: walk.done && walk.commits.len() <= PAGE,
        laid: None,
    };
    let saved = ctx.cache().change(|tx| {
        tx.execute(
            "INSERT OR REPLACE INTO graph_walk (repo, tips, walk, at) VALUES (?1, ?2, ?3, ?4)",
            (
                repo_key(ctx.path()),
                walk.tips as i64,
                serde_json::to_string(&start)?,
                crate::core::repo_state::now(),
            ),
        )?;
        Ok(())
    });
    if let Err(e) = saved {
        log::debug!("could not save the graph's walk: {e}");
    }
}

/// Forget it.
pub fn forget(ctx: &RepoCtx) {
    let _ = ctx.cache().change(|tx| {
        let sql = "DELETE FROM graph_walk WHERE repo = ?1";
        Ok(tx.execute(sql, [repo_key(ctx.path())])?)
    });
}
