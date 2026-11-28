//! The storage handle.
//!
//! [`Store`] is the one value the rest of the workspace holds. It wraps the
//! SQL connection and exposes one repo field per stage. The connection itself
//! is private, so callers cannot run SQL without a repo method.

use crate::error::StoreError;
use crate::repos::{
    EventRepo, FileRepo, ManifestRepo, MatchRepo, MetaRepo, OverrideRepo, ReleaseRepo,
    SourceRootRepo, TrashRepo,
};
use crate::sql::SqlStore;

/// The store handle: the SQLite connection, plus one repo field per stage as
/// those crates land.
#[derive(Clone)]
pub struct Store {
    pub(crate) sql: SqlStore,
    /// Cached provider payloads (`meta_record`).
    pub meta: MetaRepo,
    /// Releases and their pipeline state (`release`).
    pub releases: ReleaseRepo,
    /// The scanned files of each release (`file`).
    pub files: FileRepo,
    /// Match decisions and the review queue (`match`).
    pub matches: MatchRepo,
    /// User overrides keyed by release path or glob (`override`).
    pub overrides: OverrideRepo,
    /// The output paths bakalibrary owns (`manifest`).
    pub manifest: ManifestRepo,
    /// The configured source roots (`source_root`).
    pub sources: SourceRootRepo,
    /// The activity log the engine writes and the API reads (`event`).
    pub events: EventRepo,
    /// The cleanup trash (`trash_item`).
    pub trash: TrashRepo,
}

impl std::fmt::Debug for Store {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("Store").finish_non_exhaustive()
    }
}

impl Store {
    /// Open the SQLite database at `database_url` (a `sqlite:` URL), create
    /// the file and its parent folders when missing, run the pending
    /// migrations, and leave the connection in WAL mode with foreign keys on.
    ///
    /// The caller forms the URL from the configured state folder, for example
    /// `sqlite:///var/lib/bakalibrary/bakalibrary.db`.
    ///
    /// # Errors
    ///
    /// The URL is not a `sqlite:` URL, a parent folder cannot be created, the
    /// file cannot be opened, or a migration fails.
    pub async fn connect(database_url: &str) -> Result<Self, StoreError> {
        let sql = SqlStore::connect(database_url).await?;
        Ok(Self {
            meta: MetaRepo::new(sql.clone()),
            releases: ReleaseRepo::new(sql.clone()),
            files: FileRepo::new(sql.clone()),
            matches: MatchRepo::new(sql.clone()),
            overrides: OverrideRepo::new(sql.clone()),
            manifest: ManifestRepo::new(sql.clone()),
            sources: SourceRootRepo::new(sql.clone()),
            events: EventRepo::new(sql.clone()),
            trash: TrashRepo::new(sql.clone()),
            sql,
        })
    }

    /// Whether the database answers a trivial query. Used by the startup log
    /// and the Dashboard, not to gate individual operations.
    pub async fn is_healthy(&self) -> bool {
        self.sql.is_healthy().await
    }

    /// Close the connection pool, waiting for in-flight statements.
    ///
    /// # Errors
    ///
    /// A pooled connection cannot be closed.
    pub async fn close(self) -> Result<(), StoreError> {
        self.sql.close().await
    }
}
