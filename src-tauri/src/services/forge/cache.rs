//! The last good forge state of each repository, on disk, so a repository shows its requests
//! and checks the moment it opens, and keeps showing them (with their age) when the forge
//! cannot be reached.

use std::collections::hash_map::DefaultHasher;
use std::fs;
use std::hash::{Hash, Hasher};
use std::path::{Path, PathBuf};
use std::time::{SystemTime, UNIX_EPOCH};

use super::ForgeStatus;

/// Seconds since the Unix epoch.
pub fn now() -> u64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|d| d.as_secs())
        .unwrap_or(0)
}

/// `<cache>/forge/<hash of the repo path>.json`.
fn file(cache_dir: &Path, repo: &Path) -> PathBuf {
    let mut h = DefaultHasher::new();
    repo.to_string_lossy().to_lowercase().hash(&mut h);
    cache_dir
        .join("forge")
        .join(format!("{:016x}.json", h.finish()))
}

/// Save a state that was just read from the forge (without its error).
pub fn save(cache_dir: &Path, repo: &Path, st: &ForgeStatus) {
    let path = file(cache_dir, repo);
    let saved = ForgeStatus {
        error: None,
        stale: false,
        ..st.clone()
    };
    if let Some(dir) = path.parent()
        && fs::create_dir_all(dir).is_ok()
        && let Ok(text) = serde_json::to_string(&saved)
        && let Err(e) = fs::write(&path, text)
    {
        log::debug!("could not save the forge state of {}: {e}", repo.display());
    }
}

/// The last saved state, marked stale; None when there is none or it cannot be read.
pub fn load(cache_dir: &Path, repo: &Path) -> Option<ForgeStatus> {
    let text = fs::read_to_string(file(cache_dir, repo)).ok()?;
    let mut st: ForgeStatus = serde_json::from_str(&text).ok()?;
    st.stale = true;
    Some(st)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::services::forge::{ForgeRepo, Kind, PullRequest};

    #[test]
    fn a_saved_state_comes_back_stale() {
        let dir = std::env::temp_dir().join(format!("gm-forge-cache-{}", std::process::id()));
        let _ = fs::remove_dir_all(&dir);
        let repo = Path::new("/work/card");
        assert!(load(&dir, repo).is_none());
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
        save(&dir, repo, &st);
        let back = load(&dir, repo).unwrap();
        assert!(back.stale);
        assert_eq!(back.error, None);
        assert_eq!(back.fetched_at, Some(42));
        assert_eq!(back.prs, st.prs);
        assert_eq!(back.repo, st.repo);
        assert!(load(&dir, Path::new("/work/other")).is_none());
        let _ = fs::remove_dir_all(&dir);
    }
}
