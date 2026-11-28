//! Decode the provider payloads the matcher cached.
//!
//! The linking stage is offline: it uses the `meta_record` rows the matching
//! stage wrote, and a release whose metadata is missing is reported as
//! skipped instead of being fetched again. A plan therefore never spends a
//! provider request, and the daemon owns refreshing the cache.

use async_trait::async_trait;
use bakalibrary_matcher::MatcherError;
use bakalibrary_matcher::season::MediaSource;
use bakalibrary_providers::anilist::{self, Media};
use bakalibrary_providers::tmdb::{MoviePayload, SeasonPayload, ShowPayload, cache};
use bakalibrary_schema::MediaKind;
use bakalibrary_store::Store;
use serde::de::DeserializeOwned;

use super::LinkError;

/// One cached film payload.
pub(crate) async fn movie(store: &Store, id: u64) -> Result<Option<MoviePayload>, LinkError> {
    cached(store, cache::PROVIDER, &cache::movie(id), cache::MOVIE).await
}

/// One cached show payload.
pub(crate) async fn show(store: &Store, id: u64) -> Result<Option<ShowPayload>, LinkError> {
    cached(store, cache::PROVIDER, &cache::show(id), cache::SHOW).await
}

/// Every cached season of a show, in the order the show lists them.
pub(crate) async fn seasons(
    store: &Store,
    id: u64,
    numbers: impl IntoIterator<Item = u32>,
) -> Result<Vec<SeasonPayload>, LinkError> {
    let mut seasons = Vec::new();
    for number in numbers {
        if let Some(season) = cached::<SeasonPayload>(
            store,
            cache::PROVIDER,
            &cache::season(id, number),
            cache::SHOW,
        )
        .await?
        {
            seasons.push(season);
        }
    }
    Ok(seasons)
}

/// One cached AniList entry.
pub(crate) async fn media(store: &Store, id: i64) -> Result<Option<Media>, LinkError> {
    let provider_id = id.to_string();
    cached(store, anilist::PROVIDER, &provider_id, anilist::KIND).await
}

/// Decode one row; a payload written by an older shape is a cache miss.
async fn cached<T: DeserializeOwned>(
    store: &Store,
    provider: &str,
    provider_id: &str,
    kind: MediaKind,
) -> Result<Option<T>, LinkError> {
    let Some(record) = store.meta.get(provider, provider_id, kind).await? else {
        return Ok(None);
    };
    Ok(serde_json::from_value(record.payload)
        .inspect_err(|error| {
            tracing::warn!(
                provider,
                provider_id,
                %error,
                "discarding an unreadable cached provider entry"
            );
        })
        .ok())
}

/// The AniList entries the season resolver may read: the cache, and nothing
/// else.
pub(crate) struct CachedMedia<'a> {
    store: &'a Store,
}

impl<'a> CachedMedia<'a> {
    pub(crate) const fn new(store: &'a Store) -> Self {
        Self { store }
    }
}

#[async_trait]
impl MediaSource for CachedMedia<'_> {
    async fn media(&self, id: i32) -> Result<Option<Media>, MatcherError> {
        media(self.store, i64::from(id))
            .await
            .map_err(MatcherError::source)
    }
}
