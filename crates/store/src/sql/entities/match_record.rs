//! The `match` table: one accepted (or reviewed) match per release.

use bakalibrary_schema::MediaKind;
use sea_orm::entity::prelude::*;

use crate::records::match_record::MatchRecord;
use crate::records::state::MatchMethod;

#[derive(Clone, Debug, PartialEq, DeriveEntityModel)]
#[sea_orm(table_name = "match")]
pub struct Model {
    /// The matched release; a release has at most one match.
    #[sea_orm(primary_key, auto_increment = false)]
    pub release_id: i64,
    /// Provider name (`anilist` or `tmdb`).
    pub provider: String,
    /// The provider's own id as canonical decimal text.
    pub provider_id: String,
    /// What the match is.
    pub kind: MediaKind,
    /// Season the release maps to; `None` for a film.
    pub season: Option<i32>,
    /// Added to every parsed episode number of the release.
    pub episode_offset: i32,
    /// Score of the accepted candidate; `None` for a manual pin.
    pub score: Option<f64>,
    /// How the row was decided.
    pub method: MatchMethod,
    /// Candidate list the decision was made from.
    #[sea_orm(column_type = "Json")]
    pub candidates: Json,
    /// When the match was decided.
    pub decided_at: TimeDateTimeWithTimeZone,
}

#[derive(Copy, Clone, Debug, EnumIter, DeriveRelation)]
pub enum Relation {
    /// The matched release (`match.release_id` -> `release.id`,
    /// `ON DELETE CASCADE`).
    #[sea_orm(
        belongs_to = "super::release::Entity",
        from = "Column::ReleaseId",
        to = "super::release::Column::Id",
        on_delete = "Cascade"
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
    pub(crate) fn from_record(record: &MatchRecord) -> Self {
        Self {
            release_id: record.release_id,
            provider: record.provider.clone(),
            provider_id: record.provider_id.clone(),
            kind: record.kind,
            season: record.season,
            episode_offset: record.episode_offset,
            score: record.score,
            method: record.method,
            candidates: record.candidates.clone(),
            decided_at: record.decided_at,
        }
    }

    /// The record this row holds.
    #[must_use]
    pub(crate) fn into_record(self) -> MatchRecord {
        MatchRecord {
            release_id: self.release_id,
            provider: self.provider,
            provider_id: self.provider_id,
            kind: self.kind,
            season: self.season,
            episode_offset: self.episode_offset,
            score: self.score,
            method: self.method,
            candidates: self.candidates,
            decided_at: self.decided_at,
        }
    }
}
