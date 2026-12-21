//! The last good forge state of each repository, in `cache.db`, so a repository shows its
//! requests and checks the moment it opens, and keeps showing them (with their age) when the
//! forge cannot be reached.

use std::time::{SystemTime, UNIX_EPOCH};

use rusqlite::OptionalExtension;

use super::ForgeStatus;
use crate::core::repo_ctx::RepoCtx;
use crate::core::store::repo_key;

/// Seconds since the Unix epoch.
pub fn now() -> u64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|d| d.as_secs())
        .unwrap_or(0)
}

/// Save a state that was just read from the forge (without its error).
pub fn save(ctx: &RepoCtx, st: &ForgeStatus) {
    let saved = ForgeStatus {
        error: None,
        stale: false,
        ..st.clone()
    };
    let result = ctx.cache().change(|tx| {
        tx.execute(
            "INSERT OR REPLACE INTO forge_status (repo, status) VALUES (?1, ?2)",
            (repo_key(ctx.path()), serde_json::to_string(&saved)?),
        )?;
        Ok(())
    });
    if let Err(e) = result {
        log::debug!(
            "could not save the forge state of {}: {e}",
            ctx.path().display()
        );
    }
}

/// The last saved state, marked stale; None when there is none or it cannot be read.
pub fn load(ctx: &RepoCtx) -> Option<ForgeStatus> {
    let text: Option<String> = ctx
        .cache()
        .read(|c| {
            let sql = "SELECT status FROM forge_status WHERE repo = ?1";
            Ok(c.query_row(sql, [repo_key(ctx.path())], |r| r.get(0))
                .optional()?)
        })
        .unwrap_or_else(|e| {
            log::debug!("could not read a saved forge state: {e}");
            None
        });
    let mut st: ForgeStatus = serde_json::from_str(&text?).ok()?;
    st.stale = true;
    Some(st)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::services::forge::{ForgeRepo, Kind, PullRequest};

    #[test]
    fn a_saved_state_comes_back_stale() {
        let ctx = RepoCtx::open("/work/card");
        assert!(load(&ctx).is_none());
        let st = ForgeStatus {
            repo: Some(ForgeRepo {
                kind: Kind::Gitlab,
                host: "gitlab.com".into(),
                owner: "team".into(),
                name: "card".into(),
                remote: "origin".into(),
                web_url: "https://gitlab.com/team/card".into(),
            }),
            prs: vec![PullRequest {
                number: 3,
                title: "Search".into(),
                url: "u".into(),
                head: "search".into(),
                head_sha: "abc".into(),
                base: "main".into(),
                draft: false,
                author: "lea".into(),
                fork: false,
                review: "approved".into(),
            }],
            error: Some("not saved".into()),
            fetched_at: Some(42),
            ..Default::default()
        };
        save(&ctx, &st);
        let back = load(&ctx).unwrap();
        assert!(back.stale);
        assert_eq!(back.error, None);
        assert_eq!(back.fetched_at, Some(42));
        assert_eq!(back.prs, st.prs);
        assert_eq!(back.repo, st.repo);
        assert!(load(&ctx.at("/work/other")).is_none());
        // The next one replaces it.
        save(&ctx, &ForgeStatus::default());
        assert!(load(&ctx).unwrap().prs.is_empty());
    }
}
