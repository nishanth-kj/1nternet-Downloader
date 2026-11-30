use crate::constants::DownloadStatus;
use crate::exception::Result;
use crate::model::database::db_err;
use diesel::connection::SimpleConnection;
use diesel::prelude::*;
use diesel::sqlite::{Sqlite, SqliteConnection};
use serde::{Deserialize, Serialize};

pub type DownloadId = i64;

diesel::table! {
    downloads (download_id) {
        download_id -> BigInt,
        url -> Text,
        destination -> Text,
        filename -> Text,
        total_bytes -> BigInt,
        downloaded_bytes -> BigInt,
        status -> Integer,
        mime_type -> Nullable<Text>,
        checksum -> Nullable<Text>,
        created_at -> BigInt,
        updated_at -> BigInt,
    }
}

/// One row of the `downloads` table. Torrents use it too (`mime_type` is
/// `application/x-bittorrent`, `url` the magnet or .torrent path, `destination` the folder).
#[derive(Debug, Clone, Serialize, Deserialize, Queryable, Selectable, Insertable)]
#[diesel(table_name = downloads, check_for_backend(Sqlite))]
pub struct DownloadItem {
    /// Assigned by SQLite on insert.
    #[diesel(skip_insertion)]
    pub download_id: DownloadId,
    pub url: String,
    pub destination: String,
    pub filename: String,
    pub total_bytes: i64,
    pub downloaded_bytes: i64,
    pub status: DownloadStatus,
    pub mime_type: Option<String>,
    pub checksum: Option<String>,
    pub created_at: i64,
    pub updated_at: i64,
}

impl DownloadItem {
    /// Diesel can't create tables, so this one statement is SQL.
    const CREATE_TABLE_SQL: &'static str = "
        CREATE TABLE IF NOT EXISTS downloads (
            download_id INTEGER PRIMARY KEY AUTOINCREMENT,
            url TEXT NOT NULL,
            destination TEXT NOT NULL,
            filename TEXT NOT NULL,
            total_bytes INTEGER NOT NULL DEFAULT 0,
            downloaded_bytes INTEGER NOT NULL DEFAULT 0,
            status INTEGER NOT NULL DEFAULT 0,
            mime_type TEXT,
            checksum TEXT,
            created_at INTEGER NOT NULL DEFAULT 0,
            updated_at INTEGER NOT NULL DEFAULT 0
        );
        CREATE INDEX IF NOT EXISTS downloads_created_at_idx ON downloads (created_at);
    ";

    pub fn new(url: String, destination: String, filename: String) -> Self {
        let now = chrono::Utc::now().timestamp();
        Self {
            download_id: 0,
            url,
            destination,
            filename,
            total_bytes: 0,
            downloaded_bytes: 0,
            status: DownloadStatus::Queued,
            mime_type: None,
            checksum: None,
            created_at: now,
            updated_at: now,
        }
    }

    /// Creates the table, and renames the old `downloads_id` key of databases made by
    /// earlier versions (SQLite updates the foreign keys that point at it).
    pub fn create_table(conn: &mut SqliteConnection) -> Result<()> {
        conn.batch_execute(Self::CREATE_TABLE_SQL).map_err(|e| db_err("Failed to create downloads table", e))?;
        match conn.batch_execute("ALTER TABLE downloads RENAME COLUMN downloads_id TO download_id;") {
            Err(e) if !e.to_string().contains("no such column") => Err(db_err("Failed to upgrade downloads table", e)),
            _ => Ok(()),
        }
    }

    /// Inserts the row and returns its new `download_id`.
    pub fn insert(&self, conn: &mut SqliteConnection) -> Result<DownloadId> {
        diesel::insert_into(downloads::table)
            .values(self)
            .returning(downloads::download_id)
            .get_result(conn)
            .map_err(|e| db_err("Failed to insert download", e))
    }

    pub fn find(conn: &mut SqliteConnection, download_id: DownloadId) -> Result<Option<Self>> {
        downloads::table
            .find(download_id)
            .select(Self::as_select())
            .first(conn)
            .optional()
            .map_err(|e| db_err("Failed to query download", e))
    }

