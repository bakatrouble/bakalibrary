//! What can fail while setting up or running the watcher.

use std::path::PathBuf;

use bakalibrary_scan::ScanError;
use bakalibrary_store::StoreError;
use thiserror::Error;

/// A watcher setup or mapping failure.
///
/// A failure while handling events is logged instead of returning: a
/// transient store or scan error must not take the daemon down, and the next
/// periodic rescan repairs the state.
#[derive(Debug, Error)]
pub enum WatchError {
    /// The debounced watcher could not be created.
    #[error("cannot create the filesystem watcher: {0}")]
    Debouncer(#[from] notify::Error),
    /// A source root could not be watched.
    #[error("cannot watch {path}: {source}")]
    Watch {
        /// The root path.
        path: PathBuf,
        /// The backend error.
        #[source]
        source: notify::Error,
    },
    /// A configured root cannot be made absolute.
    #[error("cannot resolve the source root {path}: {source}")]
    Absolute {
        /// The configured path.
        path: PathBuf,
        /// The underlying error.
        #[source]
        source: std::io::Error,
    },
    /// Mapping an event path to a release failed.
    #[error("cannot resolve the release for {path}: {source}")]
    Scan {
        /// The path the event named.
        path: PathBuf,
        /// The scan error.
        #[source]
        source: ScanError,
    },
    /// A store read or write failed.
    #[error(transparent)]
    Store(#[from] StoreError),
}
