//! The `release` table: one row per watched release.

use sea_orm::entity::prelude::*;

use crate::records::release::ReleaseRecord;
use crate::records::state::ReleaseState;

#[derive(Clone, Debug, PartialEq, Eq, DeriveEntityModel)]
#[sea_orm(table_name = "release")]
pub struct Model {
    #[sea_orm(primary_key)]
    pub id: i64,
    /// The source root the release sits under.
    pub root_id: i64,
    /// Path relative to the root; unique together with `root_id`.
    pub rel_path: String,
    /// Pipeline state.
    pub state: ReleaseState,
    /// Parser output (title candidates, season hints, parsed files).
    #[sea_orm(column_type = "Json")]
    pub parsed: Json,
    /// When the release was last scanned.
    pub last_scan_at: TimeDateTimeWithTimeZone,
}

#[derive(Copy, Clone, Debug, EnumIter, DeriveRelation)]
pub enum Relation {
    /// The source root (`release.root_id` -> `source_root.id`,
    /// `ON DELETE CASCADE`).
    #[sea_orm(
        belongs_to = "super::source_root::Entity",
        from = "Column::RootId",
        to = "super::source_root::Column::Id",
        on_delete = "Cascade"
    )]
    SourceRoot,
    /// The release's files (`file.release_id`).
    #[sea_orm(has_many = "super::file::Entity")]
    Files,
    /// The accepted match, when there is one (`match.release_id`).
    #[sea_orm(has_one = "super::match_record::Entity")]
    Match,
    /// Output entries the release owns (`manifest.release_id`).
    #[sea_orm(has_many = "super::manifest::Entity")]
    Manifest,
    /// Activity entries about the release (`event.release_id`).
    #[sea_orm(has_many = "super::event::Entity")]
    Events,
}

impl Related<super::source_root::Entity> for Entity {
    fn to() -> RelationDef {
        Relation::SourceRoot.def()
    }
}

impl Related<super::file::Entity> for Entity {
    fn to() -> RelationDef {
        Relation::Files.def()
    }
}

impl Related<super::match_record::Entity> for Entity {
    fn to() -> RelationDef {
        Relation::Match.def()
    }
}

impl Related<super::manifest::Entity> for Entity {
    fn to() -> RelationDef {
        Relation::Manifest.def()
    }
}

impl Related<super::event::Entity> for Entity {
    fn to() -> RelationDef {
        Relation::Events.def()
    }
}

impl ActiveModelBehavior for ActiveModel {}

impl Model {
    /// The row for `record`.
    #[must_use]
    pub(crate) fn from_record(record: &ReleaseRecord) -> Self {
        Self {
            id: record.id,
            root_id: record.root_id,
            rel_path: record.rel_path.clone(),
            state: record.state,
            parsed: record.parsed.clone(),
            last_scan_at: record.last_scan_at,
        }
    }

    /// The record this row holds.
    #[must_use]
    pub(crate) fn into_record(self) -> ReleaseRecord {
        ReleaseRecord {
            id: self.id,
            root_id: self.root_id,
            rel_path: self.rel_path,
            state: self.state,
            parsed: self.parsed,
            last_scan_at: self.last_scan_at,
        }
    }
}