    /// Newest first.
    pub fn all(conn: &mut SqliteConnection) -> Result<Vec<Self>> {
        downloads::table
            .order(downloads::created_at.desc())
            .select(Self::as_select())
            .load(conn)
            .map_err(|e| db_err("Failed to list downloads", e))
    }

    /// Downloads whose file name or address contains `text`, newest first.
    pub fn search(conn: &mut SqliteConnection, text: &str) -> Result<Vec<Self>> {
        let pattern = format!("%{}%", text.replace('\\', "\\\\").replace('%', "\\%").replace('_', "\\_"));
        downloads::table
            .filter(downloads::filename.like(&pattern).escape('\\').or(downloads::url.like(&pattern).escape('\\')))
            .order(downloads::created_at.desc())
            .select(Self::as_select())
            .load(conn)
            .map_err(|e| db_err("Failed to search downloads", e))
    }

    pub fn with_status(conn: &mut SqliteConnection, status: DownloadStatus) -> Result<Vec<Self>> {
        downloads::table
            .filter(downloads::status.eq(status))
            .order(downloads::created_at.desc())
            .select(Self::as_select())
            .load(conn)
            .map_err(|e| db_err("Failed to filter downloads", e))
    }

    pub fn count_with_status(conn: &mut SqliteConnection, status: DownloadStatus) -> Result<i64> {
        downloads::table
            .filter(downloads::status.eq(status))
            .count()
            .get_result(conn)
            .map_err(|e| db_err("Failed to count downloads", e))
    }

    pub fn update_progress(
        conn: &mut SqliteConnection,
        download_id: DownloadId,
        downloaded_bytes: u64,
        total_bytes: u64,
        status: DownloadStatus,
    ) -> Result<()> {
        diesel::update(downloads::table.find(download_id))
            .set((
                downloads::downloaded_bytes.eq(downloaded_bytes as i64),
                downloads::total_bytes.eq(total_bytes as i64),
                downloads::status.eq(status),
                downloads::updated_at.eq(chrono::Utc::now().timestamp()),
            ))
            .execute(conn)
            .map(|_| ())
            .map_err(|e| db_err("Failed to update progress", e))
    }

    pub fn update_status(conn: &mut SqliteConnection, download_id: DownloadId, status: DownloadStatus) -> Result<()> {
        diesel::update(downloads::table.find(download_id))
            .set((downloads::status.eq(status), downloads::updated_at.eq(chrono::Utc::now().timestamp())))
            .execute(conn)
            .map(|_| ())
            .map_err(|e| db_err("Failed to update status", e))
    }

    /// Stores the checksum the user expects for this download (checked when it finishes).
    pub fn update_checksum(conn: &mut SqliteConnection, download_id: DownloadId, checksum: &str) -> Result<()> {
        diesel::update(downloads::table.find(download_id))
            .set(downloads::checksum.eq(Some(checksum)))
            .execute(conn)
            .map(|_| ())
            .map_err(|e| db_err("Failed to save checksum", e))
    }

    /// Points a download at a new address (Edit address).
    pub fn update_url(conn: &mut SqliteConnection, download_id: DownloadId, url: &str) -> Result<()> {
        diesel::update(downloads::table.find(download_id))
            .set((downloads::url.eq(url), downloads::updated_at.eq(chrono::Utc::now().timestamp())))
            .execute(conn)
            .map(|_| ())
            .map_err(|e| db_err("Failed to update address", e))
    }

    /// Records a new location for a download's file (after "move finished files").
    pub fn update_destination(
        conn: &mut SqliteConnection,
        download_id: DownloadId,
        destination: &str,
        filename: &str,
    ) -> Result<()> {
        diesel::update(downloads::table.find(download_id))
            .set((
                downloads::destination.eq(destination),
                downloads::filename.eq(filename),
                downloads::updated_at.eq(chrono::Utc::now().timestamp()),
            ))
            .execute(conn)
            .map(|_| ())
            .map_err(|e| db_err("Failed to update destination", e))
    }

    /// Deletes the row; its segments and tags go with it (foreign keys cascade).
    pub fn delete(conn: &mut SqliteConnection, download_id: DownloadId) -> Result<()> {
        diesel::delete(downloads::table.find(download_id))
            .execute(conn)
            .map(|_| ())
            .map_err(|e| db_err("Failed to delete download", e))
    }
}
