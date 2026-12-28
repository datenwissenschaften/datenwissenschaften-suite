//! The data file: one SQLite database, created on first open, with a checked format version.

use crate::error::invalid;
use crate::{Error, Result};
use rusqlite::Connection;
use std::path::Path;
use suite_i18n::tr;

/// The data format this Toki reads and writes (`PRAGMA user_version`).
pub const SCHEMA_VERSION: i64 = 1;

const SCHEMA: &str = include_str!("schema.sql");

#[derive(Debug)]
pub struct Store {
    pub(crate) conn: Connection,
}

impl Store {
    /// Opens the data file at `path`, creating it and its folder when missing.
    pub fn open(path: &Path) -> Result<Self> {
        let shown = path.display().to_string();
        let failed = |reason: String| Error::Open { path: shown.clone(), reason };
        if let Some(dir) = path.parent() {
            std::fs::create_dir_all(dir).map_err(|e| failed(e.to_string()))?;
        }
        let conn = Connection::open(path).map_err(|e| failed(e.to_string()))?;
        // The first read of the header tells a database from any other file.
        let version: i64 = conn.pragma_query_value(None, "user_version", |r| r.get(0)).map_err(|e| failed(e.to_string()))?;
        // Plain rollback journal, not WAL: a sync folder only ever sees one file.
        conn.pragma_update_and_check(None, "journal_mode", "DELETE", |r| r.get::<_, String>(0))?;
        conn.pragma_update(None, "foreign_keys", true)?;
        match version {
            SCHEMA_VERSION => {}
            0 if is_empty(&conn)? => conn.execute_batch(SCHEMA)?,
            found if found > SCHEMA_VERSION => {
                return Err(Error::NewerSchema {
                    path: shown,
                    found,
                    known: SCHEMA_VERSION,
                });
            }
            _ => return Err(Error::Foreign { path: shown }),
        }
        Ok(Self { conn })
    }

    pub fn schema_version(&self) -> Result<i64> {
        Ok(self.conn.pragma_query_value(None, "user_version", |r| r.get(0))?)
    }

    pub fn journal_mode(&self) -> Result<String> {
        Ok(self.conn.pragma_query_value(None, "journal_mode", |r| r.get(0))?)
    }

    /// Writes a copy of all data to `path`, which must not exist yet.
    pub fn copy_to(&self, path: &Path) -> Result<()> {
        if path.exists() {
            return invalid(tr!("{path} already exists: choose a new file name", path = path.display()));
        }
        if let Some(dir) = path.parent() {
            std::fs::create_dir_all(dir).map_err(|e| Error::Open {
                path: dir.display().to_string(),
                reason: e.to_string(),
            })?;
        }
        self.conn.execute("VACUUM INTO ?1", [path.to_string_lossy()])?;
        Ok(())
    }
}

fn is_empty(conn: &Connection) -> Result<bool> {
    Ok(conn.query_row("SELECT count(*) = 0 FROM sqlite_master", [], |r| r.get(0))?)
}
