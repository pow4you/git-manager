//! The table of change IDs in `app.db`: which hashes a change has had, and which changes came
//! from which.

use rusqlite::{Connection, OptionalExtension, Transaction, params};

use crate::core::store::{Db, Problem};

/// One version of a change.
#[derive(Debug, Clone, PartialEq)]
pub struct Row {
    pub hash: String,
    /// Counted from 1.
    pub number: i64,
    /// The version it was rewritten from.
    pub from: Option<String>,
    /// What rewrote it, as the undo log or the reflog calls it.
    pub how: String,
    /// When, unix seconds.
    pub at: i64,
}

/// How a change came from another one.
#[derive(Debug, Clone, Copy, PartialEq)]
pub enum Link {
    Split,
    Copied,
    Squashed,
}

impl Link {
    fn name(self) -> &'static str {
        match self {
            Link::Split => "split",
            Link::Copied => "copied",
            Link::Squashed => "squashed",
        }
    }
}

/// The ID of a commit that was never rewritten: the first half of its hash in the letters `z` to
/// `k` for `0` to `f`, as Jujutsu writes change IDs, so that it cannot be taken for a hash.
pub fn first_id(hash: &str) -> String {
    let letter = |c: char| c.to_digit(16).map(|d| (b'z' - d as u8) as char);
    hash.chars().take(32).filter_map(letter).collect()
}

/// The table for one repository.
pub struct Table {
    pub db: Db,
    pub repo: String,
}

impl Table {
    /// The change `hash` is a version of, when it has a row.
    pub fn change_of(&self, hash: &str) -> Result<Option<String>, String> {
        self.db.read(|c| change_of(c, &self.repo, hash))
    }

    /// The hashes among `hashes` that have a row, with their changes.
    pub fn known(&self, hashes: &[String]) -> Result<Vec<(String, String)>, String> {
        self.db.read(|c| {
            let mut out = Vec::new();
            for h in hashes {
                if let Some(change) = change_of(c, &self.repo, h)? {
                    out.push((h.clone(), change));
                }
            }
            Ok(out)
        })
    }

    /// The versions of a change, oldest first.
    pub fn versions(&self, change: &str) -> Result<Vec<Row>, String> {
        self.db.read(|c| {
            let sql = "SELECT hash, number, came_from, how, at FROM change_version
                       WHERE repo = ?1 AND change_id = ?2 ORDER BY number";
            let row = |r: &rusqlite::Row| {
                Ok(Row { hash: r.get(0)?, number: r.get(1)?, from: r.get(2)?, how: r.get(3)?, at: r.get(4)? })
            };
            Ok(c.prepare_cached(sql)?.query_map((&self.repo, change), row)?.collect::<Result<_, _>>()?)
        })
    }

    /// The changes linked with `change`: the kind, whether `change` came from the other one, and
    /// the other one.
    pub fn links(&self, change: &str) -> Result<Vec<(String, bool, String)>, String> {
        self.db.read(|c| {
            let sql = "SELECT kind, into_change = ?2, iif(into_change = ?2, from_change, into_change)
                       FROM change_link WHERE repo = ?1 AND (from_change = ?2 OR into_change = ?2)
                       ORDER BY at, rowid";
            let row = |r: &rusqlite::Row| Ok((r.get(0)?, r.get(1)?, r.get(2)?));
            Ok(c.prepare_cached(sql)?.query_map((&self.repo, change), row)?.collect::<Result<_, _>>()?)
        })
    }

    /// The versions of the changes that were rewritten in more than one way, by change: only of
    /// those can two versions stand side by side. At most the `most` newest changes.
    pub fn forked(&self, most: usize) -> Result<Vec<(String, Row)>, String> {
        self.db.read(|c| {
            let sql = "SELECT change_id, hash, number, came_from, how, at FROM change_version
                WHERE repo = ?1 AND change_id IN (
                    SELECT change_id FROM change_version v WHERE repo = ?1 AND NOT EXISTS (
                        SELECT 1 FROM change_version n
                        WHERE n.repo = ?1 AND n.change_id = v.change_id AND n.came_from = v.hash)
                    GROUP BY change_id HAVING count(*) > 1 ORDER BY max(at) DESC LIMIT ?2)
                ORDER BY change_id, number";
            let row = |r: &rusqlite::Row| {
                let v = Row { hash: r.get(1)?, number: r.get(2)?, from: r.get(3)?, how: r.get(4)?, at: r.get(5)? };
                Ok((r.get(0)?, v))
            };
            Ok(c.prepare_cached(sql)?.query_map(params![self.repo, most as i64], row)?.collect::<Result<_, _>>()?)
        })
    }

    /// Write what a rewrite did, all of it or nothing.
    pub fn write(&self, how: &str, at: i64, did: &Did) -> Result<(), String> {
        let repo = &self.repo;
        self.db.change(|tx| {
            for (old, new) in &did.versions {
                next(tx, repo, old, new, how, at)?;
            }
            for (from, into, link) in &did.links {
                let (from, into) = (first(tx, repo, from, at)?, first(tx, repo, into, at)?);
                if from != into {
                    tx.execute(
                        "INSERT OR IGNORE INTO change_link VALUES (?1, ?2, ?3, ?4, ?5)",
                        params![repo, from, into, link.name(), at],
                    )?;
                }
            }
            Ok(())
        })
    }
}

/// What a rewrite did, by hash.
#[derive(Default, Debug, PartialEq)]
pub struct Did {
    /// An old commit and the new one it became.
    pub versions: Vec<(String, String)>,
    /// A commit, the one that came from it, and how.
    pub links: Vec<(String, String, Link)>,
}

fn change_of(c: &Connection, repo: &str, hash: &str) -> Result<Option<String>, Problem> {
    let sql = "SELECT change_id FROM change_version WHERE repo = ?1 AND hash = ?2";
    Ok(c.prepare_cached(sql)?.query_row((repo, hash), |r| r.get(0)).optional()?)
}

/// The change of `hash`, which gets a row as a first version when it has none.
fn first(tx: &Transaction, repo: &str, hash: &str, at: i64) -> Result<String, Problem> {
    if let Some(change) = change_of(tx, repo, hash)? {
        return Ok(change);
    }
    let change = first_id(hash);
    tx.execute(
        "INSERT INTO change_version VALUES (?1, ?2, ?3, 1, NULL, '', ?4)",
        params![repo, hash, change, at],
    )?;
    Ok(change)
}

/// `new` is the next version of the change of `old`, unless it is a version of one already.
fn next(tx: &Transaction, repo: &str, old: &str, new: &str, how: &str, at: i64) -> Result<(), Problem> {
    if change_of(tx, repo, new)?.is_some() {
        return Ok(());
    }
    let change = first(tx, repo, old, at)?;
    tx.execute(
        "INSERT INTO change_version SELECT ?1, ?2, ?3, max(number) + 1, ?4, ?5, ?6
         FROM change_version WHERE repo = ?1 AND change_id = ?3",
        params![repo, new, change, old, how, at],
    )?;
    Ok(())
}
