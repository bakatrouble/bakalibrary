//! Typed failures from the anime-lists crosswalk loader.

use crate::http::HttpError;

/// Everything loading the crosswalk can fail with.
///
/// A stale copy on disk is not a failure: [`CrosswalkLoader::load`] falls back
/// to it when the download fails, and the error is returned only when there is
/// no usable copy. Transport errors are rebuilt without their URL, so no error
/// message repeats a proxy credential.
///
/// [`CrosswalkLoader::load`]: crate::crosswalk::CrosswalkLoader::load
#[derive(Debug, thiserror::Error)]
pub enum CrosswalkError {
    /// The shared HTTP factory could not build the client.
    #[error("cannot build the anime-lists HTTP client: {0}")]
    Client(#[from] HttpError),
    /// The request or response body did not complete (DNS, connection, TLS,
    /// timeout).
    #[error("the anime-lists request failed: {0}")]
    Transport(String),
    /// The server answered with a non-success status.
    #[error("anime-lists answered HTTP {status}: {message}")]
    Http {
        /// The HTTP status code.
        status: u16,
        /// The beginning of the body, shortened for a log line.
        message: String,
    },
    /// The server answered `304` but no cached copy exists to use.
    #[error("anime-lists answered 304 but no cached copy exists")]
    UnchangedWithoutCopy,
    /// The dataset is not the JSON array the loader indexes.
    #[error("cannot decode the anime-lists dataset: {0}")]
    Decode(#[from] serde_json::Error),
    /// The cached copy or the ETag file could not be read or written.
    #[error("cannot use the anime-lists copy: {0}")]
    Io(#[from] std::io::Error),
}
