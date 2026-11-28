//! The `release` table: reads, the review queue's state transitions, and the
//! state a match decision needs.

use sea_orm::sea_query::Expr;
use sea_orm::{ColumnTrait, EntityTrait, QueryFilter, QueryOrder, Set};

use crate::error::StoreError;
use crate::records::ReleaseRecord;
use crate::records::state::ReleaseState;
use crate::sql::SqlStore;
use crate::sql::entities::release::{ActiveModel, Column, Entity, Model};

/// Reads, creation and state changes for `release` rows.
///
/// The watcher reports a release path and the repo `ensure`s its row; the
/// pipeline records the parse and moves the state. A state change is one
/// update, not a read-modify-write, so a concurrent rescan cannot drop a
/// column it does not touch.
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

    /// The release at one path under one source root.
    ///
    /// # Errors
    ///
    /// A database failure.
    pub async fn find(
        &self,
        root_id: i64,
        rel_path: &str,
    ) -> Result<Option<ReleaseRecord>, StoreError> {
        Entity::find()
            .filter(Column::RootId.eq(root_id))
            .filter(Column::RelPath.eq(rel_path))
            .one(self.sql.db())
            .await
            .map(|row| row.map(Model::into_record))
            .map_err(StoreError::from)
    }

    /// Every release, ordered by path.
    ///
    /// # Errors
    ///
    /// A database failure.
    pub async fn list_all(&self) -> Result<Vec<ReleaseRecord>, StoreError> {
        Entity::find()
            .order_by_asc(Column::RelPath)
            .order_by_asc(Column::Id)
            .all(self.sql.db())
            .await
            .map(|rows| rows.into_iter().map(Model::into_record).collect())
            .map_err(StoreError::from)
    }

    /// The release at one path, created in the `pending` state when the row
    /// does not exist yet.
    ///
    /// A release row is created when the watcher first reports it, so the
    /// pipeline has an id before the first scan finishes.
    ///
    /// # Errors
    ///
    /// A database failure.
    pub async fn ensure(
        &self,
        root_id: i64,
        rel_path: &str,
        first_seen: time::OffsetDateTime,
    ) -> Result<ReleaseRecord, StoreError> {
        if let Some(record) = self.find(root_id, rel_path).await? {
            return Ok(record);
        }
        Entity::insert(ActiveModel {
            id: sea_orm::ActiveValue::NotSet,
            root_id: Set(root_id),
            rel_path: Set(rel_path.to_owned()),
            state: Set(ReleaseState::Pending),
            parsed: Set(serde_json::json!({})),
            last_scan_at: Set(first_seen),
        })
        .exec(self.sql.db())
        .await?;
        self.find(root_id, rel_path)
            .await?
            .ok_or_else(|| StoreError::Db(sea_orm::DbErr::RecordNotFound(rel_path.to_owned())))
    }

    /// Record the parser output and scan time of one release.
    ///
    /// The state is left alone: the match stage decides it.
    ///
    /// # Errors
    ///
    /// [`StoreError::MissingRelease`] when the id has no row, or a database
    /// failure.
    pub async fn record_scan(
        &self,
        id: i64,
        parsed: &serde_json::Value,
        scanned_at: time::OffsetDateTime,
    ) -> Result<(), StoreError> {
        let updated = Entity::update_many()
            .col_expr(Column::Parsed, Expr::value(parsed.clone()))
            .col_expr(Column::LastScanAt, Expr::value(scanned_at))
            .filter(Column::Id.eq(id))
            .exec(self.sql.db())
            .await?;
        if updated.rows_affected == 0 {
            return Err(StoreError::MissingRelease { id });
        }
        Ok(())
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
