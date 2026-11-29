//! The `event` table: the activity log behind the Activity page and the SSE
//! stream.
//!
//! The engine writes one row per domain event and broadcasts the same value to
//! live subscribers. The `kind` vocabulary belongs to the engine, so it is
//! stored verbatim; this repo only appends, reads back and prunes.

use sea_orm::{ColumnTrait, EntityTrait, QueryFilter, QueryOrder, QuerySelect, Set};
use serde_json::Value as Json;
use time::OffsetDateTime;

use crate::error::StoreError;
use crate::records::EventRecord;
use crate::sql::SqlStore;
use crate::sql::entities::event::{ActiveModel, Column, Entity, Model};

/// Appends activity rows and reads the bounded history.
///
/// The table is append-only apart from pruning: an event is written once, when
/// it happens, and later runs never rewrite it.
#[derive(Clone, Debug)]
pub struct EventRepo {
    pub(crate) sql: SqlStore,
}

impl EventRepo {
    pub(crate) fn new(sql: SqlStore) -> Self {
        Self { sql }
    }

    /// Append one event and return the stored row, with its id and every
    /// database-normalised field.
    ///
    /// # Errors
    ///
    /// A database failure.
    pub async fn append(
        &self,
        at: OffsetDateTime,
        kind: &str,
        release_id: Option<i64>,
        payload: &Json,
    ) -> Result<EventRecord, StoreError> {
        let inserted = Entity::insert(ActiveModel {
            id: sea_orm::ActiveValue::NotSet,
            at: Set(at),
            kind: Set(kind.to_owned()),
            release_id: Set(release_id),
            payload: Set(payload.clone()),
        })
        .exec(self.sql.db())
        .await?;
        let id = inserted.last_insert_id;
        Entity::find_by_id(id)
            .one(self.sql.db())
            .await?
            .map(Model::into_record)
            .ok_or_else(|| StoreError::Db(sea_orm::DbErr::RecordNotFound(id.to_string())))
    }

    /// The newest `limit` events, newest first.
    ///
    /// # Errors
    ///
    /// A database failure.
    pub async fn recent(&self, limit: u64) -> Result<Vec<EventRecord>, StoreError> {
        Entity::find()
            .order_by_desc(Column::Id)
            .limit(limit)
            .all(self.sql.db())
            .await
            .map(|rows| rows.into_iter().map(Model::into_record).collect())
            .map_err(StoreError::from)
    }

    /// The newest events, optionally narrowed to one release and a set of
    /// kinds, newest first.
    ///
    /// The filter is part of the query, before the limit: an Activity page
    /// filtered by kind still sees the newest matching rows, not whichever
    /// kinds happen to be in the newest rows overall.
    ///
    /// # Errors
    ///
    /// A database failure.
    pub async fn filtered(
        &self,
        limit: u64,
        release_id: Option<i64>,
        kinds: &[&str],
        before: Option<i64>,
    ) -> Result<Vec<EventRecord>, StoreError> {
        let mut query = Entity::find();
        if let Some(release_id) = release_id {
            query = query.filter(Column::ReleaseId.eq(release_id));
        }
        if let Some(before) = before {
            query = query.filter(Column::Id.lt(before));
        }
        if !kinds.is_empty() {
            query = query.filter(Column::Kind.is_in(kinds.iter().map(|kind| (*kind).to_owned())));
        }
        query
            .order_by_desc(Column::Id)
            .limit(limit)
            .all(self.sql.db())
            .await
            .map(|rows| rows.into_iter().map(Model::into_record).collect())
            .map_err(StoreError::from)
    }

    /// The events of one release, newest first.
    ///
    /// # Errors
    ///
    /// A database failure.
    pub async fn for_release(
        &self,
        release_id: i64,
        limit: u64,
    ) -> Result<Vec<EventRecord>, StoreError> {
        Entity::find()
            .filter(Column::ReleaseId.eq(release_id))
            .order_by_desc(Column::Id)
            .limit(limit)
            .all(self.sql.db())
            .await
            .map(|rows| rows.into_iter().map(Model::into_record).collect())
            .map_err(StoreError::from)
    }

    /// Delete every event older than `cutoff`, and return how many rows went.
    ///
    /// # Errors
    ///
    /// A database failure.
    pub async fn prune_before(&self, cutoff: OffsetDateTime) -> Result<u64, StoreError> {
        let deleted = Entity::delete_many()
            .filter(Column::At.lt(cutoff))
            .exec(self.sql.db())
            .await?;
        Ok(deleted.rows_affected)
    }
}
