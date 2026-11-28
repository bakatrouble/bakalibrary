//! The `meta_record` repo: cached provider payloads, keyed by provider id.

use bakalibrary_schema::MediaKind;
use sea_orm::EntityTrait;
use sea_orm::sea_query::OnConflict;

use crate::error::StoreError;
use crate::records::MetaRecord;
use crate::sql::SqlStore;
use crate::sql::entities::meta_record::{ActiveModel, Column, Entity, Model};

/// Reads and writes `meta_record` rows.
///
/// The provider client decides when a record is stale (`refresh_after`); the
/// repo only stores the record it is given, so replacing a row is one upsert
/// on the `(provider, provider_id, kind)` key.
#[derive(Clone, Debug)]
pub struct MetaRepo {
    pub(crate) sql: SqlStore,
}

impl MetaRepo {
    pub(crate) fn new(sql: SqlStore) -> Self {
        Self { sql }
    }

    /// The record for one provider entry, or `None` when it was never
    /// fetched.
    ///
    /// # Errors
    ///
    /// A database failure.
    pub async fn get(
        &self,
        provider: &str,
        provider_id: &str,
        kind: MediaKind,
    ) -> Result<Option<MetaRecord>, StoreError> {
        Entity::find_by_id((provider.to_owned(), provider_id.to_owned(), kind))
            .one(self.sql.db())
            .await
            .map(|row| row.map(Model::into_record))
            .map_err(StoreError::from)
    }

    /// Insert the record, or replace the payload and both timestamps when the
    /// key is already present.
    ///
    /// # Errors
    ///
    /// A database failure.
    pub async fn put(&self, record: &MetaRecord) -> Result<(), StoreError> {
        Entity::insert(ActiveModel::from(Model::from_record(record)))
            .on_conflict(
                OnConflict::columns([Column::Provider, Column::ProviderId, Column::Kind])
                    .update_columns([Column::Payload, Column::FetchedAt, Column::RefreshAfter])
                    .to_owned(),
            )
            .exec(self.sql.db())
            .await?;
        Ok(())
    }
}
