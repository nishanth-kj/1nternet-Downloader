pub mod downloads;
pub mod segments;
pub mod tags;
pub mod torrents;

use crate::exception::{DatabaseException, Result};
use diesel::connection::SimpleConnection;
use diesel::sqlite::SqliteConnection;

/// Creates any missing tables (existing databases are left as they are).
pub fn init_schema(conn: &mut SqliteConnection) -> Result<()> {
    for (name, sql) in [
        ("downloads", downloads::CREATE_TABLE_SQL),
        ("torrents", torrents::CREATE_TABLE_SQL),
        ("segments", segments::CREATE_TABLE_SQL),
        ("tags", tags::CREATE_TABLE_SQL),
    ] {
        conn.batch_execute(sql)
            .map_err(|e| DatabaseException::Sqlite(format!("Failed to create {} table: {}", name, e)))?;
    }
    Ok(())
}

pub use downloads::{
    delete_download_by_id, insert_download, select_all_downloads, select_download_by_id,
    update_download_destination, update_download_progress, update_download_status,
    CREATE_TABLE_SQL as CREATE_DOWNLOADS_TABLE_SQL, DownloadId, DownloadItem, DownloadStatus,
};
pub use segments::{
    delete_segments_by_download_id, save_segments, select_segments_by_download_id,
    CREATE_TABLE_SQL as CREATE_SEGMENTS_TABLE_SQL, SegmentItem,
};
pub use torrents::{
    delete_torrent_by_id, insert_torrent, select_all_torrents, select_torrent_by_id,
    update_torrent_progress, CREATE_TABLE_SQL as CREATE_TORRENTS_TABLE_SQL, TorrentItem,
};
