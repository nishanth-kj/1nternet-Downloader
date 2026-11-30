use crate::constants::DownloadStatus;
use crate::exception::Result;
use crate::model::database::db_err;
use diesel::connection::SimpleConnection;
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
    #[diesel(skip_insertion)]
    pub torrent_id: i64,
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
    /// Diesel can't create tables, so this one statement is SQL.
    const CREATE_TABLE_SQL: &'static str = "
        CREATE TABLE IF NOT EXISTS torrents (
            torrent_id INTEGER PRIMARY KEY AUTOINCREMENT,
            info_hash TEXT NOT NULL UNIQUE,
            name TEXT NOT NULL,
            save_path TEXT NOT NULL,
            total_bytes INTEGER NOT NULL DEFAULT 0,
            downloaded_bytes INTEGER NOT NULL DEFAULT 0,
            status INTEGER NOT NULL DEFAULT 0,
            seed_ratio REAL NOT NULL DEFAULT 0.0,
            created_at INTEGER NOT NULL DEFAULT 0
        );
    ";

    pub fn new(info_hash: String, name: String, save_path: String) -> Self {
        Self {
            torrent_id: 0,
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

    pub fn create_table(conn: &mut SqliteConnection) -> Result<()> {
        conn.batch_execute(Self::CREATE_TABLE_SQL).map_err(|e| db_err("Failed to create torrents table", e))
    }

    /// Inserts the row and returns its new `torrent_id`.
    pub fn insert(&self, conn: &mut SqliteConnection) -> Result<i64> {
        diesel::insert_into(torrents::table)
            .values(self)
            .returning(torrents::torrent_id)
            .get_result(conn)
            .map_err(|e| db_err("Failed to insert torrent", e))
    }

    pub fn find(conn: &mut SqliteConnection, torrent_id: i64) -> Result<Option<Self>> {
        torrents::table
            .find(torrent_id)
            .select(Self::as_select())
            .first(conn)
            .optional()
            .map_err(|e| db_err("Failed to query torrent", e))
    }

    pub fn find_by_info_hash(conn: &mut SqliteConnection, info_hash: &str) -> Result<Option<Self>> {
        torrents::table
            .filter(torrents::info_hash.eq(info_hash))
            .select(Self::as_select())
            .first(conn)
            .optional()
            .map_err(|e| db_err("Failed to query torrent", e))
    }

    /// Newest first.
    pub fn all(conn: &mut SqliteConnection) -> Result<Vec<Self>> {
        torrents::table
            .order(torrents::created_at.desc())
            .select(Self::as_select())
            .load(conn)
            .map_err(|e| db_err("Failed to list torrents", e))
    }

    pub fn update_progress(
        conn: &mut SqliteConnection,
        torrent_id: i64,
        downloaded_bytes: u64,
        status: DownloadStatus,
        seed_ratio: f32,
    ) -> Result<()> {
        diesel::update(torrents::table.find(torrent_id))
            .set((
                torrents::downloaded_bytes.eq(downloaded_bytes as i64),
                torrents::status.eq(status),
                torrents::seed_ratio.eq(seed_ratio),
            ))
            .execute(conn)
            .map(|_| ())
            .map_err(|e| db_err("Failed to update torrent progress", e))
    }

    pub fn delete(conn: &mut SqliteConnection, torrent_id: i64) -> Result<()> {
        diesel::delete(torrents::table.find(torrent_id))
            .execute(conn)
            .map(|_| ())
            .map_err(|e| db_err("Failed to delete torrent", e))
    }
}
