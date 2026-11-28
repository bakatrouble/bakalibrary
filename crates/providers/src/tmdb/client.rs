//! The TMDB client: matching searches, typed details and the metadata cache.
//!
//! Every request goes through the shared plain client from [`crate::http`] via
//! `tmdb-rs`' `with_http_client`, so the proxy, timeout and user agent from
//! `[http]` apply (PLAN section 5.10). `tmdb-rs` takes a plain `reqwest` client
//! and not the middleware chain, so this module applies the factory's retry
//! policy to transport errors itself. A `429` is not retried here: the crate
//! already retries it once inside `send()` after sleeping for `Retry-After`
//! (spike: tmdb-client).
//!
//! * [`TmdbClient::search_movies`] and [`TmdbClient::search_tv`] take the year
//!   when it is known and pick the search language from the title (PLAN
//!   section 5.3). Search answers are not cached: TMDB cannot use the disk
//!   cache, and the matcher keeps the candidate list in `match`.
//! * [`TmdbClient::movie`], [`TmdbClient::tv`], [`TmdbClient::season`] and
//!   [`TmdbClient::episode`] fetch the details the layout needs and keep them
//!   in `meta_record`. The image lists and the tv external ids are fetched in
//!   the same operation and folded into that one payload, so a cached entry
//!   costs no request at all.

use std::future::Future;
use std::sync::Arc;
use std::time::{Duration, SystemTime};

use bakalibrary_store::repos::MetaRepo;
use governor::DefaultDirectRateLimiter;
use reqwest_retry::policies::ExponentialBackoff;
use reqwest_retry::{RetryDecision, RetryPolicy};
use tmdb_rs::{Client, Language, MovieShort, TvShort};

use crate::http::{HttpClientFactory, Provider};
use crate::tmdb::cache;
use crate::tmdb::convert;
use crate::tmdb::error::TmdbError;
use crate::tmdb::language::{primary_language, search_language};
use crate::tmdb::payload::{EpisodePayload, MoviePayload, SeasonPayload, ShowPayload};

/// TMDB, with the shared HTTP client, an optional pace and the metadata cache.
pub struct TmdbClient {
    client: Client,
    meta: MetaRepo,
    language: Language,
    limiter: Option<Arc<DefaultDirectRateLimiter>>,
    retry: ExponentialBackoff,
}

impl TmdbClient {
    /// Build the client from the shared factory.
    ///
    /// `token` is `BAKALIBRARY__TMDB_TOKEN`, either a v3 API key or a v4 read
    /// token; [`authenticate`] tells them apart. `metadata_language` is
    /// `naming.metadata_language`; its 639-1 primary subtag is what TMDB gets.
    ///
    /// # Errors
    ///
    /// [`TmdbError::MissingToken`] for a blank token,
    /// [`TmdbError::UnsupportedLanguage`] when the language has no 639-1 code,
    /// and [`TmdbError::Client`] when the factory cannot build the client.
    pub fn new(
        factory: &HttpClientFactory,
        token: &str,
        metadata_language: &str,
        cache: MetaRepo,
    ) -> Result<Self, TmdbError> {
        let token = token.trim();
        if token.is_empty() {
            return Err(TmdbError::MissingToken);
        }
        let language =
            primary_language(metadata_language).ok_or_else(|| TmdbError::UnsupportedLanguage {
                value: metadata_language.to_owned(),
            })?;
        let http = factory.client(Provider::Tmdb)?;
        Ok(Self {
            client: authenticate(token).with_http_client(http),
            meta: cache,
            language,
            limiter: factory.rate_limiter(Provider::Tmdb),
            retry: factory.retry_policy(),
        })
    }

    /// Point the client at a fixture server or another proxy host.
    #[must_use]
    pub fn with_base_url(mut self, base: impl Into<String>) -> Self {
        self.client = self.client.clone().with_base_url(base);
        self
    }

