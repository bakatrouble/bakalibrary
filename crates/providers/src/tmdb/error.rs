//! Typed failures from the TMDB client.

use std::time::Duration;

use bakalibrary_store::StoreError;

use crate::http::HttpError;

/// Everything one TMDB call can fail with.
///
/// A `404` is not here: like AniList, a missing entry is `Ok(None)` so the
/// matcher can treat it as "no match". The TMDB body never contains the API
/// token, and a transport error is rebuilt without its URL, so no message
/// repeats the credential.
#[derive(Debug, thiserror::Error)]
pub enum TmdbError {
    /// The shared HTTP factory could not build the client.
    #[error("cannot build the TMDB HTTP client: {0}")]
    Client(#[from] HttpError),
    /// No token was configured.
    #[error("TMDB needs a token in BAKALIBRARY__TMDB_TOKEN")]
    MissingToken,
    /// The configured metadata language has no ISO 639-1 primary subtag.
    #[error("TMDB cannot be asked for language {value:?}: no ISO 639-1 code")]
    UnsupportedLanguage {
        /// The configured value, such as `en-US` or `klingon`.
        value: String,
    },
    /// The request did not complete (DNS, connection, TLS, timeout). The
    /// message has the URL removed, so it carries no token.
    #[error("the TMDB request failed: {0}")]
    Transport(String),
    /// TMDB answered with its own error body.
    #[error("TMDB answered error {code}: {message}")]
    Api {
        /// TMDB's `status_code`.
        code: i32,
        /// TMDB's `status_message`.
        message: String,
    },
    /// A `429`, or TMDB's error code 25 ("too many requests").
    #[error("TMDB rate limited the request (retry after {retry_after:?})")]
    RateLimited {
        /// The `Retry-After` delay when the crate saw one.
        retry_after: Option<Duration>,
    },
    /// The entry does not exist. Only search and the detail calls turn this
    /// into `None`; a failure of an accompanying images call is swallowed.
    #[error("the TMDB entry does not exist")]
    NotFound,
    /// The response could not be decoded, or a requested append was absent.
    #[error("cannot decode the TMDB response: {0}")]
    Decode(String),
    /// The cached payload does not match the payload type.
    #[error("cannot read or write the TMDB payload: {0}")]
    Json(#[from] serde_json::Error),
    /// The metadata cache could not be read or written.
    #[error("cannot use the metadata cache: {0}")]
    Cache(#[from] StoreError),
}

impl From<tmdb_rs::Error> for TmdbError {
    fn from(error: tmdb_rs::Error) -> Self {
        match error {
            tmdb_rs::Error::Transport(error) => Self::Transport(error.without_url().to_string()),
            // TMDB's "your request to the API too many times" body.
            tmdb_rs::Error::Tmdb { code: 25, .. } => Self::RateLimited { retry_after: None },
            tmdb_rs::Error::Tmdb { code, message } => Self::Api { code, message },
            tmdb_rs::Error::NotFound => Self::NotFound,
            tmdb_rs::Error::RateLimited { retry_after } => Self::RateLimited { retry_after },
            tmdb_rs::Error::MissingAppend(name) => {
                Self::Decode(format!("the {name} append is missing"))
            }
            tmdb_rs::Error::Decode(error) => Self::Decode(error.to_string()),
        }
    }
}
