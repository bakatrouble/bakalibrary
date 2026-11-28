//! What reconcile can fail with.
//!
//! A path that is foreign or no longer matches the manifest is a
//! [`Conflict`](crate::Conflict), not an error: the plan skips it and reports
//! it. Only I/O and database failures, an unusable artwork source and an
//! unsafe root stop the run.

use std::path::PathBuf;

use thiserror::Error;

/// A reconcile failure.
#[derive(Debug, Error)]
pub enum SyncError {
    /// A filesystem operation failed.
    #[error("{}: {source}", path.display())]
    Io {
        /// The path that failed.
        path: PathBuf,
        /// The underlying error.
        source: std::io::Error,
    },
    /// A manifest row could not be read or written.
    #[error(transparent)]
    Store(#[from] bakalibrary_store::StoreError),
    /// An artwork URL could not be downloaded.
    #[error("cannot fetch artwork {url}: {reason}")]
    Artwork {
        /// The URL the layout asked for.
        url: String,
        /// Why the download failed.
        reason: String,
    },
    /// The output root is not usable as the base of the tree.
    #[error("output root {}: {reason}", path.display())]
    Root {
        /// The configured output root.
        path: PathBuf,
        /// What is wrong with it.
        reason: String,
    },
}

impl SyncError {
    /// An I/O error at `path`.
    pub(crate) fn io(path: impl Into<PathBuf>, source: std::io::Error) -> Self {
        Self::Io {
            path: path.into(),
            source,
        }
    }
}