    /// Search movies by title, with the year when the release names one.
    ///
    /// # Errors
    ///
    /// Any transport, status, decode or cache failure.
    pub async fn search_movies(
        &self,
        query: &str,
        year: Option<i32>,
    ) -> Result<Vec<MovieShort>, TmdbError> {
        let language = search_language(query, self.language);
        let page = if let Some(year) = year_value(year) {
            self.call(|| {
                self.client
                    .search_movies(query)
                    .language(language)
                    .year(year)
                    .send()
            })
            .await?
        } else {
            self.call(|| self.client.search_movies(query).language(language).send())
                .await?
        };
        Ok(page.results)
    }

    /// Search shows by name, with the first air year when it is known.
    ///
    /// # Errors
    ///
    /// Any transport, status or decode failure.
    pub async fn search_tv(
        &self,
        query: &str,
        year: Option<i32>,
    ) -> Result<Vec<TvShort>, TmdbError> {
        let language = search_language(query, self.language);
        let page = if let Some(year) = year_value(year) {
            self.call(|| {
                self.client
                    .search_tv(query)
                    .language(language)
                    .year(year)
                    .send()
            })
            .await?
        } else {
            self.call(|| self.client.search_tv(query).language(language).send())
                .await?
        };
        Ok(page.results)
    }

    /// One movie with its artwork, from the metadata cache when fresh.
    ///
    /// A `404` is `Ok(None)`: the entry does not exist. A `404` on the images
    /// call leaves the artwork lists empty rather than losing the movie.
    ///
    /// # Errors
    ///
    /// Any transport, status, decode or cache failure other than `404`.
    pub async fn movie(&self, id: u64) -> Result<Option<MoviePayload>, TmdbError> {
        let provider_id = cache::movie(id);
        if let Some(payload) = cache::get(&self.meta, &provider_id, cache::MOVIE).await? {
            return Ok(Some(payload));
        }
        let language = self.language;
        let Some(details) = self
            .present(|| self.client.movie(id).language(language).send())
            .await?
        else {
            return Ok(None);
        };
        let images = self
            .present(|| self.client.movie_images(id).language(language).send())
            .await?
            .unwrap_or_default();
        let payload = convert::movie(&details, &images);
        cache::put(&self.meta, &provider_id, cache::MOVIE, &payload).await?;
        Ok(Some(payload))
    }

    /// One show with its seasons, external ids and artwork, from the cache
    /// when fresh.
    ///
    /// # Errors
    ///
    /// As [`Self::movie`].
    pub async fn tv(&self, id: u64) -> Result<Option<ShowPayload>, TmdbError> {
        let provider_id = cache::show(id);
        if let Some(payload) = cache::get(&self.meta, &provider_id, cache::SHOW).await? {
            return Ok(Some(payload));
        }
        let language = self.language;
        let Some(details) = self
            .present(|| self.client.tv(id).language(language).send())
            .await?
        else {
            return Ok(None);
        };
        let images = self
            .present(|| self.client.tv_images(id).language(language).send())
            .await?
            .unwrap_or_default();
        let external = self
            .present(|| self.client.tv_external_ids(id).send())
            .await?;
        let payload = convert::show(&details, &images, external.as_ref());
        cache::put(&self.meta, &provider_id, cache::SHOW, &payload).await?;
        Ok(Some(payload))
    }

    /// One season with its episodes and poster, from the cache when fresh.
    ///
    /// # Errors
    ///
    /// As [`Self::movie`].
    pub async fn season(&self, id: u64, season: u32) -> Result<Option<SeasonPayload>, TmdbError> {
        let provider_id = cache::season(id, season);
        if let Some(payload) = cache::get(&self.meta, &provider_id, cache::SHOW).await? {
            return Ok(Some(payload));
        }
        let language = self.language;
        let Some(details) = self
            .present(|| self.client.tv_season(id, season).language(language).send())
            .await?
        else {
            return Ok(None);
        };
        let images = self
            .present(|| {
                self.client
                    .tv_season_images(id, season)
                    .language(language)
                    .send()
            })
            .await?
            .unwrap_or_default();
        let payload = convert::season(&details, &images);
        cache::put(&self.meta, &provider_id, cache::SHOW, &payload).await?;
        Ok(Some(payload))
    }

