//! Errors raised while reading or walking a source root.

use std::path::PathBuf;

use thiserror::Error;

/// A source scan could not be completed.
#[derive(Debug, Error)]
pub enum ScanError {
    /// The configured source root is missing, unreadable or not a directory.
    #[error("source root {0} is not a readable directory")]
    NotADirectory(PathBuf),
    /// Reading a directory entry or its metadata failed.
    #[error("reading {path}: {source}")]
    Io {
        /// The path that failed.
        path: PathBuf,
        /// The underlying error.
        #[source]
        source: std::io::Error,
    },
    /// An ignore glob does not compile.
    #[error("invalid ignore glob {pattern:?}: {source}")]
    Glob {
        /// The pattern as written.
        pattern: String,
        /// The glob parser error.
        #[source]
        source: globset::Error,
    },
    /// A path is not valid UTF-8. Releases and files are keyed by strings in
    /// the store, so a lossy conversion would silently break linking.
    #[error("path is not valid UTF-8: {0}")]
    NonUtf8Path(PathBuf),
    /// `scan_release` was given a path that is not a release under this root.
    #[error("{0} is not a release under this root")]
    NotARelease(String),
    /// `scan_release` was given an absolute path or a path with `..`.
    #[error("release path must be relative and stay inside the root: {0}")]
    InvalidReleasePath(String),
    /// The recursive walk failed (a folder could not be read).
    #[error("walking {path}: {source}")]
    Walk {
        /// The release folder being walked.
        path: PathBuf,
        /// The walker error.
        #[source]
        source: walkdir::Error,
    },
}
