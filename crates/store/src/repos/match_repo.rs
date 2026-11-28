//! The `match` table: the accepted match or the review suggestion, its scored
//! candidates, and the review queue view over releases.

use sea_orm::sea_query::{Expr, OnConflict};
use sea_orm::{ColumnTrait, EntityTrait, QueryFilter, QueryOrder, TransactionTrait};

use crate::error::StoreError;
use crate::records::match_record::MatchRecord;
use crate::records::review_item::ReviewItem;
use crate::records::state::ReleaseState;
use crate::sql::SqlStore;
use crate::sql::entities::match_record::{ActiveModel, Column, Entity, Model};
use crate::sql::entities::release;

/// Reads and writes `match` rows, and reads the review queue.
///
/// A row is either an accepted match (`method = auto`) or the matcher's best
/// candidate kept for a person (`method = review`); the release's state says
/// which. [`MatchRepo::apply`] writes the row and the state together, so a
/// crash cannot leave them disagreeing.
#[derive(Clone, Debug)]
pub struct MatchRepo {
    pub(crate) sql: SqlStore,
}

impl MatchRepo {
    pub(crate) fn new(sql: SqlStore) -> Self {
        Self { sql }
    }

    /// The row for one release, accepted or a review suggestion.
    ///
    /// # Errors
    ///
    /// A database failure.
    pub async fn get(&self, release_id: i64) -> Result<Option<MatchRecord>, StoreError> {
        Entity::find_by_id(release_id)
            .one(self.sql.db())
            .await
            .map(|row| row.map(Model::into_record))
            .map_err(StoreError::from)
    }

    /// Every match row, ordered by release id.
    ///
    /// The Releases list filters by kind, which lives on the match row.
    ///
    /// # Errors
    ///
    /// A database failure.
    pub async fn list_all(&self) -> Result<Vec<MatchRecord>, StoreError> {
        Entity::find()
            .order_by_asc(Column::ReleaseId)
            .all(self.sql.db())
            .await
            .map(|rows| rows.into_iter().map(Model::into_record).collect())
            .map_err(StoreError::from)
    }

    /// Insert the row, or replace every field except the key.
    ///
    /// This does not move the release's state; use [`Self::apply`] for a
    /// decision, which writes both in one transaction.
    ///
    /// # Errors
    ///
    /// A database failure (a missing release fails the foreign key).
    pub async fn put(&self, record: &MatchRecord) -> Result<(), StoreError> {
        Entity::insert(ActiveModel::from(Model::from_record(record)))
            .on_conflict(upsert())
            .exec(self.sql.db())
            .await?;
        Ok(())
    }

    /// Remove one release's row, for a rescan that found no match.
    ///
    /// This leaves the release state alone; use [`Self::review_without_candidate`]
    /// when the release must move to `review` as well.
    ///
    /// # Errors
    ///
    /// A database failure.
    pub async fn clear(&self, release_id: i64) -> Result<(), StoreError> {
        Entity::delete_by_id(release_id).exec(self.sql.db()).await?;
        Ok(())
    }

    /// A review whose provider search found no candidate: remove any stale
    /// row from an earlier run and set the release to `review`, in one
    /// transaction.
    ///
    /// # Errors
    ///
    /// [`StoreError::MissingRelease`] when the release id has no row, or a
    /// database failure. The transaction is rolled back on either.
    pub async fn review_without_candidate(&self, release_id: i64) -> Result<(), StoreError> {
        let transaction = self.sql.db().begin().await?;
        if release::Entity::find_by_id(release_id)
            .one(&transaction)
            .await?
            .is_none()
        {
            transaction.rollback().await?;
            return Err(StoreError::MissingRelease { id: release_id });
        }
        Entity::delete_by_id(release_id).exec(&transaction).await?;
        release::Entity::update_many()
            .col_expr(release::Column::State, Expr::value(ReleaseState::Review))
            .filter(release::Column::Id.eq(release_id))
            .exec(&transaction)
            .await?;
        transaction.commit().await?;
        Ok(())
    }

    /// Write a decision: upsert the row and set the release's state in one
    /// transaction.
    ///
    /// # Errors
    ///
    /// [`StoreError::MissingRelease`] when the release id has no row, or a
    /// database failure. The transaction is rolled back on either.
    pub async fn apply(&self, record: &MatchRecord, state: ReleaseState) -> Result<(), StoreError> {
        let transaction = self.sql.db().begin().await?;
        if release::Entity::find_by_id(record.release_id)
            .one(&transaction)
            .await?
            .is_none()
        {
            transaction.rollback().await?;
            return Err(StoreError::MissingRelease {
                id: record.release_id,
            });
        }
        Entity::insert(ActiveModel::from(Model::from_record(record)))
            .on_conflict(upsert())
            .exec(&transaction)
            .await?;
        release::Entity::update_many()
            .col_expr(release::Column::State, Expr::value(state))
            .filter(release::Column::Id.eq(record.release_id))
            .exec(&transaction)
            .await?;
        transaction.commit().await?;
        Ok(())
    }

    /// Every release in the review state, with its suggestion when the search
    /// found a candidate, ordered by relative path.
    ///
    /// # Errors
    ///
    /// A database failure.
    pub async fn review_queue(&self) -> Result<Vec<ReviewItem>, StoreError> {
        release::Entity::find()
            .filter(release::Column::State.eq(ReleaseState::Review))
            .find_also_related(Entity)
            .order_by_asc(release::Column::RelPath)
            .all(self.sql.db())
            .await
            .map(|rows| {
                rows.into_iter()
                    .map(|(release, suggestion)| ReviewItem {
                        release: release.into_record(),
                        suggestion: suggestion.map(Model::into_record),
                    })
                    .collect()
            })
            .map_err(StoreError::from)
    }
}

/// Replace the payload of an existing row.
fn upsert() -> OnConflict {
    OnConflict::column(Column::ReleaseId)
        .update_columns([
            Column::Provider,
            Column::ProviderId,
            Column::Kind,
            Column::Season,
            Column::EpisodeOffset,
            Column::Score,
            Column::Method,
            Column::Candidates,
            Column::DecidedAt,
        ])
        .to_owned()
}
