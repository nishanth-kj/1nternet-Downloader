use crate::constants::DownloadStatus;
use crate::exception::{DatabaseException, Result};
use crate::model::database::downloads::DownloadId;
use diesel::prelude::*;
use diesel::sqlite::{Sqlite, SqliteConnection};
use serde::{Deserialize, Serialize};

diesel::table! {
    torrents (torrent_id) {
        torrent_id -> BigInt,
        info_hash -> Text,
        name -> Text,
        save_path -> Text,
        total_bytes -> BigInt,
        downloaded_bytes -> BigInt,
        status -> Integer,
        seed_ratio -> Float,
        created_at -> BigInt,
    }
}

/// One row of the `torrents` table.
#[derive(Debug, Clone, Serialize, Deserialize, Queryable, Selectable, Insertable)]
#[diesel(table_name = torrents, check_for_backend(Sqlite))]
pub struct TorrentItem {
    /// Assigned by SQLite on insert.
    #[diesel(column_name = torrent_id, skip_insertion)]
    pub id: DownloadId,
    pub info_hash: String,
    pub name: String,
    pub save_path: String,
    pub total_bytes: i64,
    pub downloaded_bytes: i64,
    pub status: DownloadStatus,
    pub seed_ratio: f32,
    pub created_at: i64,
}

impl TorrentItem {
    pub fn new(info_hash: String, name: String, save_path: String) -> Self {
        Self {
            id: 0,
            info_hash,
            name,
            save_path,
            total_bytes: 0,
            downloaded_bytes: 0,
            status: DownloadStatus::Queued,
            seed_ratio: 0.0,
            created_at: chrono::Utc::now().timestamp(),
        }
    }
}

/// Creates the table if it doesn't exist (run once at startup by `init_schema`).
pub const CREATE_TABLE_SQL: &str = "
    CREATE TABLE IF NOT EXISTS torrents (
        torrent_id INTEGER PRIMARY KEY AUTOINCREMENT,
        info_hash TEXT NOT NULL UNIQUE,
        name TEXT NOT NULL,
        save_path TEXT NOT NULL,
        total_bytes INTEGER DEFAULT 0,
        downloaded_bytes INTEGER DEFAULT 0,
        status INTEGER DEFAULT 0,
        seed_ratio REAL DEFAULT 0.0,
        created_at INTEGER
    );
";

fn db_err(context: &str, e: diesel::result::Error) -> crate::exception::IdmException {
    DatabaseException::Sqlite(format!("{}: {}", context, e)).into()
}

pub fn insert_torrent(conn: &mut SqliteConnection, item: &TorrentItem) -> Result<DownloadId> {
    diesel::insert_into(torrents::table)
        .values(item)
        .returning(torrents::torrent_id)
        .get_result(conn)
        .map_err(|e| db_err("Failed to insert torrent", e))
}

pub fn select_torrent_by_id(conn: &mut SqliteConnection, id: DownloadId) -> Result<Option<TorrentItem>> {
    torrents::table
        .find(id)
        .select(TorrentItem::as_select())
        .first(conn)
        .optional()
        .map_err(|e| db_err("Failed to query torrent", e))
}

/// Newest first.
pub fn select_all_torrents(conn: &mut SqliteConnection) -> Result<Vec<TorrentItem>> {
    torrents::table
        .order(torrents::created_at.desc())
        .select(TorrentItem::as_select())
        .load(conn)
        .map_err(|e| db_err("Failed to list torrents", e))
}

pub fn delete_torrent_by_id(conn: &mut SqliteConnection, id: DownloadId) -> Result<()> {
    diesel::delete(torrents::table.find(id))
        .execute(conn)
        .map(|_| ())
        .map_err(|e| db_err("Failed to delete torrent", e))
}

pub fn update_torrent_progress(
    conn: &mut SqliteConnection,
    id: DownloadId,
    downloaded_bytes: u64,
    status: DownloadStatus,
    seed_ratio: f32,
) -> Result<()> {
    diesel::update(torrents::table.find(id))
        .set((
            torrents::downloaded_bytes.eq(downloaded_bytes as i64),
            torrents::status.eq(status),
            torrents::seed_ratio.eq(seed_ratio),
        ))
        .execute(conn)
        .map(|_| ())
        .map_err(|e| db_err("Failed to update torrent progress", e))
}
