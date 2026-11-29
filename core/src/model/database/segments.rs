use crate::exception::Result;
use crate::model::database::db_err;
use crate::model::database::downloads::{downloads, DownloadId};
use diesel::connection::SimpleConnection;
use diesel::prelude::*;
use diesel::sqlite::{Sqlite, SqliteConnection};
use serde::{Deserialize, Serialize};

diesel::table! {
    segments (segment_id) {
        segment_id -> BigInt,
        download_id -> BigInt,
        segment_index -> Integer,
        start_offset -> BigInt,
        end_offset -> BigInt,
        downloaded_bytes -> BigInt,
        is_completed -> Bool,
    }
}

diesel::joinable!(segments -> downloads (download_id));
diesel::allow_tables_to_appear_in_same_query!(segments, downloads);

/// One row of the `segments` table: a saved part of a segmented download.
#[derive(Debug, Clone, Serialize, Deserialize, Queryable, Selectable, Insertable)]
#[diesel(table_name = segments, check_for_backend(Sqlite))]
pub struct SegmentItem {
    /// Assigned by SQLite on insert.
    #[diesel(skip_insertion)]
    pub segment_id: i64,
    pub download_id: DownloadId,
    /// Position of the part within its download (0, 1, 2, …).
    pub segment_index: i32,
    pub start_offset: i64,
    pub end_offset: i64,
    pub downloaded_bytes: i64,
    pub is_completed: bool,
}

impl SegmentItem {
    /// Diesel can't create tables, so this one statement is SQL.
    const CREATE_TABLE_SQL: &'static str = "
        CREATE TABLE IF NOT EXISTS segments (
            segment_id INTEGER PRIMARY KEY AUTOINCREMENT,
            download_id INTEGER NOT NULL REFERENCES downloads (download_id) ON DELETE CASCADE,
            segment_index INTEGER NOT NULL,
            start_offset INTEGER NOT NULL,
            end_offset INTEGER NOT NULL,
            downloaded_bytes INTEGER NOT NULL DEFAULT 0,
            is_completed INTEGER NOT NULL DEFAULT 0,
            UNIQUE (download_id, segment_index)
        );
    ";

    /// Creates the table. Databases from earlier versions had a (download, index) key
    /// and no `segment_id`; that table only ever held resume hints, so it is recreated.
    pub fn create_table(conn: &mut SqliteConnection) -> Result<()> {
        if let Err(e) = conn.batch_execute("SELECT segment_index FROM segments LIMIT 0;") {
            if e.to_string().contains("no such column") {
                conn.batch_execute("DROP TABLE segments;").map_err(|e| db_err("Failed to upgrade segments table", e))?;
            }
        }
        conn.batch_execute(Self::CREATE_TABLE_SQL).map_err(|e| db_err("Failed to create segments table", e))
    }

    /// Replaces every saved segment of a download, in one transaction.
    pub fn save_all(conn: &mut SqliteConnection, download_id: DownloadId, items: &[SegmentItem]) -> Result<()> {
        conn.transaction::<_, diesel::result::Error, _>(|c| {
            diesel::delete(segments::table.filter(segments::download_id.eq(download_id))).execute(c)?;
            let rows: Vec<SegmentItem> = items.iter().map(|s| SegmentItem { download_id, ..s.clone() }).collect();
            diesel::insert_into(segments::table).values(&rows).execute(c)?;
            Ok(())
        })
        .map_err(|e| db_err("Failed to save segments", e))
    }

    /// Segments of one download, in order.
    pub fn for_download(conn: &mut SqliteConnection, download_id: DownloadId) -> Result<Vec<Self>> {
        segments::table
            .filter(segments::download_id.eq(download_id))
            .order(segments::segment_index.asc())
            .select(Self::as_select())
            .load(conn)
            .map_err(|e| db_err("Failed to list segments", e))
    }

    pub fn delete_for_download(conn: &mut SqliteConnection, download_id: DownloadId) -> Result<()> {
        diesel::delete(segments::table.filter(segments::download_id.eq(download_id)))
            .execute(conn)
            .map(|_| ())
            .map_err(|e| db_err("Failed to delete segments", e))
    }
}
