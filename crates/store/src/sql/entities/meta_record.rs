//! The `meta_record` table: cached provider payloads.

use bakalibrary_schema::MediaKind;
use sea_orm::entity::prelude::*;

use crate::records::meta_record::MetaRecord;

#[derive(Clone, Debug, PartialEq, Eq, DeriveEntityModel)]
#[sea_orm(table_name = "meta_record")]
pub struct Model {
    /// Provider name (`anilist` or `tmdb`).
    #[sea_orm(primary_key, auto_increment = false)]
    pub provider: String,
    /// The provider's own id as canonical decimal text.
    #[sea_orm(primary_key, auto_increment = false)]
    pub provider_id: String,
    /// What the record describes.
    #[sea_orm(primary_key, auto_increment = false)]
    pub kind: MediaKind,
    /// The provider response, normalised to the fields bakalibrary uses.
    #[sea_orm(column_type = "Json")]
    pub payload: Json,
    /// When the record was fetched.
    pub fetched_at: TimeDateTimeWithTimeZone,
    /// When it should be fetched again.
    pub refresh_after: TimeDateTimeWithTimeZone,
}

#[derive(Copy, Clone, Debug, EnumIter, DeriveRelation)]
pub enum Relation {}

impl ActiveModelBehavior for ActiveModel {}

impl Model {
    /// The row for `record`.
    #[must_use]
    pub(crate) fn from_record(record: &MetaRecord) -> Self {
        Self {
            provider: record.provider.clone(),
            provider_id: record.provider_id.clone(),
            kind: record.kind,
            payload: record.payload.clone(),
            fetched_at: record.fetched_at,
            refresh_after: record.refresh_after,
        }
    }

    /// The record this row holds.
    #[must_use]
    pub(crate) fn into_record(self) -> MetaRecord {
        MetaRecord {
            provider: self.provider,
            provider_id: self.provider_id,
            kind: self.kind,
            payload: self.payload,
            fetched_at: self.fetched_at,
            refresh_after: self.refresh_after,
        }
    }
}
