//! The SQLite connection: WAL, foreign keys and the migration head.

// The entity modules have no production reader yet apart from `meta_record`;
// their models are exercised by the migration and fixture tests, and each one
// gains a repo as its stage lands. The allow is therefore scoped to the
// entity tree and is removed once every entity has a repo.
#[allow(
    dead_code,
    reason = "entities without a repo yet are used only by the test fixtures; dropping it would force a test-only cfg on production code"
)]
pub(crate) mod entities;
mod migration;

use std::time::Duration;

use sea_orm::sqlx::sqlite::{SqliteConnectOptions, SqliteJournalMode};
use sea_orm::{
    ConnectOptions, ConnectionTrait, Database, DatabaseConnection, DbBackend, Statement,
};
use sea_orm_migration::MigratorTrait;

use crate::error::StoreError;

/// How long a writer waits for the single SQLite write lock before failing.
/// A release scan and an API read can overlap; five seconds covers a normal
/// batch write without turning a deadlock into an indefinite hang.
const BUSY_TIMEOUT: Duration = Duration::from_secs(5);

/// Size of the runtime pool. WAL allows many readers and one writer, so the
/// pool is about the number of concurrent API and engine readers.
const POOL_SIZE: u32 = 8;

/// The SQLite backend: one SeaORM pool plus the migrations that keep its
/// schema current.
#[derive(Clone)]
pub(crate) struct SqlStore {
    db: DatabaseConnection,
}

impl std::fmt::Debug for SqlStore {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("SqlStore").finish_non_exhaustive()
    }
}

impl SqlStore {
    /// Open `url` (created when missing, parent folders included), migrate to
    /// the head, then open the runtime pool.
    ///
    /// Migrations run on their own single connection: they are DDL, and a
    /// pool that hands a second connection a schema mid-change can fail with
    /// "index already exists". The runtime pool opens only once the schema is
    /// final.
    pub(crate) async fn connect(url: &str) -> Result<Self, StoreError> {
        let url = url.trim();
        if !url.starts_with("sqlite:") {
            return Err(StoreError::UnsupportedUrl(url.to_owned()));
        }
        create_parent_dir(url).await?;

        let mut migrate = options(url);
        migrate.max_connections(1);
        let migrate_db = Database::connect(migrate).await?;
        migration::Migrator::up(&migrate_db, None).await?;
        // An in-memory database lives only as long as one connection is open;
        // keep the migration connection as the whole pool.
        if url.contains("mode=memory") {
            return Ok(Self { db: migrate_db });
        }
        migrate_db.close().await?;

        let mut runtime = options(url);
        runtime.max_connections(POOL_SIZE);
        Ok(Self {
            db: Database::connect(runtime).await?,
        })
    }

    /// The pool, for the crate's entities, migrations tests and the repos
    /// that land later.
    pub(crate) fn db(&self) -> &DatabaseConnection {
        &self.db
    }

    /// `SELECT 1` through the pool.
    pub(crate) async fn is_healthy(&self) -> bool {
        self.db
            .query_one_raw(Statement::from_string(
                DbBackend::Sqlite,
                "SELECT 1 AS healthy".to_owned(),
            ))
            .await
            .is_ok()
    }

    /// Close the pool.
    pub(crate) async fn close(self) -> Result<(), StoreError> {
        self.db.close().await.map_err(StoreError::from)
    }
}

/// Connection options shared by the migration and runtime connections.
fn options(url: &str) -> ConnectOptions {
    let mut options = ConnectOptions::new(url.to_owned());
    options.sqlx_logging(false);
    options.map_sqlx_sqlite_opts(|opts: SqliteConnectOptions| {
        opts.create_if_missing(true)
            .journal_mode(SqliteJournalMode::Wal)
            .foreign_keys(true)
            .busy_timeout(BUSY_TIMEOUT)
    });
    options
}

/// Create the database file's parent folder (`state_dir`'s path) when the
/// URL names a file.
async fn create_parent_dir(url: &str) -> Result<(), StoreError> {
    let Some(path) = sqlite_file_path(url) else {
        return Ok(());
    };
    let Some(parent) = path.parent().filter(|dir| !dir.as_os_str().is_empty()) else {
        return Ok(());
    };
    tokio::fs::create_dir_all(parent)
        .await
        .map_err(|source| StoreError::Directory {
            path: parent.to_path_buf(),
            source,
        })
}

/// The file a `sqlite:` URL names, or `None` for an in-memory database.
fn sqlite_file_path(url: &str) -> Option<std::path::PathBuf> {
    let rest = url.strip_prefix("sqlite:")?;
    let rest = rest.strip_prefix("//").unwrap_or(rest);
    let path = rest.split(['?', '#']).next().unwrap_or("");
    if path.is_empty() || path == ":memory:" {
        return None;
    }
    Some(std::path::PathBuf::from(path))
}
