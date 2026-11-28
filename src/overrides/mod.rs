//! The override commands: `review`, `pin`, `overrides export` and
//! `overrides import`.
//!
//! An override is the durable rule a person writes; it always beats automatic
//! matching (PLAN section 5.3). The web UI is the main editor, and these
//! commands cover the scripting side: list the review queue, pin one release
//! path to a provider ref, and copy every rule to or from TOML.
//!
//! The key of a rule is the release path as stored in `release.rel_path`, or
//! a glob when it contains `*` or `?`. `OverrideRepo` decides which rule
//! applies; these commands write rules through it.

mod file;
mod pin;
mod review;

use std::path::PathBuf;

pub use file::{export, import};
pub use pin::{PinOutcome, pin};
pub use review::ReviewReport;

use bakalibrary_store::StoreError;

/// How many of a counted noun to say, for a one-line result.
pub(crate) fn plural<'a>(count: usize, one: &'a str, many: &'a str) -> &'a str {
    if count == 1 { one } else { many }
}

/// A failure of one override command.
#[derive(Debug, thiserror::Error)]
pub enum OverridesError {
    /// The store rejected or failed a write or read.
    #[error(transparent)]
    Store(#[from] StoreError),
    /// The ref a person typed is not `anilist:<id>`, `tmdb-tv:<id>` or
    /// `tmdb-movie:<id>`.
    #[error(transparent)]
    ProviderRef(#[from] bakalibrary_schema::InvalidProviderRef),
    /// No release has the path a pin named.
    #[error("no release has the path {release:?}")]
    UnknownRelease {
        /// The path that was asked for.
        release: String,
    },
    /// A stored rule does not decode to the typed payload.
    #[error("override {key:?} does not decode: {source}")]
    Decode {
        /// The rule's key.
        key: String,
        /// The decoding failure.
        source: serde_json::Error,
    },
    /// A TOML file or scratch file could not be read.
    #[error("reading {}: {source}", path.display())]
    Read {
        /// The path that failed.
        path: PathBuf,
        /// The underlying error.
        source: std::io::Error,
    },
    /// The export file could not be written.
    #[error("writing {}: {source}", path.display())]
    Write {
        /// The path that failed.
        path: PathBuf,
        /// The underlying error.
        source: std::io::Error,
    },
    /// The TOML file does not parse.
    #[error("parsing {}: {source}", path.display())]
    Toml {
        /// The file that failed.
        path: PathBuf,
        /// The parser's report.
        source: toml::de::Error,
    },
    /// The parsed rules cannot be written as TOML.
    #[error("writing the override TOML: {0}")]
    Encode(#[from] toml::ser::Error),
    /// The file names the same key twice.
    #[error("the file names the override key {0:?} more than once")]
    DuplicateKey(String),
    /// One rule in the file is not usable.
    #[error("override {key:?} in the file is invalid: {reason}")]
    Invalid {
        /// The rule's key.
        key: String,
        /// What is wrong with it.
        reason: String,
    },
}
