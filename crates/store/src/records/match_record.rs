//! The accepted match of a release (`match`).

use bakalibrary_schema::MediaKind;
use serde::{Deserialize, Serialize};
use serde_json::Value as Json;
use time::OffsetDateTime;

use super::state::MatchMethod;

/// One release's match: at most one row per release, keyed by `release_id`.
/// The candidate list the decision was made from travels with it, so the
/// review queue can show the alternatives without searching again.
///
/// A row exists for an accepted match (`method = auto`) and for a review with
/// a suggestion (`method = review`); the release state says which one links.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct MatchRecord {
    /// The matched release (also the primary key).
    pub release_id: i64,
    /// Provider name, `anilist` or `tmdb`.
    pub provider: String,
    /// The provider's own id, written as canonical decimal text.
    pub provider_id: String,
    /// What the match is.
    pub kind: MediaKind,
    /// Season the release maps to; `None` for a film and until resolved.
    pub season: Option<i32>,
    /// Added to every parsed episode number of the release.
    pub episode_offset: i32,
    /// Score the scorer gave the winner; `None` for a manual pin.
    pub score: Option<f64>,
    /// How the row was decided.
    pub method: MatchMethod,
    /// The candidate list the decision was made from, as the matcher wrote it.
    pub candidates: Json,
    /// When the match was decided.
    pub decided_at: OffsetDateTime,
}
