//! The engine's error type.
//!
//! Each stage keeps its own failure type; this enum wraps them at the pipeline
//! boundary so a caller sees one error and the stage's message stays intact.
//! Provider failures inside one release are not propagated as an error: they
//! become a `release.failed` event and the batch continues.

use std::path::PathBuf;

use bakalibrary_matcher::MatcherError;
use bakalibrary_scan::ScanError;
use bakalibrary_store::StoreError;
use bakalibrary_sync::SyncError;
use thiserror::Error;

use crate::cleanup::CleanupError;
use crate::link::LinkError;
use crate::pipeline::CatalogError;

/// A pipeline pass could not complete.
#[derive(Debug, Error)]
pub enum EngineError {
    /// A store read or write failed.
    #[error(transparent)]
    Store(#[from] StoreError),
    /// The source tree could not be scanned.
    #[error(transparent)]
    Scan(#[from] ScanError),
    /// The linking stage failed.
    #[error(transparent)]
    Link(#[from] LinkError),
    /// The reconcile failed.
    #[error(transparent)]
    Sync(#[from] SyncError),
    /// The matcher rejected its input.
    #[error(transparent)]
    Matcher(#[from] MatcherError),
    /// A provider answer could not be fetched.
    #[error(transparent)]
    Catalog(#[from] CatalogError),
    /// A cleanup list, trash, restore or purge failed before it could act.
    #[error(transparent)]
    Cleanup(#[from] CleanupError),
    /// A parser result could not be stored as JSON.
    #[error("cannot store the parsed release: {0}")]
    Json(#[from] serde_json::Error),
    /// A release names a source root the store does not know.
    #[error("source root {id} is not in the store")]
    MissingRoot {
        /// The root id the queue named.
        id: i64,
    },
    /// The output root is not absolute, so the sync stage cannot write it.
    #[error("the output root {} must be absolute", path.display())]
    Output {
        /// The configured path.
        path: PathBuf,
    },
    /// A stored override row does not decode.
    #[error("override {release}: {reason}")]
    Override {
        /// The release whose rule could not be decoded.
        release: String,
        /// The decode error.
        reason: String,
    },
    /// A release id the caller named is not in the store.
    #[error("release {id} is not in the store")]
    MissingRelease {
        /// The id that was asked for.
        id: i64,
    },
    /// An action's fields do not make sense together.
    #[error("invalid action: {reason}")]
    InvalidAction {
        /// What is wrong.
        reason: String,
    },
}
