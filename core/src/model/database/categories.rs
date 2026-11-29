use crate::exception::Result;
use crate::model::database::db_err;
use crate::model::database::downloads::{downloads, DownloadId};
use diesel::connection::SimpleConnection;
use diesel::prelude::*;
use diesel::sqlite::{Sqlite, SqliteConnection};
use serde::{Deserialize, Serialize};
use std::collections::HashMap;

diesel::table! {
    categories (category_id) {
        category_id -> BigInt,
        download_id -> BigInt,
        name -> Text,
    }
}

diesel::joinable!(categories -> downloads (download_id));
diesel::allow_tables_to_appear_in_same_query!(categories, downloads);

/// One row of the `categories` table: the torrent category (with its own save folder,
/// see `TorrentSettings.categories`) a download belongs to. At most one per download.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, Queryable, Selectable, Insertable)]
#[diesel(table_name = categories, check_for_backend(Sqlite))]
pub struct CategoryItem {
    /// Assigned by SQLite on insert.
    #[diesel(skip_insertion)]
    pub category_id: i64,
    pub download_id: DownloadId,
    pub name: String,
}

impl CategoryItem {
    /// Diesel can't create tables, so this one statement is SQL.
    const CREATE_TABLE_SQL: &'static str = "
        CREATE TABLE IF NOT EXISTS categories (
            category_id INTEGER PRIMARY KEY AUTOINCREMENT,
            download_id INTEGER NOT NULL UNIQUE REFERENCES downloads (download_id) ON DELETE CASCADE,
            name TEXT NOT NULL
        );
    ";

    pub fn create_table(conn: &mut SqliteConnection) -> Result<()> {
        conn.batch_execute(Self::CREATE_TABLE_SQL).map_err(|e| db_err("Failed to create categories table", e))
    }

    /// Category name of every download that has one.
    pub fn all_by_download(conn: &mut SqliteConnection) -> Result<HashMap<DownloadId, String>> {
        let rows: Vec<Self> = categories::table
            .select(Self::as_select())
            .load(conn)
            .map_err(|e| db_err("Failed to read categories", e))?;
        Ok(rows.into_iter().map(|r| (r.download_id, r.name)).collect())
    }

    /// Sets (or with None, clears) a download's category.
    pub fn set(conn: &mut SqliteConnection, download_id: DownloadId, name: Option<&str>) -> Result<()> {
        conn.transaction(|c| {
            diesel::delete(categories::table.filter(categories::download_id.eq(download_id))).execute(c)?;
            if let Some(n) = name {
                diesel::insert_into(categories::table)
                    .values(&CategoryItem { category_id: 0, download_id, name: n.to_string() })
                    .execute(c)?;
            }
            Ok(())
        })
        .map_err(|e| db_err("Failed to save the category", e))
    }

    /// Renames or removes (`to` = None) a category on every download.
    pub fn rename(conn: &mut SqliteConnection, from: &str, to: Option<&str>) -> Result<()> {
        let r = match to {
            Some(t) => diesel::update(categories::table.filter(categories::name.eq(from))).set(categories::name.eq(t)).execute(conn),
            None => diesel::delete(categories::table.filter(categories::name.eq(from))).execute(conn),
        };
        r.map(|_| ()).map_err(|e| db_err("Failed to update categories", e))
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::model::database::DownloadItem;

    #[test]
    fn sets_renames_and_cascades() {
        let mut c = SqliteConnection::establish(":memory:").unwrap();
        c.batch_execute("PRAGMA foreign_keys = ON;").unwrap();
        DownloadItem::create_table(&mut c).unwrap();
        CategoryItem::create_table(&mut c).unwrap();
        let a = DownloadItem::new("a".into(), "d".into(), "a".into()).insert(&mut c).unwrap();
        let b = DownloadItem::new("b".into(), "d".into(), "b".into()).insert(&mut c).unwrap();
        CategoryItem::set(&mut c, a, Some("Linux")).unwrap();
        CategoryItem::set(&mut c, a, Some("Movies")).unwrap();
        CategoryItem::set(&mut c, b, Some("Movies")).unwrap();
        assert_eq!(CategoryItem::all_by_download(&mut c).unwrap()[&a], "Movies");
        CategoryItem::rename(&mut c, "Movies", Some("Films")).unwrap();
        assert_eq!(CategoryItem::all_by_download(&mut c).unwrap()[&b], "Films");
        CategoryItem::set(&mut c, b, None).unwrap();
        DownloadItem::delete(&mut c, a).unwrap();
        assert!(CategoryItem::all_by_download(&mut c).unwrap().is_empty());
    }
}
