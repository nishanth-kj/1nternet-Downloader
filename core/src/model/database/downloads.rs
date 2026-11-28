pub use crate::constants::DownloadStatus;
use crate::exception::{DatabaseException, Result};
use diesel::prelude::*;
use diesel::sqlite::{Sqlite, SqliteConnection};
use serde::{Deserialize, Serialize};

pub type DownloadId = i64;

diesel::table! {
    downloads (downloads_id) {
        downloads_id -> BigInt,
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

/// One row of the `downloads` table; Diesel reads and writes it directly.
#[derive(Debug, Clone, Serialize, Deserialize, Queryable, Selectable, Insertable)]
#[diesel(table_name = downloads, check_for_backend(Sqlite))]
pub struct DownloadItem {
    /// Assigned by SQLite on insert.
    #[diesel(column_name = downloads_id, skip_insertion)]
    pub id: DownloadId,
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
    pub fn new(url: String, destination: String, filename: String) -> Self {
        let now = chrono::Utc::now().timestamp();
        Self {
            id: 0,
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
}

/// Creates the table if it doesn't exist (run once at startup by `init_schema`).
pub const CREATE_TABLE_SQL: &str = "
    CREATE TABLE IF NOT EXISTS downloads (
        downloads_id INTEGER PRIMARY KEY AUTOINCREMENT,
        url TEXT NOT NULL,
        destination TEXT NOT NULL,
        filename TEXT NOT NULL,
        total_bytes INTEGER DEFAULT 0,
        downloaded_bytes INTEGER DEFAULT 0,
        status INTEGER DEFAULT 0,
        mime_type TEXT,
        checksum TEXT,
        created_at INTEGER,
        updated_at INTEGER
    );
";

fn db_err(context: &str, e: diesel::result::Error) -> crate::exception::IdmException {
    DatabaseException::Sqlite(format!("{}: {}", context, e)).into()
}

pub fn insert_download(conn: &mut SqliteConnection, item: &DownloadItem) -> Result<DownloadId> {
    diesel::insert_into(downloads::table)
        .values(item)
        .returning(downloads::downloads_id)
        .get_result(conn)
        .map_err(|e| db_err("Failed to insert download", e))
}

pub fn update_download_progress(
    conn: &mut SqliteConnection,
    id: DownloadId,
    downloaded_bytes: u64,
    total_bytes: u64,
    status: DownloadStatus,
) -> Result<()> {
    diesel::update(downloads::table.find(id))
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

pub fn update_download_status(conn: &mut SqliteConnection, id: DownloadId, status: DownloadStatus) -> Result<()> {
    diesel::update(downloads::table.find(id))
        .set((downloads::status.eq(status), downloads::updated_at.eq(chrono::Utc::now().timestamp())))
        .execute(conn)
        .map(|_| ())
        .map_err(|e| db_err("Failed to update status", e))
}

/// Stores the checksum the user expects for this download (checked when it finishes).
pub fn update_download_checksum(conn: &mut SqliteConnection, id: DownloadId, checksum: &str) -> Result<()> {
    diesel::update(downloads::table.find(id))
        .set(downloads::checksum.eq(Some(checksum)))
        .execute(conn)
        .map(|_| ())
        .map_err(|e| db_err("Failed to save checksum", e))
}

/// Records a new location for a download's file (after "move finished files").
pub fn update_download_destination(
    conn: &mut SqliteConnection,
    id: DownloadId,
    destination: &str,
    filename: &str,
) -> Result<()> {
    diesel::update(downloads::table.find(id))
        .set((
            downloads::destination.eq(destination),
            downloads::filename.eq(filename),
            downloads::updated_at.eq(chrono::Utc::now().timestamp()),
        ))
        .execute(conn)
        .map(|_| ())
        .map_err(|e| db_err("Failed to update destination", e))
}

pub fn select_download_by_id(conn: &mut SqliteConnection, id: DownloadId) -> Result<Option<DownloadItem>> {
    downloads::table
        .find(id)
        .select(DownloadItem::as_select())
        .first(conn)
        .optional()
        .map_err(|e| db_err("Failed to query download", e))
}

/// Newest first.
pub fn select_all_downloads(conn: &mut SqliteConnection) -> Result<Vec<DownloadItem>> {
    downloads::table
        .order(downloads::created_at.desc())
        .select(DownloadItem::as_select())
        .load(conn)
        .map_err(|e| db_err("Failed to list downloads", e))
}

pub fn delete_download_by_id(conn: &mut SqliteConnection, id: DownloadId) -> Result<()> {
    diesel::delete(downloads::table.find(id))
        .execute(conn)
        .map(|_| ())
        .map_err(|e| db_err("Failed to delete download", e))
}
