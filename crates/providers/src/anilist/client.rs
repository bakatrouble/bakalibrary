//! The AniList client: two documents, the shared HTTP stack and the cache.
//!
//! `cynic` builds the query and decodes the result; the request is sent with
//! the factory's middleware client, so the proxy, user agent, timeouts and
//! retry policy from `[http]` apply (PLAN section 5.10). The rate limiter and
//! `429` handling live in [`super::rate_limit`], and `Media` answers are
//! cached in `meta_record` with a `refresh_after` that depends on whether the
//! entry is still airing.

use std::time::Duration;

use bakalibrary_store::records::MetaRecord;
use bakalibrary_store::repos::MetaRepo;
use cynic::{GraphQlResponse, QueryBuilder};
use reqwest::StatusCode;
use reqwest::header::ACCEPT;
use reqwest_middleware::ClientWithMiddleware;
use serde::Serialize;
use serde_json::Value;
use time::OffsetDateTime;

use crate::anilist::cache::{self, KIND, PROVIDER};
use crate::anilist::error::AnilistError;
use crate::anilist::graphql::fragments::{
    Media, MediaQuery, MediaType, MediaVariables, SearchHit, SearchQuery, SearchVariables,
};
use crate::anilist::rate_limit::{RateLimitHeaders, Throttle};
use crate::http::{HttpClientFactory, Provider};

/// AniList's public GraphQL endpoint. Tests override it with
/// [`AnilistClient::with_endpoint`].
pub const ENDPOINT: &str = "https://graphql.anilist.co";

/// Hits requested per search; the matcher scores this one page.
pub const DEFAULT_PAGE_SIZE: u8 = 10;

/// How many times a `429` is retried before giving up.
const MAX_RATE_LIMIT_ATTEMPTS: u8 = 3;

/// The longest HTTP body that is repeated in an error.
const ERROR_BODY_CHARS: usize = 200;

/// AniList, with the shared client, one rate limiter and the metadata cache.
pub struct AnilistClient {
    http: ClientWithMiddleware,
    endpoint: String,
    throttle: Throttle,
    cache: MetaRepo,
}

impl AnilistClient {
    /// Build the client from the shared factory. The cache is the store's
    /// `meta_record` repo.
    ///
    /// # Errors
    ///
    /// [`AnilistError::Client`] when the factory cannot build its client.
    pub fn new(factory: &HttpClientFactory, cache: MetaRepo) -> Result<Self, AnilistError> {
        Ok(Self {
            http: factory.middleware_client(Provider::Anilist)?,
            endpoint: ENDPOINT.to_owned(),
            throttle: Throttle::new(
                factory.rate_limiter(Provider::Anilist),
                factory.settings().limits.get(&Provider::Anilist).copied(),
            ),
            cache,
        })
    }

    /// Point the client at a fixture server.
    #[must_use]
    pub fn with_endpoint(mut self, endpoint: impl Into<String>) -> Self {
        self.endpoint = endpoint.into();
        self
    }

    /// The pacing currently in force, corrected from the response headers.
    pub async fn limit_per_minute(&self) -> u32 {
        self.throttle.limit_per_minute().await
    }

    /// Search anime by title and return the first page of hits.
    ///
    /// # Errors
    ///
    /// Any transport, status, GraphQL or decode failure.
    pub async fn search(&self, query: &str, per_page: u8) -> Result<Vec<SearchHit>, AnilistError> {
        let operation = SearchQuery::build(SearchVariables {
            search: Some(query.to_owned()),
            page: Some(1),
            per_page: Some(i32::from(per_page)),
            media_type: Some(MediaType::Anime),
        });
        let data = self.execute(&operation).await?;
        let decoded: SearchQuery = serde_json::from_value(data)?;
        Ok(decoded
            .page
            .and_then(|page| page.media)
            .unwrap_or_default()
            .into_iter()
            .flatten()
            .collect())
    }

    /// One entry with its relations, from the metadata cache when fresh.
    ///
    /// A `404` means the entry does not exist, which AniList reports as a
    /// GraphQL error with a null `Media`; that is `Ok(None)`, not a failure.
    ///
    /// # Errors
    ///
    /// Any transport, status, GraphQL, decode or cache failure.
    pub async fn media(&self, id: i32) -> Result<Option<Media>, AnilistError> {
        let provider_id = id.to_string();
        if let Some(media) = self.cached_media(&provider_id).await? {
            return Ok(Some(media));
        }
        let Some((media, payload)) = self.fetch_media(id).await? else {
            return Ok(None);
        };
        self.store_media(&provider_id, &media, payload).await?;
        Ok(Some(media))
    }

    /// A fresh cache record, if there is one and it decodes.
    async fn cached_media(&self, provider_id: &str) -> Result<Option<Media>, AnilistError> {
        let now = OffsetDateTime::now_utc();
        let Some(record) = self.cache.get(PROVIDER, provider_id, KIND).await? else {
            return Ok(None);
        };
        if record.refresh_after <= now {
            return Ok(None);
        }
        Ok(decode_cached(record.payload, provider_id))
    }

