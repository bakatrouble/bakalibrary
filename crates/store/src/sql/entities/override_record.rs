//! The `override` table: user rules keyed by a release path or glob.

use sea_orm::entity::prelude::*;

use crate::records::override_record::OverrideRecord;

#[derive(Clone, Debug, PartialEq, Eq, DeriveEntityModel)]
#[sea_orm(table_name = "override")]
pub struct Model {
    #[sea_orm(primary_key)]
    pub id: i64,
    /// Release path or glob the rule applies to; unique.
    pub key: String,
    /// Rule fields (`ref`, `kind`, `season`, `offset`, file keys, sidecar
    /// moves, `ignore`, `keep`).
    #[sea_orm(column_type = "Json")]
    pub payload: Json,
    /// When the rule was last written.
    pub updated_at: TimeDateTimeWithTimeZone,
}

#[derive(Copy, Clone, Debug, EnumIter, DeriveRelation)]
pub enum Relation {}

impl ActiveModelBehavior for ActiveModel {}

impl Model {
    /// The row for `record`.
    #[must_use]
    pub(crate) fn from_record(record: &OverrideRecord) -> Self {
        Self {
            id: record.id,
            key: record.key.clone(),
            payload: record.payload.clone(),
            updated_at: record.updated_at,
        }
    }

    /// The record this row holds.
    #[must_use]
    pub(crate) fn into_record(self) -> OverrideRecord {
        OverrideRecord {
            id: self.id,
            key: self.key,
            payload: self.payload,
            updated_at: self.updated_at,
        }
    }
}
