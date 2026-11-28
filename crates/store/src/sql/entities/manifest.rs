//! The `manifest` table: every output path bakalibrary owns.

use sea_orm::entity::prelude::*;

use crate::records::manifest::ManifestEntry;
use crate::records::state::ManifestEntryKind;

#[derive(Clone, Debug, PartialEq, Eq, DeriveEntityModel)]
#[sea_orm(table_name = "manifest")]
pub struct Model {
    /// Output path relative to the output root; the identity of the entry.
    #[sea_orm(primary_key, auto_increment = false)]
    pub path: String,
    /// Folder, symlink, NFO or artwork.
    pub entry_kind: ManifestEntryKind,
    /// Symlink target or content hash; `None` for a folder.
    pub target_or_hash: Option<String>,
    /// Owning release; `None` for a global entry such as `.fonts`.
    pub release_id: Option<i64>,
}

#[derive(Copy, Clone, Debug, EnumIter, DeriveRelation)]
pub enum Relation {
    /// The release that owns the entry (`manifest.release_id` ->
    /// `release.id`, `ON DELETE SET NULL`, so the row survives a release
    /// deletion for the reconcile to clean up).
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
    /// The row for `entry`.
    #[must_use]
    pub(crate) fn from_record(entry: &ManifestEntry) -> Self {
        Self {
            path: entry.path.clone(),
            entry_kind: entry.entry_kind,
            target_or_hash: entry.target_or_hash.clone(),
            release_id: entry.release_id,
        }
    }

    /// The record this row holds.
    #[must_use]
    pub(crate) fn into_record(self) -> ManifestEntry {
        ManifestEntry {
            path: self.path,
            entry_kind: self.entry_kind,
            target_or_hash: self.target_or_hash,
            release_id: self.release_id,
        }
    }
}
