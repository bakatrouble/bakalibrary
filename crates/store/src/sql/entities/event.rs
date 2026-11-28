//! The `event` table: the Activity page's bounded history.

use sea_orm::entity::prelude::*;

use crate::records::event::EventRecord;

#[derive(Clone, Debug, PartialEq, Eq, DeriveEntityModel)]
#[sea_orm(table_name = "event")]
pub struct Model {
    #[sea_orm(primary_key)]
    pub id: i64,
    /// When the event happened.
    pub at: TimeDateTimeWithTimeZone,
    /// Engine event kind, stored verbatim.
    pub kind: String,
    /// The release the event is about, when there is one.
    pub release_id: Option<i64>,
    /// Event details as the engine wrote them.
    #[sea_orm(column_type = "Json")]
    pub payload: Json,
}

#[derive(Copy, Clone, Debug, EnumIter, DeriveRelation)]
pub enum Relation {
    /// The release the event is about (`event.release_id` -> `release.id`,
    /// `ON DELETE SET NULL`, so history survives a release deletion).
    #[sea_orm(
        belongs_to = "super::release::Entity",
        from = "Column::ReleaseId",
        to = "super::release::Column::Id",
        on_delete = "SetNull"
    )]
    Release,
}

impl Related<super::release::Entity> for Entity {
    fn to() -> RelationDef {
        Relation::Release.def()
    }
}

impl ActiveModelBehavior for ActiveModel {}

impl Model {
    /// The row for `record`.
    #[must_use]
    pub(crate) fn from_record(record: &EventRecord) -> Self {
        Self {
            id: record.id,
            at: record.at,
            kind: record.kind.clone(),
            release_id: record.release_id,
            payload: record.payload.clone(),
        }
    }

    /// The record this row holds.
    #[must_use]
    pub(crate) fn into_record(self) -> EventRecord {
        EventRecord {
            id: self.id,
            at: self.at,
            kind: self.kind,
            release_id: self.release_id,
            payload: self.payload,
        }
    }
}
