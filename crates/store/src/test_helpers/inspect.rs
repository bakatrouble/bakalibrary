//! Opening scratch databases and reading the schema back.
//!
//! Row extraction panics on a missing column: a broken fixture is a test
//! failure, not an error the test should thread.

use std::path::Path;

use sea_orm::{ConnectionTrait, DbBackend, QueryResult, Statement};
use time::OffsetDateTime;

use crate::error::StoreError;
use crate::store::Store;

/// The `sqlite:` URL for a test database file.
#[must_use]
pub fn sqlite_url(db_file: &Path) -> String {
    format!("sqlite://{}", db_file.display())
}

/// Open (and migrate) a fresh store on the database file `db_file`. The
/// caller owns the temporary folder that holds it.
///
/// # Errors
///
/// The parent folder cannot be created, the file cannot be opened, or a
/// migration fails.
pub async fn connect_db_file(db_file: &Path) -> Result<Store, StoreError> {
    Store::connect(&sqlite_url(db_file)).await
}

/// The database's journal mode (`wal` on a store this crate opened).
///
/// # Errors
///
/// The pragma query fails.
pub async fn journal_mode(store: &Store) -> Result<String, StoreError> {
    let row = pragma_row(store, "PRAGMA journal_mode").await?;
    Ok(row
        .try_get::<String>("", "journal_mode")
        .expect("journal_mode"))
}

/// Whether the connection enforces foreign keys.
///
/// # Errors
///
/// The pragma query fails.
pub async fn foreign_keys_enabled(store: &Store) -> Result<bool, StoreError> {
    let row = pragma_row(store, "PRAGMA foreign_keys").await?;
    Ok(row
        .try_get::<i64>("", "foreign_keys")
        .expect("foreign_keys")
        == 1)
}

/// Every user table, `seaql_migrations` included.
///
/// # Errors
///
/// The query fails.
pub async fn table_names(store: &Store) -> Result<Vec<String>, StoreError> {
    let rows = store
        .sql
        .db()
        .query_all_raw(Statement::from_string(
            DbBackend::Sqlite,
            "SELECT name FROM sqlite_master WHERE type = 'table' AND name NOT LIKE 'sqlite_%' ORDER BY name"
                .to_owned(),
        ))
        .await?;
    Ok(rows
        .iter()
        .map(|row| row.try_get::<String>("", "name").expect("table name"))
        .collect())
}

/// The column names of `table`, in declaration order.
///
/// # Errors
///
/// The pragma query fails.
pub async fn column_names(store: &Store, table: &str) -> Result<Vec<String>, StoreError> {
    let rows = store
        .sql
        .db()
        .query_all_raw(Statement::from_string(
            DbBackend::Sqlite,
            format!(r#"PRAGMA table_info("{table}")"#),
        ))
        .await?;
    Ok(rows
        .iter()
        .map(|row| row.try_get::<String>("", "name").expect("column name"))
        .collect())
}

/// Every non-automatic index name.
///
/// # Errors
///
/// The query fails.
pub async fn index_names(store: &Store) -> Result<Vec<String>, StoreError> {
    let rows = store
        .sql
        .db()
        .query_all_raw(Statement::from_string(
            DbBackend::Sqlite,
            "SELECT name FROM sqlite_master WHERE type = 'index' AND name NOT LIKE 'sqlite_%' ORDER BY name"
                .to_owned(),
        ))
        .await?;
    Ok(rows
        .iter()
        .map(|row| row.try_get::<String>("", "name").expect("index name"))
        .collect())
}

/// The number of rows in `table`.
///
/// # Errors
///
/// The query fails.
pub async fn count_rows(store: &Store, table: &str) -> Result<i64, StoreError> {
    let row = store
        .sql
        .db()
        .query_one_raw(Statement::from_string(
            DbBackend::Sqlite,
            format!(r#"SELECT COUNT(*) AS n FROM "{table}""#),
        ))
        .await?
        .expect("count query returns a row");
    Ok(row.try_get::<i64>("", "n").expect("count"))
}

async fn pragma_row(store: &Store, sql: &str) -> Result<QueryResult, StoreError> {
    store
        .sql
        .db()
        .query_one_raw(Statement::from_string(DbBackend::Sqlite, sql.to_owned()))
        .await?
        .ok_or_else(|| StoreError::Db(sea_orm::DbErr::RecordNotFound(sql.to_owned())))
}

/// A fixed instant used by fixtures.
#[must_use]
pub fn instant(offset_secs: i64) -> OffsetDateTime {
    OffsetDateTime::from_unix_timestamp(1_700_000_000 + offset_secs).expect("valid test instant")
}
