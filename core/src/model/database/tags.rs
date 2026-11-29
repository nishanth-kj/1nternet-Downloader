use crate::exception::Result;
use crate::model::database::db_err;
use crate::model::database::downloads::{downloads, DownloadId, DownloadItem};
use diesel::connection::SimpleConnection;
use diesel::prelude::*;
use diesel::sqlite::{Sqlite, SqliteConnection};
use serde::{Deserialize, Serialize};

diesel::table! {
    tags (tag_id) {
        tag_id -> BigInt,
        download_id -> BigInt,
        tag -> Text,
    }
}

diesel::joinable!(tags -> downloads (download_id));
diesel::allow_tables_to_appear_in_same_query!(tags, downloads);

/// One row of the `tags` table: a label the user gave a download or torrent.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, Queryable, Selectable, Insertable)]
#[diesel(table_name = tags, check_for_backend(Sqlite))]
pub struct TagItem {
    /// Assigned by SQLite on insert.
    #[diesel(skip_insertion)]
    pub tag_id: i64,
    pub download_id: DownloadId,
    pub tag: String,
}

impl TagItem {
    /// Diesel can't create tables, so this one statement is SQL.
    const CREATE_TABLE_SQL: &'static str = "
        CREATE TABLE IF NOT EXISTS tags (
            tag_id INTEGER PRIMARY KEY AUTOINCREMENT,
            download_id INTEGER NOT NULL REFERENCES downloads (download_id) ON DELETE CASCADE,
            tag TEXT NOT NULL,
            UNIQUE (download_id, tag)
        );
        CREATE INDEX IF NOT EXISTS tags_tag_idx ON tags (tag);
    ";

    /// Databases from the first tags version keyed the table on (download, tag) with no
    /// `tag_id`; their rows are copied into the new table.
    const UPGRADE_SQL: &'static str = "
        ALTER TABLE tags RENAME TO tags_old;
        CREATE TABLE tags (
            tag_id INTEGER PRIMARY KEY AUTOINCREMENT,
            download_id INTEGER NOT NULL REFERENCES downloads (download_id) ON DELETE CASCADE,
            tag TEXT NOT NULL,
            UNIQUE (download_id, tag)
        );
        INSERT INTO tags (download_id, tag)
            SELECT download_id, tag FROM tags_old WHERE download_id IN (SELECT download_id FROM downloads);
        DROP TABLE tags_old;
    ";

    pub fn create_table(conn: &mut SqliteConnection) -> Result<()> {
        if let Err(e) = conn.batch_execute("SELECT tag_id FROM tags LIMIT 0;") {
            if e.to_string().contains("no such column") {
                conn.transaction(|c| c.batch_execute(Self::UPGRADE_SQL))
                    .map_err(|e| db_err("Failed to upgrade tags table", e))?;
            }
        }
        conn.batch_execute(Self::CREATE_TABLE_SQL).map_err(|e| db_err("Failed to create tags table", e))
    }

    /// Every tag row, grouped by download.
    pub fn all(conn: &mut SqliteConnection) -> Result<Vec<Self>> {
        tags::table
            .order((tags::download_id, tags::tag))
            .select(Self::as_select())
            .load(conn)
            .map_err(|e| db_err("Failed to read tags", e))
    }

    pub fn for_download(conn: &mut SqliteConnection, download_id: DownloadId) -> Result<Vec<Self>> {
        tags::table
            .filter(tags::download_id.eq(download_id))
            .order(tags::tag)
            .select(Self::as_select())
            .load(conn)
            .map_err(|e| db_err("Failed to read tags", e))
    }

    /// Downloads carrying `tag` (join with `downloads`), newest first.
    pub fn downloads_with_tag(conn: &mut SqliteConnection, tag: &str) -> Result<Vec<DownloadItem>> {
        tags::table
            .inner_join(downloads::table)
            .filter(tags::tag.eq(tag))
            .order(downloads::created_at.desc())
            .select(DownloadItem::as_select())
            .load(conn)
            .map_err(|e| db_err("Failed to read tagged downloads", e))
    }

