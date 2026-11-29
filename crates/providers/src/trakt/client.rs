//! The HTTP side of the Trakt client.

use bakalibrary_schema::MediaKind;
use reqwest_middleware::ClientWithMiddleware;

use super::payload::{Alias, SearchHit};
use crate::http::{HttpClientFactory, HttpError, Provider};

/// The production API root.
pub const API_ROOT: &str = "https://api.trakt.tv";

/// Hits asked for per search; the matcher scores them all.
const SEARCH_LIMIT: &str = "20";

/// A Trakt request that did not produce an answer.
#[derive(Debug, thiserror::Error)]
pub enum TraktError {
    /// The shared HTTP client could not be built.
    #[error(transparent)]
    Http(#[from] HttpError),
    /// The request failed after the retry policy gave up.
    #[error("Trakt request failed: {0}")]
    Transport(#[from] reqwest_middleware::Error),
    /// Trakt answered with an error status.
    #[error("Trakt answered {status}")]
    Status {
        /// The HTTP status code.
        status: u16,
    },
    /// The answer was not the JSON the endpoint documents.
    #[error("Trakt sent an answer that does not decode: {0}")]
    Decode(#[from] reqwest::Error),
    /// The request URL could not be built.
    #[error("Trakt request URL is invalid: {0}")]
    Url(#[from] url::ParseError),
}

/// Trakt search with the client ID, over the shared middleware client.
pub struct TraktClient {
    http: ClientWithMiddleware,
    api_key: String,
    root: String,
}

impl TraktClient {
    /// Build the client from the factory and the client ID.
    ///
    /// # Errors
    ///
    /// The factory cannot build the client.
    pub fn new(factory: &HttpClientFactory, api_key: &str) -> Result<Self, TraktError> {
        Ok(Self {
            http: factory.middleware_client(Provider::Trakt)?,
            api_key: api_key.trim().to_owned(),
            root: API_ROOT.to_owned(),
        })
    }

    /// Point the client at another root; tests use a local server.
    #[must_use]
    pub fn with_root(mut self, root: &str) -> Self {
        root.trim_end_matches('/').clone_into(&mut self.root);
        self
    }

    /// Search movies or shows by title, optionally with the year.
    ///
    /// Anime is not a Trakt kind, so an anime search answers no hits without a
    /// request.
    ///
    /// # Errors
    ///
    /// The request failed, Trakt answered an error status, or the answer does
    /// not decode.
    pub async fn search(
        &self,
        kind: MediaKind,
        query: &str,
        year: Option<i32>,
    ) -> Result<Vec<SearchHit>, TraktError> {
        let Some(segment) = segment(kind) else {
            return Ok(Vec::new());
        };
        let url = format!("{}/search/{segment}", self.root);
        let mut parameters = vec![
            ("query", query.to_owned()),
            ("limit", SEARCH_LIMIT.to_owned()),
        ];
        if let Some(year) = year {
            parameters.push(("years", year.to_string()));
        }
        self.get(&url, &parameters).await
    }

    /// The other titles of one movie or show, by its Trakt id.
    ///
    /// # Errors
    ///
    /// As [`Self::search`].
    pub async fn aliases(&self, kind: MediaKind, trakt_id: u64) -> Result<Vec<Alias>, TraktError> {
        let Some(segment) = segment(kind) else {
            return Ok(Vec::new());
        };
        let url = format!("{}/{segment}s/{trakt_id}/aliases", self.root);
        self.get(&url, &[]).await
    }

    async fn get<T: serde::de::DeserializeOwned>(
        &self,
        url: &str,
        parameters: &[(&str, String)],
    ) -> Result<T, TraktError> {
        let address = url::Url::parse_with_params(url, parameters)?;
        let response = self
            .http
            .get(address)
            .header("trakt-api-key", &self.api_key)
            .header("trakt-api-version", "2")
            .header("Content-Type", "application/json")
            .send()
            .await?;
        let status = response.status();
        if !status.is_success() {
            return Err(TraktError::Status {
                status: status.as_u16(),
            });
        }
        Ok(response.json().await?)
    }
}

/// The Trakt path segment of a kind: `movie` or `show`.
const fn segment(kind: MediaKind) -> Option<&'static str> {
    match kind {
        MediaKind::Movie => Some("movie"),
        MediaKind::Show => Some("show"),
        MediaKind::Anime => None,
    }
}
