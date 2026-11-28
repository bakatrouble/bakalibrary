//! Linking failures that stop the whole plan; a single release's problem is a
//! skipped release instead.

use thiserror::Error;

/// A library plan could not be built.
#[derive(Debug, Error)]
pub enum LinkError {
    /// A store read failed.
    #[error(transparent)]
    Store(#[from] bakalibrary_store::StoreError),
    /// The season resolver failed.
    #[error(transparent)]
    Matcher(#[from] bakalibrary_matcher::MatcherError),
    /// A match row's provider id is not a number.
    #[error("{0:?} is not a numeric provider id")]
    InvalidId(String),
    /// A stored override does not decode into its typed payload.
    #[error("override for {release} is invalid: {source}")]
    Override {
        /// The release path the rule is keyed by.
        release: String,
        /// The decode error.
        source: serde_json::Error,
    },
}