    /// Replaces every tag of one download with `new_tags`.
    pub fn replace_for_download(conn: &mut SqliteConnection, download_id: DownloadId, new_tags: &[String]) -> Result<()> {
        conn.transaction(|c| {
            diesel::delete(tags::table.filter(tags::download_id.eq(download_id))).execute(c)?;
            let rows: Vec<TagItem> =
                new_tags.iter().map(|t| TagItem { tag_id: 0, download_id, tag: t.clone() }).collect();
            diesel::insert_into(tags::table).values(&rows).execute(c)?;
            Ok(())
        })
        .map_err(|e| db_err("Failed to save tags", e))
    }

    pub fn delete_for_download(conn: &mut SqliteConnection, download_id: DownloadId) -> Result<()> {
        diesel::delete(tags::table.filter(tags::download_id.eq(download_id)))
            .execute(conn)
            .map(|_| ())
            .map_err(|e| db_err("Failed to delete tags", e))
    }

    /// Splits what the user typed ("work, linux iso,  Work") into clean, unique tags.
    pub fn parse(input: &str) -> Vec<String> {
        let mut out: Vec<String> = Vec::new();
        for t in input.split(',').map(|t| t.split_whitespace().collect::<Vec<_>>().join(" ")) {
            if !t.is_empty() && !out.iter().any(|o| o.eq_ignore_ascii_case(&t)) {
                out.push(t);
            }
        }
        out
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn db() -> SqliteConnection {
        let mut c = SqliteConnection::establish(":memory:").unwrap();
        c.batch_execute("PRAGMA foreign_keys = ON;").unwrap();
        DownloadItem::create_table(&mut c).unwrap();
        TagItem::create_table(&mut c).unwrap();
        c
    }

    #[test]
    fn parses_tags() {
        assert_eq!(TagItem::parse(" work, linux   iso ,Work,, "), vec!["work".to_string(), "linux iso".to_string()]);
        assert!(TagItem::parse(" , ").is_empty());
    }

    #[test]
    fn replaces_joins_and_cascades() {
        let mut c = db();
        let a = DownloadItem::new("u1".into(), "d".into(), "a.zip".into()).insert(&mut c).unwrap();
        let b = DownloadItem::new("u2".into(), "d".into(), "b.zip".into()).insert(&mut c).unwrap();
        TagItem::replace_for_download(&mut c, a, &["x".into(), "y".into()]).unwrap();
        TagItem::replace_for_download(&mut c, b, &["x".into()]).unwrap();
        TagItem::replace_for_download(&mut c, a, &["z".into()]).unwrap();
        let tags: Vec<String> = TagItem::all(&mut c).unwrap().into_iter().map(|t| t.tag).collect();
        assert_eq!(tags, vec!["z", "x"]);
        assert_eq!(TagItem::downloads_with_tag(&mut c, "x").unwrap()[0].filename, "b.zip");
        DownloadItem::delete(&mut c, b).unwrap();
        assert!(TagItem::for_download(&mut c, b).unwrap().is_empty());
    }

    #[test]
    fn upgrades_old_tags_table() {
        let mut c = SqliteConnection::establish(":memory:").unwrap();
        DownloadItem::create_table(&mut c).unwrap();
        let id = DownloadItem::new("u".into(), "d".into(), "f".into()).insert(&mut c).unwrap();
        c.batch_execute(&format!(
            "CREATE TABLE tags (download_id INTEGER NOT NULL, tag TEXT NOT NULL, PRIMARY KEY (download_id, tag));
             INSERT INTO tags VALUES ({id}, 'kept'), (999, 'orphan');"
        ))
        .unwrap();
        TagItem::create_table(&mut c).unwrap();
        let rows = TagItem::all(&mut c).unwrap();
        assert_eq!(rows.len(), 1);
        assert_eq!(rows[0].tag, "kept");
        assert!(rows[0].tag_id > 0);
    }
}
