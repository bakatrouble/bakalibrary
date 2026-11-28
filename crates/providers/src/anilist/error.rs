//! Typed failures from the AniList client.

use bakalibrary_store::StoreError;

use crate::http::HttpError;

/// Everything one AniList call can fail with.
#[derive(Debug, thiserror::Error)]
pub enum AnilistError {
    /// The shared HTTP factory could not build the client.
    #[error("cannot build the AniList HTTP client: {0}")]
    Client(#[from] HttpError),
    /// The request did not complete (DNS, connection, TLS, timeout).
    #[error("the AniList request failed: {0}")]
    Transport(#[from] reqwest_middleware::Error),
    /// The response body could not be read.
    #[error("cannot read the AniList response: {0}")]
    Read(#[from] reqwest::Error),
    /// A non-success status other than the handled `429`.
    #[error("AniList answered HTTP {status}: {message}")]
    Http {
        /// The HTTP status code.
        status: u16,
        /// The body, shortened for a log line.
        message: String,
    },
    /// AniList answered `200` with GraphQL errors.
    #[error("AniList returned GraphQL errors: {messages:?}")]
    GraphQl {
        /// Every `message` field, in order.
        messages: Vec<String>,
    },
    /// A successful response without a `data` object.
    #[error("the AniList response carried no data")]
    Empty,
    /// The body does not match the committed schema.
    #[error("cannot decode the AniList response: {0}")]
    Decode(#[from] serde_json::Error),
    /// Every attempt was answered with `429`.
    #[error("AniList stayed rate limited after {attempts} attempts")]
    RateLimited {
        /// How many requests were sent.
        attempts: u8,
    },
    /// The metadata cache could not be read or written.
    #[error("cannot use the metadata cache: {0}")]
    Cache(#[from] StoreError),
}
