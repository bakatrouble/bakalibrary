//! The `source_root` repo: the configured roots releases hang under.

use sea_orm::{EntityTrait, QueryOrder};

use crate::error::StoreError;
use crate::records::SourceRootRecord;
use crate::sql::SqlStore;
use crate::sql::entities::source_root::{Column, Entity, Model};

/// Reads the configured source roots.
///
/// The scan stage owns the rows; the linking stage only resolves a release's
/// `root_id` to the absolute path its relative paths start from.
#[derive(Clone, Debug)]
pub struct SourceRootRepo {
    pub(crate) sql: SqlStore,
}

impl SourceRootRepo {
    pub(crate) fn new(sql: SqlStore) -> Self {
        Self { sql }
    }

    /// Every configured root, ordered by path.
    ///
    /// # Errors
    ///
    /// A database failure.
    pub async fn list(&self) -> Result<Vec<SourceRootRecord>, StoreError> {
        Entity::find()
            .order_by_asc(Column::Path)
            .all(self.sql.db())
            .await
            .map(|rows| rows.into_iter().map(Model::into_record).collect())
            .map_err(StoreError::from)
    }

    /// One root by id.
    ///
    /// # Errors
    ///
    /// A database failure.
    pub async fn get(&self, id: i64) -> Result<Option<SourceRootRecord>, StoreError> {
        Entity::find_by_id(id)
            .one(self.sql.db())
            .await
            .map(|row| row.map(Model::into_record))
            .map_err(StoreError::from)
    }
}
