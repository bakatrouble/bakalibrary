//! The `override` table: user rules keyed by a release path or a glob.
//!
//! An override always beats automatic matching (PLAN section 5.3). A rule key
//! is either the release path as it is stored in `release.rel_path`, or a
//! glob when it contains `*` or `?`. When several rules match one path, the
//! exact key wins; among globs the longest key wins, and a tie goes to the
//! lexicographically smaller key. Brackets and braces in a key without `*` or
//! `?` are literal path characters, so a release folder such as
//! `[VCB-Studio] Paprika` can be a key.

use globset::{GlobBuilder, GlobMatcher};
use sea_orm::entity::ActiveValue::{NotSet, Set};
use sea_orm::sea_query::{Expr, OnConflict};
use sea_orm::{
    ColumnTrait, ConnectionTrait, EntityTrait, QueryFilter, QueryOrder, TransactionTrait,
};
use time::OffsetDateTime;

use crate::error::StoreError;
use crate::records::match_record::MatchRecord;
use crate::records::override_record::{OverridePayload, OverrideRecord};
use crate::records::state::ReleaseState;
use crate::sql::SqlStore;
use crate::sql::entities::match_record;
use crate::sql::entities::override_record::{ActiveModel, Column, Entity, Model};
use crate::sql::entities::release;

/// Reads and writes `override` rows.
///
/// [`OverrideRepo::put`] and [`OverrideRepo::put_many`] validate the key and
/// payload first, so a row read back through [`OverrideRepo::list`] always
/// decodes to a [`OverridePayload`]. [`OverrideRepo::resolve`] picks the one
/// rule that applies to a release path.
#[derive(Clone, Debug)]
pub struct OverrideRepo {
    pub(crate) sql: SqlStore,
}

/// One release a rule is pinned on: the match row to write and the state its
/// release moves to.
pub type Decision = (MatchRecord, ReleaseState);

impl OverrideRepo {
    pub(crate) fn new(sql: SqlStore) -> Self {
        Self { sql }
    }

    /// Every rule, ordered by key so an export and the web UI are stable.
    ///
    /// # Errors
    ///
    /// A database failure.
    pub async fn list(&self) -> Result<Vec<OverrideRecord>, StoreError> {
        Entity::find()
            .order_by_asc(Column::Key)
            .all(self.sql.db())
            .await
            .map(|rows| rows.into_iter().map(Model::into_record).collect())
            .map_err(StoreError::from)
    }

    /// One rule by its exact key.
    ///
    /// # Errors
    ///
    /// A database failure.
    pub async fn get(&self, key: &str) -> Result<Option<OverrideRecord>, StoreError> {
        Entity::find()
            .filter(Column::Key.eq(key))
            .one(self.sql.db())
            .await
            .map(|row| row.map(Model::into_record))
            .map_err(StoreError::from)
    }

    /// Insert the rule, or replace the payload and timestamp of the same key.
    ///
    /// # Errors
    ///
    /// [`StoreError::InvalidOverride`] for an empty key, a bad glob, or a
    /// payload [`OverridePayload::validate`] rejects; otherwise a database
    /// failure.
    pub async fn put(
        &self,
        key: &str,
        payload: &OverridePayload,
        updated_at: OffsetDateTime,
    ) -> Result<OverrideRecord, StoreError> {
        validate(key, payload)?;
        upsert(self.sql.db(), key, payload, updated_at).await?;
        self.get(key)
            .await?
            .ok_or_else(|| StoreError::Db(sea_orm::DbErr::RecordNotFound(key.to_owned())))
    }

    /// Insert or replace several rules in one transaction.
    ///
    /// Every key and payload is validated before the write starts, so an
    /// import either writes all of its rules or none. An empty slice is a
    /// no-op.
    ///
    /// # Errors
    ///
    /// [`StoreError::InvalidOverride`] for the first rule that fails
    /// validation, otherwise a database failure. Nothing is written on
    /// either.
    pub async fn put_many(
        &self,
        rules: &[(String, OverridePayload)],
        updated_at: OffsetDateTime,
    ) -> Result<usize, StoreError> {
        for (key, payload) in rules {
            validate(key, payload)?;
        }
        let transaction = self.sql.db().begin().await?;
        for (key, payload) in rules {
            upsert(&transaction, key, payload, updated_at).await?;
        }
        transaction.commit().await?;
        Ok(rules.len())
    }

    /// Remove one rule. Returns whether a row was deleted.
    ///
    /// # Errors
    ///
    /// A database failure.
    pub async fn delete(&self, key: &str) -> Result<bool, StoreError> {
        let deleted = Entity::delete_many()
            .filter(Column::Key.eq(key))
            .exec(self.sql.db())
            .await?;
        Ok(deleted.rows_affected > 0)
    }

