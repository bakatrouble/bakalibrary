//! The `source_root` table: the configured folders whose top-level entries
//! are releases.

use sea_orm::entity::prelude::*;

use crate::records::source_root::SourceRootRecord;

#[derive(Clone, Debug, PartialEq, Eq, DeriveEntityModel)]
#[sea_orm(table_name = "source_root")]
pub struct Model {
    #[sea_orm(primary_key)]
    pub id: i64,
    /// Unique: the same folder is configured once.
    pub path: String,
    /// The config kind hint (`anime` or `auto`), stored verbatim.
    pub kind_hint: String,
}

#[derive(Copy, Clone, Debug, EnumIter, DeriveRelation)]
pub enum Relation {
    /// Releases found under this root (`release.root_id`).
    #[sea_orm(has_many = "super::release::Entity")]
    Releases,
    /// Cleanup trash items that came from this root.
    #[sea_orm(has_many = "super::trash_item::Entity")]
    TrashItems,
}

impl Related<super::release::Entity> for Entity {
    fn to() -> RelationDef {
        Relation::Releases.def()
    }
}

impl Related<super::trash_item::Entity> for Entity {
    fn to() -> RelationDef {
        Relation::TrashItems.def()
    }
}

impl ActiveModelBehavior for ActiveModel {}

impl Model {
    /// The row for `record`.
    #[must_use]
    pub(crate) fn from_record(record: &SourceRootRecord) -> Self {
        Self {
            id: record.id,
            path: record.path.clone(),
            kind_hint: record.kind_hint.clone(),
        }
    }

    /// The record this row holds.
    #[must_use]
    pub(crate) fn into_record(self) -> SourceRootRecord {
        SourceRootRecord {
            id: self.id,
            path: self.path,
            kind_hint: self.kind_hint,
        }
    }
}
