use crate::define_code_value_enum;
use diesel::deserialize::{self, FromSql};
use diesel::serialize::{self, IsNull, Output, ToSql};
use diesel::sql_types::Integer;
use diesel::sqlite::Sqlite;

define_code_value_enum! {
    /// Download Status code and value pairs (stored in SQLite as the code).
    #[derive(diesel::AsExpression, diesel::FromSqlRow)]
    #[diesel(sql_type = diesel::sql_types::Integer)]
    pub enum DownloadStatus(i32, &'static str) {
        Queued(0, "Queued"),
        Downloading(1, "Downloading"),
        Paused(2, "Paused"),
        Completed(3, "Completed"),
        Error(4, "Error"),
    }
}

pub type DownloadStatusCode = DownloadStatus;

// Stored in SQLite as its integer code.
impl ToSql<Integer, Sqlite> for DownloadStatus {
    fn to_sql<'b>(&'b self, out: &mut Output<'b, '_, Sqlite>) -> serialize::Result {
        out.set_value(self.to_i32());
        Ok(IsNull::No)
    }
}

impl FromSql<Integer, Sqlite> for DownloadStatus {
    fn from_sql(value: <Sqlite as diesel::backend::Backend>::RawValue<'_>) -> deserialize::Result<Self> {
        Ok(DownloadStatus::from_i32(<i32 as FromSql<Integer, Sqlite>>::from_sql(value)?))
    }
}
