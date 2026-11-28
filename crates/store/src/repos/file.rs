//! The `file` table: every scanned file of a release, with its role, parsed
//! name and sidecar association.
//!
//! A rescan replaces the file set of one release in a transaction. A path that
//! is still there keeps its row id, so a sidecar's `video_id` and any stable
//! reference across a rescan survive; a path that disappeared loses its row.

use std::collections::{BTreeMap, BTreeSet};

use sea_orm::{ColumnTrait, EntityTrait, QueryFilter, QueryOrder, Set, TransactionTrait};

use crate::error::StoreError;
use crate::records::file::{FileRecord, FileScan};
use crate::sql::SqlStore;
use crate::sql::entities::file::{ActiveModel, Column, Entity, Model};

/// Reads and writes the files of one release.
#[derive(Clone, Debug)]
pub struct FileRepo {
    pub(crate) sql: SqlStore,
}

impl FileRepo {
    pub(crate) fn new(sql: SqlStore) -> Self {
        Self { sql }
    }

    /// Every file of one release, ordered by path.
    ///
    /// # Errors
    ///
    /// A database failure.
    pub async fn list(&self, release_id: i64) -> Result<Vec<FileRecord>, StoreError> {
        Entity::find()
            .filter(Column::ReleaseId.eq(release_id))
            .order_by_asc(Column::RelPath)
            .all(self.sql.db())
            .await
            .map(|rows| rows.into_iter().map(Model::into_record).collect())
            .map_err(StoreError::from)
    }

    /// Every file of every release, ordered by release and path.
    ///
    /// The Problems page joins these rows with the release list to find
    /// orphan sidecars and count the library by role.
    ///
    /// # Errors
    ///
    /// A database failure.
    pub async fn list_all(&self) -> Result<Vec<FileRecord>, StoreError> {
        Entity::find()
            .order_by_asc(Column::ReleaseId)
            .order_by_asc(Column::RelPath)
            .all(self.sql.db())
            .await
            .map(|rows| rows.into_iter().map(Model::into_record).collect())
            .map_err(StoreError::from)
    }

    /// Replace the scanned file set of one release.
    ///
    /// Rows whose path is again in `scanned` are updated in place and keep
    /// their id; rows whose path is gone are deleted; new paths are inserted.
    /// The association fields (`video_id`, `sidecar_name`) are cleared, because
    /// the sidecar stage has to run again over the fresh set.
    ///
    /// The whole replacement is one transaction: a scan is never half stored.
    ///
    /// # Errors
    ///
    /// A database failure, including a missing release (the foreign key).
    pub async fn replace(
        &self,
        release_id: i64,
        scanned: &[FileScan],
    ) -> Result<Vec<FileRecord>, StoreError> {
        let transaction = self.sql.db().begin().await?;
        let existing: BTreeMap<String, i64> = Entity::find()
            .filter(Column::ReleaseId.eq(release_id))
            .all(&transaction)
            .await?
            .into_iter()
            .map(|row| (row.rel_path, row.id))
            .collect();
        let mut keep: BTreeSet<String> = BTreeSet::new();
        for file in scanned {
            keep.insert(file.rel_path.clone());
            let active = match existing.get(&file.rel_path) {
                Some(id) => ActiveModel {
                    id: Set(*id),
                    release_id: Set(release_id),
                    rel_path: Set(file.rel_path.clone()),
                    inode: Set(count(file.inode)),
                    size: Set(count(file.size)),
                    mtime: Set(file.mtime),
                    role: Set(file.role),
                    parsed: Set(file.parsed.clone()),
                    video_id: Set(None),
                    episode_key: Set(None),
                    sidecar_name: Set(None),
                },
                None => ActiveModel {
                    id: sea_orm::ActiveValue::NotSet,
                    release_id: Set(release_id),
                    rel_path: Set(file.rel_path.clone()),
                    inode: Set(count(file.inode)),
                    size: Set(count(file.size)),
                    mtime: Set(file.mtime),
                    role: Set(file.role),
                    parsed: Set(file.parsed.clone()),
                    video_id: Set(None),
                    episode_key: Set(None),
                    sidecar_name: Set(None),
                },
            };
            if existing.contains_key(&file.rel_path) {
                Entity::update(active).exec(&transaction).await?;
            } else {
                Entity::insert(active).exec(&transaction).await?;
            }
        }
        let gone: Vec<i64> = existing
            .into_iter()
            .filter(|(path, _)| !keep.contains(path))
            .map(|(_, id)| id)
            .collect();
        if !gone.is_empty() {
            Entity::delete_many()
                .filter(Column::Id.is_in(gone))
                .exec(&transaction)
                .await?;
        }
        transaction.commit().await?;
        self.list(release_id).await
    }

    /// Point a sidecar at its video and record the Jellyfin name it gets.
    ///
    /// `video_id` is `None` for an orphan sidecar: it stays stored, so the UI
    /// can show it, but nothing links it.
    ///
    /// # Errors
    ///
    /// A database failure.
    pub async fn link_sidecar(
        &self,
        file_id: i64,
        video_id: Option<i64>,
        sidecar_name: Option<&str>,
    ) -> Result<(), StoreError> {
        Entity::update_many()
            .col_expr(Column::VideoId, sea_orm::sea_query::Expr::value(video_id))
            .col_expr(
                Column::SidecarName,
                sea_orm::sea_query::Expr::value(sidecar_name.map(str::to_owned)),
            )
            .filter(Column::Id.eq(file_id))
            .exec(self.sql.db())
            .await?;
        Ok(())
    }
}

/// Store a file's size or inode as the integer column holds it.
fn count(value: u64) -> i64 {
    i64::try_from(value).unwrap_or(i64::MAX)
}
