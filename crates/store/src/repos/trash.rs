//! The `trash_item` table: paths moved into the cleanup trash.
//!
//! The engine moves a folder or a loose sidecar into the trash, records the
//! original path, its size and the purge date here, and later reads the row
//! back for the Trash tab, restore and the timed purge. The repo only stores
//! rows: the renames and removals are the engine's work.

use sea_orm::sea_query::Expr;
use sea_orm::{ColumnTrait, EntityTrait, QueryFilter, QueryOrder, Set};
use time::OffsetDateTime;

use crate::error::StoreError;
use crate::records::TrashItemRecord;
use crate::records::state::TrashState;
use crate::sql::SqlStore;
use crate::sql::entities::trash_item::{ActiveModel, Column, Entity, Model};

/// Reads and writes cleanup trash rows.
#[derive(Clone, Debug)]
pub struct TrashRepo {
    pub(crate) sql: SqlStore,
}

impl TrashRepo {
    pub(crate) fn new(sql: SqlStore) -> Self {
        Self { sql }
    }

    /// Insert one row and return it with its store-assigned id.
    ///
    /// The record's id is ignored: the store owns it. The rest of the record
    /// is exactly what the engine measured before the rename.
    ///
    /// # Errors
    ///
    /// A database failure, including a missing source root (the foreign key).
    pub async fn insert(&self, record: &TrashItemRecord) -> Result<TrashItemRecord, StoreError> {
        let inserted = Entity::insert(ActiveModel {
            id: sea_orm::ActiveValue::NotSet,
            source_root_id: Set(record.source_root_id),
            original_rel_path: Set(record.original_rel_path.clone()),
            trash_path: Set(record.trash_path.clone()),
            size: Set(record.size),
            file_count: Set(record.file_count),
            reason: Set(record.reason),
            trashed_at: Set(record.trashed_at),
            purge_after: Set(record.purge_after),
            state: Set(record.state),
        })
        .exec(self.sql.db())
        .await?;
        self.get(inserted.last_insert_id)
            .await?
            .ok_or_else(|| StoreError::Db(sea_orm::DbErr::RecordNotFound("trash_item".to_owned())))
    }

    /// One row by id.
    ///
    /// # Errors
    ///
    /// A database failure.
    pub async fn get(&self, id: i64) -> Result<Option<TrashItemRecord>, StoreError> {
        Entity::find_by_id(id)
            .one(self.sql.db())
            .await
            .map(|row| row.map(Model::into_record))
            .map_err(StoreError::from)
    }

    /// Every row in one state, oldest first so the Trash tab is stable.
    ///
    /// # Errors
    ///
    /// A database failure.
    pub async fn list(&self, state: TrashState) -> Result<Vec<TrashItemRecord>, StoreError> {
        Entity::find()
            .filter(Column::State.eq(state))
            .order_by_asc(Column::TrashedAt)
            .order_by_asc(Column::Id)
            .all(self.sql.db())
            .await
            .map(|rows| rows.into_iter().map(Model::into_record).collect())
            .map_err(StoreError::from)
    }

    /// The trashed rows whose purge date has passed, oldest first.
    ///
    /// # Errors
    ///
    /// A database failure.
    pub async fn due(&self, now: OffsetDateTime) -> Result<Vec<TrashItemRecord>, StoreError> {
        Entity::find()
            .filter(Column::State.eq(TrashState::Trashed))
            .filter(Column::PurgeAfter.lte(now))
            .order_by_asc(Column::PurgeAfter)
            .order_by_asc(Column::Id)
            .all(self.sql.db())
            .await
            .map(|rows| rows.into_iter().map(Model::into_record).collect())
            .map_err(StoreError::from)
    }

    /// Move one row to another state and return it.
    ///
    /// # Errors
    ///
    /// [`StoreError::MissingTrashItem`] when the id has no row, or a database
    /// failure.
    pub async fn set_state(
        &self,
        id: i64,
        state: TrashState,
    ) -> Result<TrashItemRecord, StoreError> {
        let updated = Entity::update_many()
            .col_expr(Column::State, Expr::value(state))
            .filter(Column::Id.eq(id))
            .exec(self.sql.db())
            .await?;
        if updated.rows_affected == 0 {
            return Err(StoreError::MissingTrashItem { id });
        }
        self.get(id)
            .await?
            .ok_or(StoreError::MissingTrashItem { id })
    }
}