    /// The one rule that applies to `path`: the exact key when there is one,
    /// otherwise the longest matching glob (ties go to the smaller key).
    ///
    /// # Errors
    ///
    /// A database failure, or a stored glob that no longer compiles (a row
    /// written by an older build).
    pub async fn resolve(&self, path: &str) -> Result<Option<OverrideRecord>, StoreError> {
        if let Some(exact) = self.get(path).await? {
            return Ok(Some(exact));
        }
        self.best_glob(path).await
    }

    /// Write a rule and the decisions it implies in one transaction.
    ///
    /// `pin` uses this: the override is the durable rule, and the match rows
    /// keep the review queue and the release state in step with it without
    /// waiting for a rescan. Every release in `decisions` must exist.
    ///
    /// # Errors
    ///
    /// [`StoreError::InvalidOverride`] for a bad key or payload,
    /// [`StoreError::MissingRelease`] when a decision names a missing
    /// release, otherwise a database failure. The transaction is rolled back
    /// on every error.
    pub async fn apply(
        &self,
        key: &str,
        payload: &OverridePayload,
        decisions: &[Decision],
        updated_at: OffsetDateTime,
    ) -> Result<OverrideRecord, StoreError> {
        validate(key, payload)?;
        let transaction = self.sql.db().begin().await?;
        for (record, _) in decisions {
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
        }
        upsert(&transaction, key, payload, updated_at).await?;
        for (record, state) in decisions {
            match_record::Entity::insert(match_record::ActiveModel::from(
                match_record::Model::from_record(record),
            ))
            .on_conflict(match_upsert())
            .exec(&transaction)
            .await?;
            release::Entity::update_many()
                .col_expr(release::Column::State, Expr::value(*state))
                .filter(release::Column::Id.eq(record.release_id))
                .exec(&transaction)
                .await?;
        }
        transaction.commit().await?;
        self.get(key)
            .await?
            .ok_or_else(|| StoreError::Db(sea_orm::DbErr::RecordNotFound(key.to_owned())))
    }

    async fn best_glob(&self, path: &str) -> Result<Option<OverrideRecord>, StoreError> {
        let mut best: Option<OverrideRecord> = None;
        for record in self.list().await? {
            if !is_glob(&record.key) {
                continue;
            }
            if !compile(&record.key)?.is_match(path) {
                continue;
            }
            let better = best
                .as_ref()
                .is_none_or(|current| outranks(&record.key, &current.key));
            if better {
                best = Some(record);
            }
        }
        Ok(best)
    }
}

/// Whether a key is a glob. Brackets and braces alone are literal path
/// characters, because real release folders contain them.
fn is_glob(key: &str) -> bool {
    key.contains('*') || key.contains('?')
}

/// Compile a glob key; `*` and `?` stop at a `/`, `**` crosses folders.
fn compile(key: &str) -> Result<GlobMatcher, StoreError> {
    GlobBuilder::new(key)
        .literal_separator(true)
        .build()
        .map(|glob| glob.compile_matcher())
        .map_err(|source| StoreError::InvalidOverride {
            key: key.to_owned(),
            reason: source.to_string(),
        })
}

/// Whether `candidate` beats `current`: longer first, then smaller.
fn outranks(candidate: &str, current: &str) -> bool {
    candidate.len() > current.len() || (candidate.len() == current.len() && candidate < current)
}

/// Validate one key and payload before anything is written.
fn validate(key: &str, payload: &OverridePayload) -> Result<(), StoreError> {
    if key.trim().is_empty() {
        return Err(StoreError::InvalidOverride {
            key: key.to_owned(),
            reason: "the key is empty".to_owned(),
        });
    }
    if is_glob(key) {
        compile(key)?;
    }
    payload
        .validate()
        .map_err(|reason| StoreError::InvalidOverride {
            key: key.to_owned(),
            reason,
        })
}

/// Insert or replace the payload and timestamp of one key.
async fn upsert(
    db: &impl ConnectionTrait,
    key: &str,
    payload: &OverridePayload,
    updated_at: OffsetDateTime,
) -> Result<(), StoreError> {
    let value = payload
        .to_json()
        .map_err(|source| StoreError::InvalidOverride {
            key: key.to_owned(),
            reason: source.to_string(),
        })?;
    let model = ActiveModel {
        id: NotSet,
        key: Set(key.to_owned()),
        payload: Set(value),
        updated_at: Set(updated_at),
    };
    Entity::insert(model)
        .on_conflict(
            OnConflict::column(Column::Key)
                .update_columns([Column::Payload, Column::UpdatedAt])
                .to_owned(),
        )
        .exec(db)
        .await?;
    Ok(())
}

/// Replace every column except the key of an existing match row.
fn match_upsert() -> OnConflict {
    use match_record::Column as MatchColumn;
    OnConflict::column(MatchColumn::ReleaseId)
        .update_columns([
            MatchColumn::Provider,
            MatchColumn::ProviderId,
            MatchColumn::Kind,
            MatchColumn::Season,
            MatchColumn::EpisodeOffset,
            MatchColumn::Score,
            MatchColumn::Method,
            MatchColumn::Candidates,
            MatchColumn::DecidedAt,
        ])
        .to_owned()
}
