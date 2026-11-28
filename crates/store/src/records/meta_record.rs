//! A cached provider record (`meta_record`).

use bakalibrary_schema::MediaKind;
use serde::{Deserialize, Serialize};
use serde_json::Value as Json;
use time::OffsetDateTime;

/// One provider payload, keyed by `(provider, provider_id, kind)`.
///
/// AniList and TMDB responses are stored here; `refresh_after` is the next
/// time the provider may be asked again (one day for airing entries, fourteen
/// for finished ones). HTTP caching for the other clients is a disk cache,
/// not a table.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct MetaRecord {
    /// Provider name, `anilist` or `tmdb`.
    pub provider: String,
    /// The provider's own id, canonical decimal text.
    pub provider_id: String,
    /// What the record describes.
    pub kind: MediaKind,
    /// The provider's own response object, carrying the fields bakalibrary
    /// uses. It is kept as the provider sent it, not normalised, so the same
    /// fragment decodes a cached payload and a live answer.
    pub payload: Json,
    /// When the record was fetched.
    pub fetched_at: OffsetDateTime,
    /// When it should be fetched again.
    pub refresh_after: OffsetDateTime,
}
