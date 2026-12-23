//! Coverage as evidence: which definitions each test ran when it was last measured, kept in
//! `cache.db`. The commit split links a test to the changed code it runs with it.

use std::collections::{BTreeMap, BTreeSet, HashMap};

use crate::core::logging::now_millis;
use crate::core::repo_ctx::RepoCtx;

/// The definitions a test ran, by file.
pub type Ran = BTreeMap<String, BTreeSet<String>>;

/// Keep what a test ran.
pub(super) fn save(ctx: &RepoCtx, repo: &str, test: &str, commit: &str, ran: &Ran) -> Result<(), String> {
    let json = serde_json::to_string(ran).map_err(|e| e.to_string())?;
    let at = (now_millis() / 1000) as i64;
    ctx.cache().change(|tx| {
        tx.execute(
            "INSERT OR REPLACE INTO coverage (repo, test, commit_hash, ran, at) VALUES (?1, ?2, ?3, ?4, ?5)",
            (repo, test, commit, &json, at),
        )?;
        Ok(())
    })
}

/// What each of these tests ran when it was last measured.
pub fn known(ctx: &RepoCtx, tests: &[&str]) -> HashMap<String, Ran> {
    if tests.is_empty() {
        return HashMap::new();
    }
    let Ok(repo) = super::key(ctx) else { return HashMap::new() };
    let read = ctx.cache().read(|c| {
        let mut q = c.prepare("SELECT ran FROM coverage WHERE repo = ?1 AND test = ?2")?;
        let mut out = HashMap::new();
        for &test in tests {
            let mut rows = q.query((&repo, test))?;
            if let Some(row) = rows.next()? {
                let json: String = row.get(0)?;
                out.insert(test.to_string(), serde_json::from_str(&json)?);
            }
        }
        Ok(out)
    });
    read.unwrap_or_default()
}
