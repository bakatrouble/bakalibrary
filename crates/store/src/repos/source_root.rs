//! The `source_root` repo: the configured roots releases hang under.

use sea_orm::sea_query::OnConflict;
use sea_orm::{ColumnTrait, EntityTrait, QueryFilter, QueryOrder, Set};

use crate::error::StoreError;
use crate::records::SourceRootRecord;
use crate::sql::SqlStore;
use crate::sql::entities::source_root::{ActiveModel, Column, Entity, Model};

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

    /// One root by its configured path.
    ///
    /// # Errors
    ///
    /// A database failure.
    pub async fn find_by_path(&self, path: &str) -> Result<Option<SourceRootRecord>, StoreError> {
        Entity::find()
            .filter(Column::Path.eq(path))
            .one(self.sql.db())
            .await
            .map(|row| row.map(Model::into_record))
            .map_err(StoreError::from)
    }

    /// The root at `path`, created when it is not stored yet.
    ///
    /// The service registers every configured root at startup so the watcher
    /// and the pipeline have an id for it. An existing row keeps its id and
    /// takes the configured kind hint, so a hint change reaches the pipeline
    /// without recreating the releases under the root.
    ///
    /// # Errors
    ///
    /// A database failure.
    pub async fn ensure(
        &self,
        path: &str,
        kind_hint: &str,
    ) -> Result<SourceRootRecord, StoreError> {
        Entity::insert(ActiveModel {
            id: sea_orm::ActiveValue::NotSet,
            path: Set(path.to_owned()),
            kind_hint: Set(kind_hint.to_owned()),
        })
        .on_conflict(
            OnConflict::column(Column::Path)
                .update_columns([Column::KindHint])
                .to_owned(),
        )
        .exec(self.sql.db())
        .await?;
        self.find_by_path(path)
            .await?
            .ok_or_else(|| StoreError::Db(sea_orm::DbErr::RecordNotFound(path.to_owned())))
    }
}