    /// One episode's details and still, from the cache when fresh.
    ///
    /// # Errors
    ///
    /// As [`Self::movie`].
    pub async fn episode(
        &self,
        id: u64,
        season: u32,
        episode: u32,
    ) -> Result<Option<EpisodePayload>, TmdbError> {
        let provider_id = cache::episode(id, season, episode);
        if let Some(payload) = cache::get(&self.meta, &provider_id, cache::SHOW).await? {
            return Ok(Some(payload));
        }
        let language = self.language;
        let Some(details) = self
            .present(|| {
                self.client
                    .tv_episode(id, season, episode)
                    .language(language)
                    .send()
            })
            .await?
        else {
            return Ok(None);
        };
        let payload = convert::episode(&details);
        cache::put(&self.meta, &provider_id, cache::SHOW, &payload).await?;
        Ok(Some(payload))
    }

    /// Send one request, retrying a transport failure with the factory's
    /// policy and pacing it with the TMDB limiter when one is configured.
    async fn call<T, F, Fut>(&self, mut attempt: F) -> Result<T, TmdbError>
    where
        F: FnMut() -> Fut,
        Fut: Future<Output = tmdb_rs::Result<T>>,
    {
        let started = SystemTime::now();
        let mut failures = 0;
        loop {
            if let Some(limiter) = &self.limiter {
                limiter.until_ready().await;
            }
            match attempt().await {
                Ok(value) => return Ok(value),
                Err(tmdb_rs::Error::Transport(error)) => {
                    let error = TmdbError::from(tmdb_rs::Error::Transport(error));
                    let Some(delay) = delay(&self.retry, started, failures) else {
                        return Err(error);
                    };
                    tracing::warn!(
                        retry_after_ms = delay.as_millis(),
                        "retrying the TMDB request after a transport error"
                    );
                    failures += 1;
                    tokio::time::sleep(delay).await;
                }
                Err(error) => return Err(error.into()),
            }
        }
    }

    /// Send one request whose `404` means "the entry is absent".
    async fn present<T, F, Fut>(&self, attempt: F) -> Result<Option<T>, TmdbError>
    where
        F: FnMut() -> Fut,
        Fut: Future<Output = tmdb_rs::Result<T>>,
    {
        match self.call(attempt).await {
            Ok(value) => Ok(Some(value)),
            Err(TmdbError::NotFound) => Ok(None),
            Err(error) => Err(error),
        }
    }
}

impl std::fmt::Debug for TmdbClient {
    fn fmt(&self, formatter: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        formatter
            .debug_struct("TmdbClient")
            .field("language", &self.language)
            .field("paced", &self.limiter.is_some())
            .finish_non_exhaustive()
    }
}

/// Whether the next attempt is allowed and how long to wait first.
fn delay(policy: &ExponentialBackoff, started: SystemTime, failures: u32) -> Option<Duration> {
    match policy.should_retry(started, failures) {
        RetryDecision::Retry { execute_after } => Some(
            execute_after
                .duration_since(SystemTime::now())
                .unwrap_or_default(),
        ),
        RetryDecision::DoNotRetry => None,
    }
}

/// A release year TMDB can use; a zero or negative parse result is dropped.
fn year_value(year: Option<i32>) -> Option<u32> {
    year.and_then(|year| u32::try_from(year).ok())
        .filter(|year| *year > 0)
}

/// A v4 read token is a JWT (three dot-separated parts, header starts `eyJ`);
/// anything else is a v3 API key. The token never reaches a log line.
fn authenticate(token: &str) -> Client {
    if token.starts_with("eyJ") && token.matches('.').count() == 2 {
        Client::with_read_token(token)
    } else {
        Client::with_api_key(token)
    }
}
