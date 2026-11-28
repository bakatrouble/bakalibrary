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
///
/// AniList keeps the `Media` object as the server sent it. TMDB keeps the
/// fields bakalibrary uses, filled from `tmdb-rs`' decoded response: the crate
/// types only deserialize, so the client copies them into its own payload
/// types (with the artwork already at the download size), which round-trip
/// through this column.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct MetaRecord {
    /// Provider name, `anilist` or `tmdb`.
    pub provider: String,
    /// The provider's own id, canonical decimal text; for a TMDB season or
    /// episode, the composite `tv/<id>/season/<n>[/episode/<n>]`.
    pub provider_id: String,
    /// What the record describes.
    pub kind: MediaKind,
    /// The provider payload the client decodes: the provider's object for
    /// AniList, the client's own payload for TMDB.
    pub payload: Json,
    /// When the record was fetched.
    pub fetched_at: OffsetDateTime,
    /// When it should be fetched again.
    pub refresh_after: OffsetDateTime,
}
