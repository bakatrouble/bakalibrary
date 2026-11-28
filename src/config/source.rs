//! Source roots and their media kind hints.

use std::path::PathBuf;

use serde::{Deserialize, Serialize};

/// What the source root is expected to hold.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Deserialize, Serialize)]
#[serde(rename_all = "lowercase")]
pub enum SourceKind {
    /// Always AniList; every release is anime.
    Anime,
    /// The parsed name decides the kind.
    Auto,
}

/// The kind an `auto` root falls back to when nothing else decides.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Deserialize, Serialize)]
#[serde(rename_all = "lowercase")]
pub enum SourceDefault {
    /// A movie unless episode numbers are found.
    Movie,
    /// A show unless the name parses as a movie.
    Show,
}

/// One `[[source]]` entry.
#[derive(Debug, Clone, Deserialize, Serialize)]
pub struct SourceConfig {
    /// Folder whose top-level entries are releases.
    pub path: PathBuf,
    /// Kind hint.
    pub kind: SourceKind,
    /// Fallback kind for an `auto` root (TOML key `default`, a Rust keyword).
    #[serde(default, rename = "default")]
    pub default_kind: Option<SourceDefault>,
}
