//! The store's error type: connection, configuration and query failures.

use std::path::PathBuf;

use thiserror::Error;

/// Everything a store call can fail with.
#[derive(Debug, Error)]
pub enum StoreError {
    /// A SeaORM or SQLite failure (a broken query, a constraint violation, a
    /// closed pool).
    #[error("store database error: {0}")]
    Db(#[from] sea_orm::DbErr),
    /// The database URL is not a `sqlite:` URL.
    #[error("unsupported store database URL {0:?}: only sqlite: URLs are supported")]
    UnsupportedUrl(String),
    /// The database file's parent directory could not be created.
    #[error("cannot create the database directory {}: {source}", path.display())]
    Directory {
        /// Directory that was needed.
        path: PathBuf,
        /// Why it could not be created.
        source: std::io::Error,
    },
    /// A release id has no row.
    #[error("release {id} does not exist")]
    MissingRelease {
        /// The id the caller asked for.
        id: i64,
    },
    /// A cleanup trash id has no row.
    #[error("trash item {id} does not exist")]
    MissingTrashItem {
        /// The id the caller asked for.
        id: i64,
    },
    /// An override key, payload or glob is not usable.
    #[error("invalid override {key:?}: {reason}")]
    InvalidOverride {
        /// The key that was rejected.
        key: String,
        /// Why it cannot be stored.
        reason: String,
    },
}
