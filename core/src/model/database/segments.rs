use crate::exception::{DatabaseException, Result};
use crate::model::database::downloads::DownloadId;
use diesel::prelude::*;
use diesel::sqlite::{Sqlite, SqliteConnection};
use serde::{Deserialize, Serialize};

diesel::table! {
    segments (download_id, segment_id) {
        download_id -> BigInt,
        segment_id -> Integer,
        start_offset -> BigInt,
        end_offset -> BigInt,
        downloaded_bytes -> BigInt,
        is_completed -> Bool,
    }
}

/// One row of the `segments` table: a saved part of a segmented download.
#[derive(Debug, Clone, Serialize, Deserialize, Queryable, Selectable, Insertable)]
#[diesel(table_name = segments, check_for_backend(Sqlite))]
pub struct SegmentItem {
    pub download_id: DownloadId,
    pub segment_id: i32,
    pub start_offset: i64,
    pub end_offset: i64,
    pub downloaded_bytes: i64,
    pub is_completed: bool,
}

/// Creates the table if it doesn't exist (run once at startup by `init_schema`).
pub const CREATE_TABLE_SQL: &str = "
    CREATE TABLE IF NOT EXISTS segments (
        download_id INTEGER NOT NULL,
        segment_id INTEGER NOT NULL,
        start_offset INTEGER NOT NULL,
        end_offset INTEGER NOT NULL,
        downloaded_bytes INTEGER DEFAULT 0,
        is_completed INTEGER DEFAULT 0,
        PRIMARY KEY (download_id, segment_id),
        FOREIGN KEY (download_id) REFERENCES downloads(downloads_id) ON DELETE CASCADE
    );
";

fn db_err(context: &str, e: diesel::result::Error) -> crate::exception::IdmException {
    DatabaseException::Sqlite(format!("{}: {}", context, e)).into()
}

/// Saves (inserts or replaces) every segment of a download in one transaction.
pub fn save_segments(conn: &mut SqliteConnection, download_id: DownloadId, items: &[SegmentItem]) -> Result<()> {
    conn.transaction::<_, diesel::result::Error, _>(|c| {
        for item in items {
            let row = SegmentItem { download_id, ..item.clone() };
            diesel::replace_into(segments::table).values(&row).execute(c)?;
        }
        Ok(())
    })
    .map_err(|e| db_err("Failed to save segments", e))
}

/// Segments of one download, in order.
pub fn select_segments_by_download_id(conn: &mut SqliteConnection, download_id: DownloadId) -> Result<Vec<SegmentItem>> {
    segments::table
        .filter(segments::download_id.eq(download_id))
        .order(segments::segment_id.asc())
        .select(SegmentItem::as_select())
        .load(conn)
        .map_err(|e| db_err("Failed to list segments", e))
}

pub fn delete_segments_by_download_id(conn: &mut SqliteConnection, download_id: DownloadId) -> Result<()> {
    diesel::delete(segments::table.filter(segments::download_id.eq(download_id)))
        .execute(conn)
        .map(|_| ())
        .map_err(|e| db_err("Failed to delete segments", e))
}