    /// Ask AniList for one entry. The returned payload is the `Media` object
    /// exactly as the server sent it, so the cache stores the provider's own
    /// shape.
    async fn fetch_media(&self, id: i32) -> Result<Option<(Media, Value)>, AnilistError> {
        let operation = MediaQuery::build(MediaVariables { id: Some(id) });
        let data = match self.execute(&operation).await {
            Ok(data) => data,
            Err(AnilistError::Http { status: 404, .. }) => return Ok(None),
            Err(error) => return Err(error),
        };
        let Some(payload) = data.get("Media").filter(|value| !value.is_null()).cloned() else {
            return Ok(None);
        };
        let media: Media = serde_json::from_value(payload.clone())?;
        Ok(Some((media, payload)))
    }

    /// Write the fetched entry to `meta_record` with its refresh window.
    async fn store_media(
        &self,
        provider_id: &str,
        media: &Media,
        payload: Value,
    ) -> Result<(), AnilistError> {
        let fetched_at = OffsetDateTime::now_utc();
        let record = MetaRecord {
            provider: PROVIDER.to_owned(),
            provider_id: provider_id.to_owned(),
            kind: KIND,
            payload,
            fetched_at,
            refresh_after: cache::refresh_after(media.status, fetched_at),
        };
        self.cache.put(&record).await?;
        Ok(())
    }

    /// Wait for the limiter, send one document, and decode its `data`.
    async fn execute(&self, operation: &impl Serialize) -> Result<Value, AnilistError> {
        for attempt in 1..=MAX_RATE_LIMIT_ATTEMPTS {
            let response = self.send(operation, attempt).await?;
            match self.outcome(response, attempt).await? {
                Outcome::Data(data) => return Ok(data),
                Outcome::RateLimited(delay) => {
                    if attempt == MAX_RATE_LIMIT_ATTEMPTS {
                        break;
                    }
                    tokio::time::sleep(delay).await;
                }
            }
        }
        tracing::warn!(
            attempts = MAX_RATE_LIMIT_ATTEMPTS,
            "AniList did not accept a request within the rate limit attempts"
        );
        Err(AnilistError::RateLimited {
            attempts: MAX_RATE_LIMIT_ATTEMPTS,
        })
    }

    /// Pace, send and read the response headers.
    async fn send(
        &self,
        operation: &impl Serialize,
        attempt: u8,
    ) -> Result<reqwest::Response, AnilistError> {
        self.throttle.acquire().await;
        let response = self
            .http
            .post(&self.endpoint)
            .header(ACCEPT, "application/json")
            .json(operation)
            .send()
            .await?;
        let limits = RateLimitHeaders::from_headers(response.headers());
        self.throttle.observe(&limits).await;
        tracing::debug!(
            status = response.status().as_u16(),
            limit = ?limits.limit,
            remaining = ?limits.remaining,
            attempt,
            "AniList response"
        );
        Ok(response)
    }

    /// Turn one response into decoded data or a rate-limit wait.
    async fn outcome(
        &self,
        response: reqwest::Response,
        attempt: u8,
    ) -> Result<Outcome, AnilistError> {
        let status = response.status();
        if status == StatusCode::TOO_MANY_REQUESTS {
            let limits = RateLimitHeaders::from_headers(response.headers());
            let delay = limits.retry_delay(now_epoch_secs());
            tracing::warn!(
                retry_after_secs = delay.as_secs(),
                attempt,
                "AniList rate limited"
            );
            return Ok(Outcome::RateLimited(delay));
        }
        if !status.is_success() {
            let message = response.text().await.unwrap_or_default();
            return Err(AnilistError::Http {
                status: status.as_u16(),
                message: shorten(&message),
            });
        }
        let body: GraphQlResponse<Value> = response.json().await?;
        if let Some(errors) = body.errors {
            return Err(AnilistError::GraphQl {
                messages: errors.into_iter().map(|error| error.message).collect(),
            });
        }
        body.data.map(Outcome::Data).ok_or(AnilistError::Empty)
    }
}

/// Decode a cached payload; an entry written by an older schema is dropped and
/// fetched again rather than failing the match.
fn decode_cached(payload: Value, provider_id: &str) -> Option<Media> {
    let media = serde_json::from_value::<Media>(payload)
        .inspect_err(|error| {
            tracing::warn!(
                provider_id,
                %error,
                "discarding an unreadable cached AniList entry"
            );
        })
        .ok()?;
    tracing::debug!(provider_id, "AniList entry from the metadata cache");
    Some(media)
}

/// What one AniList response gave: the decoded data, or how long to wait
/// before retrying a `429`.
enum Outcome {
    Data(Value),
    RateLimited(Duration),
}

/// Unix seconds now; an instant before 1970 counts as zero.
fn now_epoch_secs() -> u64 {
    u64::try_from(OffsetDateTime::now_utc().unix_timestamp()).unwrap_or(0)
}

/// The first [`ERROR_BODY_CHARS`] characters of an error body.
fn shorten(body: &str) -> String {
    body.chars().take(ERROR_BODY_CHARS).collect()
}
