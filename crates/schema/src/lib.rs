//! Shared domain types: media kinds, file roles, parsed names, provider refs,
//! episode keys, match decisions and desired entries.
//!
//! The storage-facing kinds and the two values the matcher and the layout
//! share (a provider reference and an episode key) are here so far; the
//! parser, matcher and layout types land with their crates. Every type is
//! pure data: no I/O, no store access and no transport.

use serde::{Deserialize, Serialize};

mod desired;
mod episode;
mod provider;

pub use desired::{DesiredContent, DesiredEntry};
pub use episode::{EpisodeKey, InvalidEpisodeKey};
pub use provider::{InvalidProviderRef, ProviderKind, ProviderRef};

#[cfg(feature = "sea-orm")]
use sea_orm::{DeriveActiveEnum, EnumIter};

/// What a release is, once the parser and the provider agree.
///
/// Stored as the lowercase text in `match.kind` and `meta_record.kind`, and
/// written the same way in the config and the wire schema.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
#[cfg_attr(feature = "sea-orm", derive(EnumIter, DeriveActiveEnum))]
#[cfg_attr(
    feature = "sea-orm",
    sea_orm(
        rs_type = "String",
        rename_all = "snake_case",
        db_type = "String(sea_orm::sea_query::StringLen::None)"
    )
)]
pub enum MediaKind {
    /// An AniList entry: a series, film, OVA or special.
    Anime,
    /// A single film (`tmdb-movie`).
    Movie,
    /// An episodic show (`tmdb-tv`).
    Show,
}

/// What a file in a release is, decided by extension and folder path.
///
/// Stored as the lowercase text in `file.role`. `Image` and `Ignored` rows
/// are recorded so the UI can show why a file was skipped; they are never
/// linked into the library.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
#[cfg_attr(feature = "sea-orm", derive(EnumIter, DeriveActiveEnum))]
#[cfg_attr(
    feature = "sea-orm",
    sea_orm(
        rs_type = "String",
        rename_all = "snake_case",
        db_type = "String(sea_orm::sea_query::StringLen::None)"
    )
)]
pub enum FileRole {
    /// A playable video (`mkv`, `mp4`, `ts`, ...).
    Video,
    /// An external subtitle track (`ass`, `srt`, `sup`, ...).
    Subtitle,
    /// An external audio track (`mka`, `dts`, `flac`, ...).
    Audio,
    /// A font used by external ASS subtitles.
    Font,
    /// A creditless OP/ED, bonus video or other extra.
    Extra,
    /// Artwork or another image; recorded, never linked.
    Image,
    /// Ignored by an ignore glob or an unknown extension.
    Ignored,
}
