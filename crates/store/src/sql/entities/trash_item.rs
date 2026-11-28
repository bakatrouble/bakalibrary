//! The `trash_item` table: paths moved to the cleanup trash.

use sea_orm::entity::prelude::*;

use crate::records::state::{CleanupReason, TrashState};
use crate::records::trash_item::TrashItemRecord;

#[derive(Clone, Debug, PartialEq, Eq, DeriveEntityModel)]
#[sea_orm(table_name = "trash_item")]
pub struct Model {
    #[sea_orm(primary_key)]
    pub id: i64,
    /// The source root the path came from.
    pub source_root_id: i64,
    /// Original path relative to the source root (a folder or a loose file).
    pub original_rel_path: String,
    /// Path inside the trash folder.
    pub trash_path: String,
    /// Total size at trash time, in bytes.
    pub size: i64,
    /// File count at trash time.
    pub file_count: i64,
    /// Why the path was offered for cleanup.
    pub reason: CleanupReason,
    /// When it was moved into the trash.
    pub trashed_at: TimeDateTimeWithTimeZone,
    /// When the purge sweeper may delete it.
    pub purge_after: TimeDateTimeWithTimeZone,
    /// Trashed, restored or purged.
    pub state: TrashState,
}

#[derive(Copy, Clone, Debug, EnumIter, DeriveRelation)]
pub enum Relation {
    /// The source root it came from (`trash_item.source_root_id` ->
    /// `source_root.id`, `ON DELETE RESTRICT`: history outlives a removed
    /// root, so the root row cannot be dropped while its trash is listed).
    #[sea_orm(
        belongs_to = "super::source_root::Entity",
        from = "Column::SourceRootId",
        to = "super::source_root::Column::Id",
        on_delete = "Restrict"
    )]
    SourceRoot,
}

impl Related<super::source_root::Entity> for Entity {
    fn to() -> RelationDef {
        Relation::SourceRoot.def()
    }
}

impl ActiveModelBehavior for ActiveModel {}

impl Model {
    /// The row for `record`.
    #[must_use]
    pub(crate) fn from_record(record: &TrashItemRecord) -> Self {
        Self {
            id: record.id,
            source_root_id: record.source_root_id,
            original_rel_path: record.original_rel_path.clone(),
            trash_path: record.trash_path.clone(),
            size: record.size,
            file_count: record.file_count,
            reason: record.reason,
            trashed_at: record.trashed_at,
            purge_after: record.purge_after,
            state: record.state,
        }
    }

    /// The record this row holds.
    #[must_use]
    pub(crate) fn into_record(self) -> TrashItemRecord {
        TrashItemRecord {
            id: self.id,
            source_root_id: self.source_root_id,
            original_rel_path: self.original_rel_path,
            trash_path: self.trash_path,
            size: self.size,
            file_count: self.file_count,
            reason: self.reason,
            trashed_at: self.trashed_at,
            purge_after: self.purge_after,
            state: self.state,
        }
    }
}
