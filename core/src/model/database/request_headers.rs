use crate::exception::Result;
use crate::model::database::db_err;
use crate::model::database::downloads::{downloads, DownloadId};
use crate::services::RequestDetails;
use diesel::connection::SimpleConnection;
use diesel::prelude::*;
use diesel::sqlite::{Sqlite, SqliteConnection};
use serde::{Deserialize, Serialize};
use std::collections::HashMap;

diesel::table! {
    request_headers (request_header_id) {
        request_header_id -> BigInt,
        download_id -> BigInt,
        referer -> Nullable<Text>,
        cookies -> Nullable<Text>,
    }
}

diesel::joinable!(request_headers -> downloads (download_id));
diesel::allow_tables_to_appear_in_same_query!(request_headers, downloads);

/// One row of the `request_headers` table: what the browser sent with a download's link
/// (the page it came from and the site's cookies), sent again on every request and resume.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, Queryable, Selectable, Insertable)]
#[diesel(table_name = request_headers, check_for_backend(Sqlite))]
pub struct RequestHeaderItem {
    /// Assigned by SQLite on insert.
    #[diesel(skip_insertion)]
    pub request_header_id: i64,
    pub download_id: DownloadId,
    pub referer: Option<String>,
    pub cookies: Option<String>,
}

impl RequestHeaderItem {
    /// Diesel can't create tables, so this one statement is SQL.
    const CREATE_TABLE_SQL: &'static str = "
        CREATE TABLE IF NOT EXISTS request_headers (
            request_header_id INTEGER PRIMARY KEY AUTOINCREMENT,
            download_id INTEGER NOT NULL UNIQUE REFERENCES downloads (download_id) ON DELETE CASCADE,
            referer TEXT,
            cookies TEXT
        );
    ";

    pub fn create_table(conn: &mut SqliteConnection) -> Result<()> {
        conn.batch_execute(Self::CREATE_TABLE_SQL).map_err(|e| db_err("Failed to create request_headers table", e))
    }

    /// Saves (or replaces) what to send with one download's requests.
    pub fn save(conn: &mut SqliteConnection, download_id: DownloadId, details: &RequestDetails) -> Result<()> {
        conn.transaction(|c| {
            diesel::delete(request_headers::table.filter(request_headers::download_id.eq(download_id))).execute(c)?;
            if !details.is_empty() {
                diesel::insert_into(request_headers::table)
                    .values(RequestHeaderItem {
                        request_header_id: 0,
                        download_id,
                        referer: details.referer.clone(),
                        cookies: details.cookies.clone(),
                    })
                    .execute(c)?;
            }
            Ok(())
        })
        .map_err(|e| db_err("Failed to save request headers", e))
    }

    pub fn all_by_download(conn: &mut SqliteConnection) -> Result<HashMap<DownloadId, RequestDetails>> {
        let rows: Vec<Self> = request_headers::table
            .select(Self::as_select())
            .load(conn)
            .map_err(|e| db_err("Failed to read request headers", e))?;
        Ok(rows.into_iter().map(|r| (r.download_id, RequestDetails { referer: r.referer, cookies: r.cookies })).collect())
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::model::database::DownloadItem;

    #[test]
    fn saves_replaces_and_cascades() {
        let mut c = SqliteConnection::establish(":memory:").unwrap();
        c.batch_execute("PRAGMA foreign_keys = ON;").unwrap();
        DownloadItem::create_table(&mut c).unwrap();
        RequestHeaderItem::create_table(&mut c).unwrap();
        let id = DownloadItem::new("u".into(), "d".into(), "f".into()).insert(&mut c).unwrap();
        let d = RequestDetails { referer: Some("https://site.example/page".into()), cookies: Some("a=1".into()) };
        RequestHeaderItem::save(&mut c, id, &d).unwrap();
        RequestHeaderItem::save(&mut c, id, &d).unwrap();
        assert_eq!(RequestHeaderItem::all_by_download(&mut c).unwrap()[&id], d);
        DownloadItem::delete(&mut c, id).unwrap();
        assert!(RequestHeaderItem::all_by_download(&mut c).unwrap().is_empty());
    }
}
