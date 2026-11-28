//! The `meta_record` keys TMDB payloads use.
//!
//! Every record is `provider = "tmdb"`. The kind is [`MediaKind::Movie`] for a
//! film and [`MediaKind::Show`] for a show, a season and an episode; the
//! provider id names which of those it is, so one id space covers all four:
//!
//! * `movie/9362`
//! * `tv/40008`
//! * `tv/40008/season/3`
//! * `tv/40008/season/3/episode/1`
//!
//! The id is therefore not the bare TMDB number. Storing it this way keeps
//! the `(provider, provider_id, kind)` key unique without a fourth column.

use bakalibrary_schema::MediaKind;

/// `meta_record.provider` for every TMDB payload.
pub const PROVIDER: &str = "tmdb";

/// `meta_record.kind` for a movie payload.
pub const MOVIE: MediaKind = MediaKind::Movie;

/// `meta_record.kind` for a show, season or episode payload.
pub const SHOW: MediaKind = MediaKind::Show;

/// The provider id of one movie's details.
#[must_use]
pub fn movie(id: u64) -> String {
    format!("movie/{id}")
}

/// The provider id of one show's details.
#[must_use]
pub fn show(id: u64) -> String {
    format!("tv/{id}")
}

/// The provider id of one season's details.
#[must_use]
pub fn season(id: u64, season: u32) -> String {
    format!("tv/{id}/season/{season}")
}

/// The provider id of one episode's details.
#[must_use]
pub fn episode(id: u64, season: u32, episode: u32) -> String {
    format!("tv/{id}/season/{season}/episode/{episode}")
}

use bakalibrary_store::records::MetaRecord;
use bakalibrary_store::repos::MetaRepo;
use serde::de::DeserializeOwned;
use serde_json::Value;
use time::OffsetDateTime;

use crate::tmdb::error::TmdbError;
use crate::tmdb::payload::CachedPayload;

/// A fresh cache record that decodes, if there is one.
pub(super) async fn get<T: DeserializeOwned>(
    meta: &MetaRepo,
    provider_id: &str,
    kind: MediaKind,
) -> Result<Option<T>, TmdbError> {
    let now = OffsetDateTime::now_utc();
    let Some(record) = meta.get(PROVIDER, provider_id, kind).await? else {
        return Ok(None);
    };
    if record.refresh_after <= now {
        return Ok(None);
    }
    Ok(decode(record.payload, provider_id))
}

/// Write one payload with the refresh window its own airing state gives.
pub(super) async fn put<T: CachedPayload>(
    meta: &MetaRepo,
    provider_id: &str,
    kind: MediaKind,
    payload: &T,
) -> Result<(), TmdbError> {
    let now = OffsetDateTime::now_utc();
    let record = MetaRecord {
        provider: PROVIDER.to_owned(),
        provider_id: provider_id.to_owned(),
        kind,
        payload: serde_json::to_value(payload)?,
        fetched_at: now,
        refresh_after: payload.refresh_after(now),
    };
    meta.put(&record).await?;
    Ok(())
}

/// Decode a cached payload; an entry written by an older schema is dropped and
/// fetched again rather than failing the match.
fn decode<T: DeserializeOwned>(payload: Value, provider_id: &str) -> Option<T> {
    serde_json::from_value(payload)
        .inspect_err(|error| {
            tracing::warn!(
                provider_id,
                %error,
                "discarding an unreadable cached TMDB entry"
            );
        })
        .ok()
}
