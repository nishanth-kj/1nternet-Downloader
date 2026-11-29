use crate::exception::{DatabaseException, Result};
use crate::model::database::downloads::DownloadId;
use diesel::prelude::*;
use diesel::sqlite::{Sqlite, SqliteConnection};
use serde::{Deserialize, Serialize};

diesel::table! {
    tags (download_id, tag) {
        download_id -> BigInt,
        tag -> Text,
    }
}

/// One row of the `tags` table: a label the user gave a download or torrent.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, Queryable, Selectable, Insertable)]
#[diesel(table_name = tags, check_for_backend(Sqlite))]
pub struct TagItem {
    pub download_id: DownloadId,
    pub tag: String,
}

/// Creates the table if it doesn't exist (run once at startup by `init_schema`).
pub const CREATE_TABLE_SQL: &str = "
    CREATE TABLE IF NOT EXISTS tags (
        download_id INTEGER NOT NULL,
        tag TEXT NOT NULL,
        PRIMARY KEY (download_id, tag)
    );
";

fn db_err(context: &str, e: diesel::result::Error) -> crate::exception::IdmException {
    DatabaseException::Sqlite(format!("{}: {}", context, e)).into()
}

pub fn select_all_tags(conn: &mut SqliteConnection) -> Result<Vec<TagItem>> {
    tags::table
        .order((tags::download_id, tags::tag))
        .select(TagItem::as_select())
        .load(conn)
        .map_err(|e| db_err("Failed to read tags", e))
}

/// Replaces every tag of one download with `new_tags`.
pub fn replace_tags(conn: &mut SqliteConnection, id: DownloadId, new_tags: &[String]) -> Result<()> {
    conn.transaction(|c| {
        diesel::delete(tags::table.filter(tags::download_id.eq(id))).execute(c)?;
        let rows: Vec<TagItem> = new_tags.iter().map(|t| TagItem { download_id: id, tag: t.clone() }).collect();
        if !rows.is_empty() {
            diesel::insert_into(tags::table).values(&rows).execute(c)?;
        }
        Ok(())
    })
    .map_err(|e| db_err("Failed to save tags", e))
}

pub fn delete_tags_by_download_id(conn: &mut SqliteConnection, id: DownloadId) -> Result<()> {
    diesel::delete(tags::table.filter(tags::download_id.eq(id)))
        .execute(conn)
        .map(|_| ())
        .map_err(|e| db_err("Failed to delete tags", e))
}

/// Splits what the user typed ("work, linux iso,  Work") into clean, unique tags.
pub fn parse_tags(input: &str) -> Vec<String> {
    let mut out: Vec<String> = Vec::new();
    for t in input.split(',').map(|t| t.split_whitespace().collect::<Vec<_>>().join(" ")) {
        if !t.is_empty() && !out.iter().any(|o| o.eq_ignore_ascii_case(&t)) {
            out.push(t);
        }
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;
    use diesel::connection::SimpleConnection;

    #[test]
    fn parses_tags() {
        assert_eq!(parse_tags(" work, linux   iso ,Work,, "), vec!["work".to_string(), "linux iso".to_string()]);
        assert!(parse_tags(" , ").is_empty());
    }

    #[test]
    fn replaces_and_deletes() {
        let mut c = SqliteConnection::establish(":memory:").unwrap();
        c.batch_execute(CREATE_TABLE_SQL).unwrap();
        replace_tags(&mut c, 1, &["a".into(), "b".into()]).unwrap();
        replace_tags(&mut c, 2, &["a".into()]).unwrap();
        replace_tags(&mut c, 1, &["c".into()]).unwrap();
        let all = select_all_tags(&mut c).unwrap();
        assert_eq!(all, vec![TagItem { download_id: 1, tag: "c".into() }, TagItem { download_id: 2, tag: "a".into() }]);
        delete_tags_by_download_id(&mut c, 2).unwrap();
        assert_eq!(select_all_tags(&mut c).unwrap().len(), 1);
    }
}
