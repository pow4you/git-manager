//! The app's two SQLite databases (backend rework, step 4):
//!
//! - `app.db` in the config dir: what the user made (settings, repositories, profiles, the
//!   queue). The open app and the headless `--run-queue` mode both use it.
//! - `cache.db` in the cache dir: copies of what git, the forges and the remotes said. Deleting it only
//!   makes the next start slower.
//!
//! The tables are in numbered files (`app/001_first.sql`): a database that is behind gets the
//! missing ones when it is opened. A file that was released is never changed; a new one is
//! added after it. The SQL that reads and writes a table is in the service that owns it.
//!
//! A [`Db`] is opened when first used. One change runs at a time, in a transaction that holds
//! the database's write lock from its start, so what a change reads cannot be changed under it,
//! not even by another process. Reads have connections of their own and never wait for a change
//! (SQLite's write-ahead log).

mod import;

use std::collections::HashSet;
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex, MutexGuard};
use std::time::Duration;

use rusqlite::{Connection, ErrorCode, OpenFlags, Transaction, TransactionBehavior};

/// How long to wait for a change of another process.
const BUSY: Duration = Duration::from_secs(5);
/// How many idle connections for reading are kept.
const READERS: usize = 4;

/// The tables of `app.db`, one file per version.
const APP: &[&str] = &[include_str!("app/001_first.sql"), include_str!("app/002_changes.sql")];
/// The tables of `cache.db`, one file per version.
const CACHE: &[&str] = &[
    include_str!("cache/001_first.sql"),
    include_str!("cache/002_saved_answers.sql"),
    include_str!("cache/003_coverage.sql"),
    include_str!("cache/004_commit_checks.sql"),
];

/// Why a read or change failed, as text the frontend can show. Lets a change use `?` on SQLite's
/// errors as well as refuse with a message of its own.
#[derive(Debug, PartialEq)]
pub struct Problem(String);

impl From<rusqlite::Error> for Problem {
    fn from(e: rusqlite::Error) -> Self {
        Self(match e.sqlite_error_code() {
            Some(ErrorCode::DatabaseBusy | ErrorCode::DatabaseLocked) => {
                "The app's data is being changed by another Git Manager; try again.".into()
            }
            _ => format!("The app's database: {e}"),
        })
    }
}

impl From<serde_json::Error> for Problem {
    fn from(e: serde_json::Error) -> Self {
        Self(format!(
            "The app's database holds something unexpected: {e}"
        ))
    }
}

impl From<String> for Problem {
    fn from(e: String) -> Self {
        Self(e)
    }
}

impl From<&str> for Problem {
    fn from(e: &str) -> Self {
        Self(e.into())
    }
}

impl From<Problem> for String {
    fn from(e: Problem) -> Self {
        e.0
    }
}

/// One database. Clones are the same one.
#[derive(Clone)]
pub struct Db(Arc<Inner>);

struct Inner {
    /// None for a database in memory, which is gone with the app.
    file: Option<PathBuf>,
    /// Its tables, one entry per version.
    versions: &'static [&'static str],
    /// A copy that can be made again: thrown away when it is damaged.
    is_cache: bool,
    /// The connection changes use; None until the first use.
    writer: Mutex<Option<Connection>>,
    /// Whether the file is there with its tables up to date, so that reads need no writer.
    ready: AtomicBool,
    /// Idle connections for reading.
    readers: Mutex<Vec<Connection>>,
    /// The JSON files that need no look any more (see [`Db::import`]).
    imported: Mutex<HashSet<&'static str>>,
}

impl Default for Db {
    /// A cache in memory, for a context on its own.
    fn default() -> Self {
        Self::cache(None)
    }
}

