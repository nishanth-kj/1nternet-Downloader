use crate::exception::{DatabaseException, Result};
use diesel::connection::SimpleConnection;
use diesel::Connection;
pub use diesel::sqlite::SqliteConnection;
use std::path::{Path, PathBuf};

/// Opens the app's SQLite database through Diesel.
pub struct DbConnection;

impl DbConnection {
    /// Opens (creating if needed) a database with WAL, foreign keys and a busy timeout.
    pub fn open<P: AsRef<Path>>(path: P) -> Result<SqliteConnection> {
        let path_ref = path.as_ref();
        if let Some(parent) = path_ref.parent() {
            let _ = std::fs::create_dir_all(parent);
        }
        let mut conn = SqliteConnection::establish(&path_ref.to_string_lossy()).map_err(|e| {
            DatabaseException::Sqlite(format!("Failed to open SQLite database at {:?}: {}", path_ref, e))
        })?;
        conn.batch_execute(
            "PRAGMA journal_mode = WAL;
             PRAGMA synchronous = NORMAL;
             PRAGMA foreign_keys = ON;
             PRAGMA temp_store = MEMORY;
             PRAGMA busy_timeout = 5000;",
        )
        .map_err(|e| DatabaseException::Sqlite(format!("Failed to configure SQLite connection pragmas: {}", e)))?;
        Ok(conn)
    }

    /// The database file in the app data folder.
    pub fn default_path() -> PathBuf {
        crate::config::Config::database_path()
    }

    pub fn open_default() -> Result<SqliteConnection> {
        Self::open(Self::default_path())
    }
}

pub fn connect_sqlite<P: AsRef<Path>>(path: P) -> Result<SqliteConnection> {
    DbConnection::open(path)
}

pub fn connect_default_sqlite() -> Result<SqliteConnection> {
    DbConnection::open_default()
}
