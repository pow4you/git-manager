//! Reading the JSON files the app kept its data in before `app.db`, once each.
//!
//! A file that was read is renamed (`repos.json` to `repos.json.imported`) and kept for one
//! version, in case someone goes back; the `imported` table has its name, so a file an older
//! Git Manager writes afterwards is left alone.

use std::path::Path;

use rusqlite::{OptionalExtension, Transaction};
use serde::de::DeserializeOwned;

use super::{Db, Problem, lock};
use crate::core::repo_state::now;

impl Db {
    /// Read `file`, next to the database, into it with `insert`, unless that was done before.
    /// Services call this before they use their table; after the first time it costs nothing.
    /// A file that is not valid is an error, and is tried again the next time.
    pub fn import<T: DeserializeOwned>(
        &self,
        file: &'static str,
        insert: impl FnOnce(&Transaction, T) -> Result<(), Problem>,
    ) -> Result<(), String> {
        // Held to the end, so that no one uses the table while the file is being read into it.
        let mut done = lock(&self.0.imported);
        if done.contains(file) {
            return Ok(());
        }
        let folder = self.0.file.as_deref().and_then(Path::parent);
        if let Some(path) = folder.map(|d| d.join(file)).filter(|p| p.exists()) {
            let read = self.change(|tx| {
                let before = tx
                    .query_row("SELECT 1 FROM imported WHERE file = ?1", [file], |_| Ok(()))
                    .optional()?;
                if before.is_some() {
                    return Ok(false);
                }
                let Some(text) = text_of(&path)? else {
                    return Ok(false);
                };
                let value = serde_json::from_str(&text)
                    .map_err(|e| format!("{} is not valid: {e}", path.display()))?;
                insert(tx, value)?;
                tx.execute(
                    "INSERT INTO imported (file, at) VALUES (?1, ?2)",
                    (file, now()),
                )?;
                Ok(true)
            })?;
            if read {
                keep_aside(&path);
            }
        }
        done.insert(file);
        Ok(())
    }
}

/// The file's text; None when another process has just read it and put it aside.
fn text_of(path: &Path) -> Result<Option<String>, Problem> {
    match std::fs::read_to_string(path) {
        Ok(text) => Ok(Some(text)),
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => Ok(None),
        Err(e) => Err(format!("Could not read {}: {e}", path.display()).into()),
    }
}

/// Rename a file that is in the database now.
fn keep_aside(path: &Path) {
    let mut name = path.as_os_str().to_owned();
    name.push(".imported");
    match std::fs::rename(path, &name) {
        Ok(()) => log::info!("{} is in app.db now", path.display()),
        // Its row in `imported` keeps it from being read again.
        Err(e) => log::warn!("could not rename {}: {e}", path.display()),
    }
}