impl Db {
    fn new(file: Option<PathBuf>, versions: &'static [&'static str], is_cache: bool) -> Self {
        Self(Arc::new(Inner {
            file,
            versions,
            is_cache,
            writer: Mutex::default(),
            ready: AtomicBool::new(false),
            readers: Mutex::default(),
            imported: Mutex::default(),
        }))
    }

    /// `app.db` in the config dir `dir`.
    pub fn app(dir: &Path) -> Self {
        Self::new(Some(dir.join("app.db")), APP, false)
    }

    /// The tables of `app.db` in memory, for a context on its own.
    pub fn app_in_memory() -> Self {
        Self::new(None, APP, false)
    }

    /// `cache.db` in the cache dir `dir`; without one, a cache that lasts as long as the app
    /// runs.
    pub fn cache(dir: Option<&Path>) -> Self {
        Self::new(dir.map(|d| d.join("cache.db")), CACHE, true)
    }

    /// The folder it is in; none for one in memory.
    pub fn folder(&self) -> Option<PathBuf> {
        self.0.file.as_ref()?.parent().map(Path::to_path_buf)
    }

    /// Close its files, so that a test can remove their folder. The next use opens them again.
    #[cfg(test)]
    pub fn close(&self) {
        lock(&self.0.readers).clear();
        self.0.ready.store(false, Ordering::Release);
        *lock(&self.0.writer) = None;
    }

    /// Read with `f`. It sees the database as it was when its first query ran.
    pub fn read<T>(&self, f: impl FnOnce(&Connection) -> Result<T, Problem>) -> Result<T, String> {
        let Some(file) = &self.0.file else {
            let only = self.writer()?;
            return Ok(f(open_in(&only))?);
        };
        if !self.0.ready.load(Ordering::Acquire) {
            // Makes the file and brings its tables up to date.
            drop(self.writer()?);
        }
        let idle = lock(&self.0.readers).pop();
        let mut reader = match idle {
            Some(c) => c,
            None => open_reader(file).map_err(Problem::from)?,
        };
        let out = reader
            .transaction()
            .map_err(Problem::from)
            .and_then(|tx| f(&tx));
        let mut idle = lock(&self.0.readers);
        if idle.len() < READERS {
            idle.push(reader);
        }
        Ok(out?)
    }

    /// Change it with `f`: all of it when `f` succeeds, nothing when it fails.
    pub fn change<T>(
        &self,
        f: impl FnOnce(&Transaction) -> Result<T, Problem>,
    ) -> Result<T, String> {
        let mut writer = self.writer()?;
        let writer = writer.as_mut().expect("opened just now");
        let tx = writer
            .transaction_with_behavior(TransactionBehavior::Immediate)
            .map_err(Problem::from)?;
        let out = f(&tx)?;
        tx.commit().map_err(Problem::from)?;
        Ok(out)
    }

    /// The connection for changes, opened when it is not yet (it holds one from here on). When
    /// opening fails, the next call tries again.
    fn writer(&self) -> Result<MutexGuard<'_, Option<Connection>>, String> {
        let mut writer = lock(&self.0.writer);
        if writer.is_none() {
            *writer = Some(self.open()?);
            self.0.ready.store(true, Ordering::Release);
        }
        Ok(writer)
    }

    fn open(&self) -> Result<Connection, Problem> {
        let Some(file) = &self.0.file else {
            let mut db = Connection::open_in_memory()?;
            update_tables(&mut db, self.0.versions)?;
            return Ok(db);
        };
        match open_writer(file, self.0.versions, self.0.is_cache) {
            Err(Opening::Damaged) if self.0.is_cache => {
                log::warn!("{} is damaged; starting an empty one", file.display());
                for end in ["", "-wal", "-shm"] {
                    let mut name = file.clone().into_os_string();
                    name.push(end);
                    let _ = std::fs::remove_file(name);
                }
                open_writer(file, self.0.versions, true)
            }
            other => other,
        }
        .map_err(|e| format!("Could not open {}: {}", file.display(), Problem::from(e).0).into())
    }
}

/// Why a database could not be opened.
enum Opening {
    /// The file is not a database, or a broken one.
    Damaged,
    Failed(Problem),
}

impl From<rusqlite::Error> for Opening {
    fn from(e: rusqlite::Error) -> Self {
        match e.sqlite_error_code() {
            Some(ErrorCode::NotADatabase | ErrorCode::DatabaseCorrupt) => Self::Damaged,
            _ => Self::Failed(e.into()),
        }
    }
}

