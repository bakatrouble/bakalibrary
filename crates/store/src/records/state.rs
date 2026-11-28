//! Store-owned enums: the fixed text values of the state and role columns.
//!
//! These are storage concepts, not provider or parser vocabulary, so they
//! live here rather than in `bakalibrary-schema`. Each one is stored as the
//! same lowercase text `serde` writes, so the database, the wire and the
//! tests agree on one spelling.

use sea_orm::{DeriveActiveEnum, EnumIter};
use serde::{Deserialize, Serialize};

/// Where a release stands in the pipeline (`release.state`).
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
#[derive(EnumIter, DeriveActiveEnum)]
#[sea_orm(
    rs_type = "String",
    rename_all = "snake_case",
    db_type = "String(sea_orm::sea_query::StringLen::None)"
)]
pub enum ReleaseState {
    /// Discovered, not processed since the last event.
    Pending,
    /// Matched with enough confidence to be linked.
    Matched,
    /// Needs a human decision; candidates are stored, nothing is linked.
    Review,
    /// An override marks the release as ignored.
    Ignored,
    /// Holds no video, so nothing is linked.
    Empty,
}

/// How a match was decided (`match.method`).
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
#[derive(EnumIter, DeriveActiveEnum)]
#[sea_orm(
    rs_type = "String",
    rename_all = "snake_case",
    db_type = "String(sea_orm::sea_query::StringLen::None)"
)]
pub enum MatchMethod {
    /// Accepted by the scorer at or above the auto threshold.
    Auto,
    /// Set by a person (the web UI or `pin`) and stored in `override`.
    Override,
    /// The scorer's best candidate, kept for the review queue.
    ///
    /// A review row carries the scored candidate list and is never linked by
    /// itself: the release stays in `release.state = review` until a person
    /// accepts the suggestion (then it becomes `auto` with `matched`) or pins
    /// another ref (an override).
    Review,
}

/// What a manifest row represents in the output tree (`manifest.entry_kind`).
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
#[derive(EnumIter, DeriveActiveEnum)]
#[sea_orm(
    rs_type = "String",
    rename_all = "snake_case",
    db_type = "String(sea_orm::sea_query::StringLen::None)"
)]
pub enum ManifestEntryKind {
    /// A folder bakalibrary created (a show, season or extra directory).
    Dir,
    /// A symlink bakalibrary created; `target_or_hash` holds its target.
    Symlink,
    /// An NFO file bakalibrary wrote; `target_or_hash` holds the BLAKE3 hash.
    Nfo,
    /// An artwork file bakalibrary wrote; `target_or_hash` holds the hash.
    Image,
}

/// Lifecycle of a cleanup trashed folder (`trash_item.state`).
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
#[derive(EnumIter, DeriveActiveEnum)]
#[sea_orm(
    rs_type = "String",
    rename_all = "snake_case",
    db_type = "String(sea_orm::sea_query::StringLen::None)"
)]
pub enum TrashState {
    /// The folder sits in the trash folder and can be restored or purged.
    Trashed,
    /// Restored to its original path; the row is kept as history.
    Restored,
    /// Deleted for good.
    Purged,
}

/// Why the cleanup list offered a path (`trash_item.reason`).
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
#[derive(EnumIter, DeriveActiveEnum)]
#[sea_orm(
    rs_type = "String",
    rename_all = "snake_case",
    db_type = "String(sea_orm::sea_query::StringLen::None)"
)]
pub enum CleanupReason {
    /// The release folder holds no files at all.
    Empty,
    /// Only subtitles, audio, fonts and the release's own metadata.
    SidecarsOnly,
    /// Only files matched by an ignore glob.
    IgnoredFilesOnly,
    /// A loose sidecar at a source root with no loose video of its stem.
    LooseSidecar,
}
