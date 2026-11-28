//! The `file` table: every scanned file, including its video association.

use bakalibrary_schema::FileRole;
use sea_orm::entity::prelude::*;

use crate::records::file::FileRecord;

#[derive(Clone, Debug, PartialEq, Eq, DeriveEntityModel)]
#[sea_orm(table_name = "file")]
pub struct Model {
    #[sea_orm(primary_key)]
    pub id: i64,
    /// The release that owns the file.
    pub release_id: i64,
    /// Path relative to the source root; unique together with `release_id`.
    pub rel_path: String,
    /// Inode at the last scan.
    pub inode: i64,
    /// Size in bytes at the last scan.
    pub size: i64,
    /// Modification time at the last scan.
    pub mtime: TimeDateTimeWithTimeZone,
    /// What the file is.
    pub role: FileRole,
    /// Parser output for the file.
    #[sea_orm(column_type = "Json")]
    pub parsed: Json,
    /// The video a sidecar belongs to.
    pub video_id: Option<i64>,
    /// Episode key the file maps to, in the schema crate's text form.
    pub episode_key: Option<String>,
    /// Jellyfin name of a linked sidecar.
    pub sidecar_name: Option<String>,
}

#[derive(Copy, Clone, Debug, EnumIter, DeriveRelation)]
pub enum Relation {
    /// The owning release (`file.release_id` -> `release.id`,
    /// `ON DELETE CASCADE`).
    #[sea_orm(
        belongs_to = "super::release::Entity",
        from = "Column::ReleaseId",
        to = "super::release::Column::Id",
        on_delete = "Cascade"
    )]
    Release,
    /// The video a sidecar is linked to (`file.video_id` -> `file.id`,
    /// `ON DELETE SET NULL`, so deleting a video orphans its sidecars).
    #[sea_orm(
        belongs_to = "super::file::Entity",
        from = "Column::VideoId",
        to = "Column::Id",
        on_delete = "SetNull"
    )]
    Video,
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
    pub(crate) fn from_record(record: &FileRecord) -> Self {
        Self {
            id: record.id,
            release_id: record.release_id,
            rel_path: record.rel_path.clone(),
            inode: record.inode,
            size: record.size,
            mtime: record.mtime,
            role: record.role,
            parsed: record.parsed.clone(),
            video_id: record.video_id,
            episode_key: record.episode_key.clone(),
            sidecar_name: record.sidecar_name.clone(),
        }
    }

    /// The record this row holds.
    #[must_use]
    pub(crate) fn into_record(self) -> FileRecord {
        FileRecord {
            id: self.id,
            release_id: self.release_id,
            rel_path: self.rel_path,
            inode: self.inode,
            size: self.size,
            mtime: self.mtime,
            role: self.role,
            parsed: self.parsed,
            video_id: self.video_id,
            episode_key: self.episode_key,
            sidecar_name: self.sidecar_name,
        }
    }
}
