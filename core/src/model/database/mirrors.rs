use crate::exception::Result;
use crate::model::database::db_err;
use crate::model::database::downloads::{downloads, DownloadId};
use diesel::connection::SimpleConnection;
use diesel::prelude::*;
use diesel::sqlite::{Sqlite, SqliteConnection};
use serde::{Deserialize, Serialize};
use std::collections::HashMap;

diesel::table! {
    mirrors (mirror_id) {
        mirror_id -> BigInt,
        download_id -> BigInt,
        url -> Text,
    }
}

diesel::joinable!(mirrors -> downloads (download_id));
diesel::allow_tables_to_appear_in_same_query!(mirrors, downloads);

/// One row of the `mirrors` table: another address serving the same file as a download.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, Queryable, Selectable, Insertable)]
#[diesel(table_name = mirrors, check_for_backend(Sqlite))]
pub struct MirrorItem {
    /// Assigned by SQLite on insert.
    #[diesel(skip_insertion)]
    pub mirror_id: i64,
    pub download_id: DownloadId,
    pub url: String,
}

impl MirrorItem {
    /// Diesel can't create tables, so this one statement is SQL.
    const CREATE_TABLE_SQL: &'static str = "
        CREATE TABLE IF NOT EXISTS mirrors (
            mirror_id INTEGER PRIMARY KEY AUTOINCREMENT,
            download_id INTEGER NOT NULL REFERENCES downloads (download_id) ON DELETE CASCADE,
            url TEXT NOT NULL,
            UNIQUE (download_id, url)
        );
    ";

    pub fn create_table(conn: &mut SqliteConnection) -> Result<()> {
        conn.batch_execute(Self::CREATE_TABLE_SQL).map_err(|e| db_err("Failed to create mirrors table", e))
    }

    /// Mirror addresses of every download, in the order they were added.
    pub fn all_by_download(conn: &mut SqliteConnection) -> Result<HashMap<DownloadId, Vec<String>>> {
        let rows: Vec<Self> = mirrors::table
            .order(mirrors::mirror_id)
            .select(Self::as_select())
            .load(conn)
            .map_err(|e| db_err("Failed to read mirrors", e))?;
        let mut map: HashMap<DownloadId, Vec<String>> = HashMap::new();
        for r in rows {
            map.entry(r.download_id).or_default().push(r.url);
        }
        Ok(map)
    }

    pub fn for_download(conn: &mut SqliteConnection, download_id: DownloadId) -> Result<Vec<String>> {
        mirrors::table
            .filter(mirrors::download_id.eq(download_id))
            .order(mirrors::mirror_id)
            .select(mirrors::url)
            .load(conn)
            .map_err(|e| db_err("Failed to read mirrors", e))
    }

    /// Replaces the mirrors of one download.
    pub fn replace_for_download(conn: &mut SqliteConnection, download_id: DownloadId, urls: &[String]) -> Result<()> {
        conn.transaction(|c| {
            diesel::delete(mirrors::table.filter(mirrors::download_id.eq(download_id))).execute(c)?;
            let rows: Vec<MirrorItem> =
                urls.iter().map(|u| MirrorItem { mirror_id: 0, download_id, url: u.clone() }).collect();
            diesel::insert_into(mirrors::table).values(&rows).execute(c)?;
            Ok(())
        })
        .map_err(|e| db_err("Failed to save mirrors", e))
    }

    /// Splits what the user typed (spaces, commas or new lines) into unique http(s) addresses,
    /// leaving out `primary`. Returns the addresses and the pieces that weren't addresses.
    pub fn parse(input: &str, primary: &str) -> (Vec<String>, Vec<String>) {
        let mut urls: Vec<String> = Vec::new();
        let mut bad = Vec::new();
        for piece in input.split(|c: char| c.is_whitespace() || c == ',').filter(|p| !p.is_empty()) {
            let ok = url::Url::parse(piece).is_ok_and(|u| matches!(u.scheme(), "http" | "https"));
            if !ok {
                bad.push(piece.to_string());
            } else if piece != primary && !urls.iter().any(|u| u == piece) {
                urls.push(piece.to_string());
            }
        }
        (urls, bad)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::model::database::DownloadItem;

    #[test]
    fn parses_mirror_input() {
        let (urls, bad) = MirrorItem::parse(
            "https://a.example/f.iso, https://b.example/f.iso\nhttps://a.example/f.iso ftp://x/f main",
            "https://main.example/f.iso",
        );
        assert_eq!(urls, vec!["https://a.example/f.iso", "https://b.example/f.iso"]);
        assert_eq!(bad, vec!["ftp://x/f", "main"]);
        assert!(MirrorItem::parse("https://m/f", "https://m/f").0.is_empty());
    }

    #[test]
    fn saves_and_cascades() {
        let mut c = SqliteConnection::establish(":memory:").unwrap();
        c.batch_execute("PRAGMA foreign_keys = ON;").unwrap();
        DownloadItem::create_table(&mut c).unwrap();
        MirrorItem::create_table(&mut c).unwrap();
        let id = DownloadItem::new("u".into(), "d".into(), "f".into()).insert(&mut c).unwrap();
        MirrorItem::replace_for_download(&mut c, id, &["https://a/f".into(), "https://b/f".into()]).unwrap();
        assert_eq!(MirrorItem::for_download(&mut c, id).unwrap(), vec!["https://a/f", "https://b/f"]);
        assert_eq!(MirrorItem::all_by_download(&mut c).unwrap()[&id].len(), 2);
        DownloadItem::delete(&mut c, id).unwrap();
        assert!(MirrorItem::for_download(&mut c, id).unwrap().is_empty());
    }
}
