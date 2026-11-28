//! The `release` table: reads, the review queue's state transitions, and the
//! state a match decision needs.

use sea_orm::sea_query::Expr;
use sea_orm::{ColumnTrait, EntityTrait, QueryFilter, QueryOrder};

use crate::error::StoreError;
use crate::records::ReleaseRecord;
use crate::records::state::ReleaseState;
use crate::sql::SqlStore;
use crate::sql::entities::release::{Column, Entity, Model};

/// Reads and state changes for `release` rows.
///
/// Releases themselves are created by the scan stage when it lands; this repo
/// reads them and moves their pipeline state. A state change is one update,
/// not a read-modify-write, so a concurrent rescan cannot drop a column it
/// does not touch.
#[derive(Clone, Debug)]
pub struct ReleaseRepo {
    pub(crate) sql: SqlStore,
}

impl ReleaseRepo {
    pub(crate) fn new(sql: SqlStore) -> Self {
        Self { sql }
    }

    /// One release by id.
    ///
    /// # Errors
    ///
    /// A database failure.
    pub async fn get(&self, id: i64) -> Result<Option<ReleaseRecord>, StoreError> {
        Entity::find_by_id(id)
            .one(self.sql.db())
            .await
            .map(|row| row.map(Model::into_record))
            .map_err(StoreError::from)
    }

    /// Every release in one pipeline state, ordered by relative path so the
    /// review queue is stable between runs.
    ///
    /// # Errors
    ///
    /// A database failure.
    pub async fn list(&self, state: ReleaseState) -> Result<Vec<ReleaseRecord>, StoreError> {
        Entity::find()
            .filter(Column::State.eq(state))
            .order_by_asc(Column::RelPath)
            .all(self.sql.db())
            .await
            .map(|rows| rows.into_iter().map(Model::into_record).collect())
            .map_err(StoreError::from)
    }

    /// Every release whose relative path is `rel_path`, ordered by id.
    ///
    /// An override key is the relative path, so a folder name that appears
    /// under two source roots returns one row per root.
    ///
    /// # Errors
    ///
    /// A database failure.
    pub async fn find_by_rel_path(&self, rel_path: &str) -> Result<Vec<ReleaseRecord>, StoreError> {
        Entity::find()
            .filter(Column::RelPath.eq(rel_path))
            .order_by_asc(Column::Id)
            .all(self.sql.db())
            .await
            .map(|rows| rows.into_iter().map(Model::into_record).collect())
            .map_err(StoreError::from)
    }

    /// Set one release's state.
    ///
    /// # Errors
    ///
    /// [`StoreError::MissingRelease`] when the id has no row, or a database
    /// failure.
    pub async fn set_state(&self, id: i64, state: ReleaseState) -> Result<(), StoreError> {
        let updated = Entity::update_many()
            .col_expr(Column::State, Expr::value(state))
            .filter(Column::Id.eq(id))
            .exec(self.sql.db())
            .await?;
        if updated.rows_affected == 0 {
            return Err(StoreError::MissingRelease { id });
        }
        Ok(())
    }
}
