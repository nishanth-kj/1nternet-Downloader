use crate::exception::Result;
use crate::model::database::db_err;
use crate::model::database::downloads::{downloads, DownloadId};
use diesel::connection::SimpleConnection;
use diesel::prelude::*;
use diesel::sqlite::{Sqlite, SqliteConnection};
use serde::{Deserialize, Serialize};
use std::collections::HashMap;

diesel::table! {
    comments (comment_id) {
        comment_id -> BigInt,
        download_id -> BigInt,
        text -> Text,
    }
}

diesel::joinable!(comments -> downloads (download_id));
diesel::allow_tables_to_appear_in_same_query!(comments, downloads);

/// One row of the `comments` table: the user's note on a download (searchable).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, Queryable, Selectable, Insertable)]
#[diesel(table_name = comments, check_for_backend(Sqlite))]
pub struct CommentItem {
    /// Assigned by SQLite on insert.
    #[diesel(skip_insertion)]
    pub comment_id: i64,
    pub download_id: DownloadId,
    pub text: String,
}

impl CommentItem {
    /// Diesel can't create tables, so this one statement is SQL.
    const CREATE_TABLE_SQL: &'static str = "
        CREATE TABLE IF NOT EXISTS comments (
            comment_id INTEGER PRIMARY KEY AUTOINCREMENT,
            download_id INTEGER NOT NULL UNIQUE REFERENCES downloads (download_id) ON DELETE CASCADE,
            text TEXT NOT NULL
        );
    ";

    pub fn create_table(conn: &mut SqliteConnection) -> Result<()> {
        conn.batch_execute(Self::CREATE_TABLE_SQL).map_err(|e| db_err("Failed to create comments table", e))
    }

    /// Saves a download's comment; an empty one removes it.
    pub fn save(conn: &mut SqliteConnection, download_id: DownloadId, text: &str) -> Result<()> {
        conn.transaction(|c| {
            diesel::delete(comments::table.filter(comments::download_id.eq(download_id))).execute(c)?;
            if !text.trim().is_empty() {
                diesel::insert_into(comments::table)
                    .values(CommentItem { comment_id: 0, download_id, text: text.trim().to_string() })
                    .execute(c)?;
            }
            Ok(())
        })
        .map_err(|e| db_err("Failed to save comment", e))
    }

    pub fn all_by_download(conn: &mut SqliteConnection) -> Result<HashMap<DownloadId, String>> {
        let rows: Vec<Self> = comments::table.select(Self::as_select()).load(conn).map_err(|e| db_err("Failed to read comments", e))?;
        Ok(rows.into_iter().map(|r| (r.download_id, r.text)).collect())
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::model::database::DownloadItem;

    #[test]
    fn saves_clears_and_cascades() {
        let mut c = SqliteConnection::establish(":memory:").unwrap();
        c.batch_execute("PRAGMA foreign_keys = ON;").unwrap();
        DownloadItem::create_table(&mut c).unwrap();
        CommentItem::create_table(&mut c).unwrap();
        let id = DownloadItem::new("u".into(), "d".into(), "f".into()).insert(&mut c).unwrap();
        CommentItem::save(&mut c, id, "  from the site's mirror page ").unwrap();
        assert_eq!(CommentItem::all_by_download(&mut c).unwrap()[&id], "from the site's mirror page");
        CommentItem::save(&mut c, id, "").unwrap();
        assert!(CommentItem::all_by_download(&mut c).unwrap().is_empty());
        CommentItem::save(&mut c, id, "x").unwrap();
        DownloadItem::delete(&mut c, id).unwrap();
        assert!(CommentItem::all_by_download(&mut c).unwrap().is_empty());
    }
}