impl From<Opening> for Problem {
    fn from(e: Opening) -> Self {
        match e {
            Opening::Damaged => "it is damaged and cannot be read.".into(),
            Opening::Failed(p) => p,
        }
    }
}

fn open_writer(file: &Path, versions: &[&str], is_cache: bool) -> Result<Connection, Opening> {
    if let Some(dir) = file.parent() {
        std::fs::create_dir_all(dir).map_err(|e| Opening::Failed(e.to_string().into()))?;
    }
    let mut db = Connection::open(file)?;
    db.busy_timeout(BUSY)?;
    use_write_ahead_log(&db)?;
    // A cache may lose its last changes when the power goes; the user's data may not.
    db.pragma_update(
        None,
        "synchronous",
        if is_cache { "NORMAL" } else { "FULL" },
    )?;
    update_tables(&mut db, versions)?;
    Ok(db)
}

/// Switch the file to a write-ahead log. SQLite does not wait here when another process has just
/// opened the new file, so this does.
fn use_write_ahead_log(db: &Connection) -> rusqlite::Result<()> {
    let mut tries = 0;
    loop {
        match db.pragma_update(None, "journal_mode", "WAL") {
            Err(e) if tries < 100 && e.sqlite_error_code() == Some(ErrorCode::DatabaseBusy) => {
                tries += 1;
                std::thread::sleep(BUSY / 100);
            }
            other => return other,
        }
    }
}

fn open_reader(file: &Path) -> rusqlite::Result<Connection> {
    let db = Connection::open_with_flags(
        file,
        OpenFlags::SQLITE_OPEN_READ_ONLY | OpenFlags::SQLITE_OPEN_NO_MUTEX,
    )?;
    db.busy_timeout(BUSY)?;
    Ok(db)
}

/// How many version files the database has.
fn version(db: &Connection) -> rusqlite::Result<usize> {
    let n: u32 = db.query_row("PRAGMA user_version", [], |r| r.get(0))?;
    Ok(n as usize)
}

/// Run the version files the database does not have yet, all or none of them. SQLite's
/// `user_version` counts the ones it has.
fn update_tables(db: &mut Connection, versions: &[&str]) -> Result<(), Opening> {
    // Looked at without the write lock first: mostly there is nothing to do, and then this does
    // not wait for another process's change.
    if version(db)? == versions.len() {
        return Ok(());
    }
    let tx = db.transaction_with_behavior(TransactionBehavior::Immediate)?;
    let Some(missing) = versions.get(version(&tx)?..) else {
        return Err(Opening::Failed(
            "it was made by a newer version of Git Manager.".into(),
        ));
    };
    for sql in missing {
        tx.execute_batch(sql)?;
    }
    tx.pragma_update(None, "user_version", versions.len() as u32)?;
    Ok(tx.commit()?)
}

/// The connection in `writer`, which [`Db::writer`] opened.
fn open_in(writer: &Option<Connection>) -> &Connection {
    writer.as_ref().expect("opened just now")
}

fn lock<T>(m: &Mutex<T>) -> MutexGuard<'_, T> {
    m.lock().unwrap_or_else(|e| e.into_inner())
}

/// How the caches name a repository: its folder with `/` between names, in lower case where the
/// file system ignores case. Windows writes the real path of a folder (`canonicalize`) with `\\?\`
/// in front, which git does not; both are the same folder.
pub fn repo_key(repo: &Path) -> String {
    let path = repo.to_string_lossy().replace('\\', "/");
    let path = match path.strip_prefix("//?/UNC/") {
        Some(share) => format!("//{share}"),
        None => path.strip_prefix("//?/").unwrap_or(&path).to_string(),
    };
    let path = path.trim_end_matches('/');
    if cfg!(any(windows, target_os = "macos")) {
        path.to_lowercase()
    } else {
        path.to_string()
    }
}

#[cfg(test)]
mod tests;
