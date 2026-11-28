//! The `manifest` repo: every output path bakalibrary owns.
//!
//! The sync stage reads the rows of one release, or the global rows owned by
//! no release, diffs them against the desired tree, and writes the rows back
//! as it creates, retargets or removes paths (PLAN section 5.7). One row per
//! path: writing a path that is already recorded replaces its kind, its target
//! or hash and its owner, so an upsert is the only write the stage needs.

use sea_orm::sea_query::OnConflict;
use sea_orm::{ColumnTrait, EntityTrait, QueryFilter, QueryOrder};

use crate::error::StoreError;
use crate::records::ManifestEntry;
use crate::sql::SqlStore;
use crate::sql::entities::manifest::{ActiveModel, Column, Entity, Model};

/// Reads and writes `manifest` rows.
#[derive(Clone, Debug)]
pub struct ManifestRepo {
    pub(crate) sql: SqlStore,
}

impl ManifestRepo {
    pub(crate) fn new(sql: SqlStore) -> Self {
        Self { sql }
    }

    /// Every owned path, ordered by path.
    ///
    /// # Errors
    ///
    /// A database failure.
    pub async fn list(&self) -> Result<Vec<ManifestEntry>, StoreError> {
        Entity::find()
            .order_by_asc(Column::Path)
            .all(self.sql.db())
            .await
            .map(|rows| rows.into_iter().map(Model::into_record).collect())
            .map_err(StoreError::from)
    }

    /// The rows one release owns, ordered by path.
    ///
    /// Global rows (the fallback-font folder) are not included; use
    /// [`Self::list_global`] for those.
    ///
    /// # Errors
    ///
    /// A database failure.
    pub async fn list_for_release(
        &self,
        release_id: i64,
    ) -> Result<Vec<ManifestEntry>, StoreError> {
        Entity::find()
            .filter(Column::ReleaseId.eq(release_id))
            .order_by_asc(Column::Path)
            .all(self.sql.db())
            .await
            .map(|rows| rows.into_iter().map(Model::into_record).collect())
            .map_err(StoreError::from)
    }

    /// The rows owned by no release, such as the fallback-font folder,
    /// ordered by path.
    ///
    /// # Errors
    ///
    /// A database failure.
    pub async fn list_global(&self) -> Result<Vec<ManifestEntry>, StoreError> {
        Entity::find()
            .filter(Column::ReleaseId.is_null())
            .order_by_asc(Column::Path)
            .all(self.sql.db())
            .await
            .map(|rows| rows.into_iter().map(Model::into_record).collect())
            .map_err(StoreError::from)
    }

    /// One row by its output path.
    ///
    /// # Errors
    ///
    /// A database failure.
    pub async fn get(&self, path: &str) -> Result<Option<ManifestEntry>, StoreError> {
        Entity::find_by_id(path.to_owned())
            .one(self.sql.db())
            .await
            .map(|row| row.map(Model::into_record))
            .map_err(StoreError::from)
    }

    /// Insert the row, or replace its kind, target or hash and owner when the
    /// path is already recorded.
    ///
    /// # Errors
    ///
    /// A database failure.
    pub async fn put(&self, entry: &ManifestEntry) -> Result<(), StoreError> {
        Entity::insert(ActiveModel::from(Model::from_record(entry)))
            .on_conflict(
                OnConflict::column(Column::Path)
                    .update_columns([Column::EntryKind, Column::TargetOrHash, Column::ReleaseId])
                    .to_owned(),
            )
            .exec(self.sql.db())
            .await?;
        Ok(())
    }

    /// Insert or replace several rows in one statement.
    ///
    /// # Errors
    ///
    /// A database failure.
    pub async fn put_many(&self, entries: &[ManifestEntry]) -> Result<(), StoreError> {
        if entries.is_empty() {
            return Ok(());
        }
        let models = entries.iter().map(Model::from_record).collect::<Vec<_>>();
        Entity::insert_many(
            models
                .into_iter()
                .map(ActiveModel::from)
                .collect::<Vec<_>>(),
        )
        .on_conflict(
            OnConflict::column(Column::Path)
                .update_columns([Column::EntryKind, Column::TargetOrHash, Column::ReleaseId])
                .to_owned(),
        )
        .exec(self.sql.db())
        .await?;
        Ok(())
    }

    /// Delete the rows for these paths; paths that are not recorded are
    /// ignored.
    ///
    /// # Errors
    ///
    /// A database failure.
    pub async fn delete(&self, paths: &[String]) -> Result<u64, StoreError> {
        if paths.is_empty() {
            return Ok(0);
        }
        let deleted = Entity::delete_many()
            .filter(Column::Path.is_in(paths.to_vec()))
            .exec(self.sql.db())
            .await?;
        Ok(deleted.rows_affected)
    }

    /// Delete every row one release owns.
    ///
    /// # Errors
    ///
    /// A database failure.
    pub async fn delete_for_release(&self, release_id: i64) -> Result<u64, StoreError> {
        let deleted = Entity::delete_many()
            .filter(Column::ReleaseId.eq(release_id))
            .exec(self.sql.db())
            .await?;
        Ok(deleted.rows_affected)
    }
}
