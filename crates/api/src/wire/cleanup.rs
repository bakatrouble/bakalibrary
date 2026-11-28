//! The cleanup list, the trash and the actions on it.

use std::collections::BTreeMap;

use serde::{Deserialize, Serialize};
use time::OffsetDateTime;

/// One file under a cleanup row.
/// @openapi
#[derive(Clone, Debug, PartialEq, Eq, Serialize)]
pub struct CleanupFileView {
    /// Path relative to the source root.
    pub rel_path: String,
    /// Video, subtitle, audio, font, extra, image or ignored.
    pub role: String,
    /// Size in bytes.
    pub size: i64,
    /// Modification time at the scan.
    #[serde(with = "time::serde::rfc3339")]
    pub mtime: OffsetDateTime,
}

/// One path the cleanup list offers.
/// @openapi
#[derive(Clone, Debug, PartialEq, Eq, Serialize)]
pub struct CleanupRowView {
    /// The source root the path lives under.
    pub root_id: i64,
    /// The root's absolute path.
    pub root: String,
    /// Folder path relative to the root, or the loose file's name.
    pub rel_path: String,
    /// `folder` or `loose`.
    pub kind: String,
    /// `empty`, `sidecars_only`, `ignored_files_only` or `loose_sidecar`.
    pub reason: String,
    /// Whether a person may select the row. Unknown loose files are never
    /// selectable.
    pub selectable: bool,
    /// Total size in bytes.
    pub size: i64,
    /// Number of files.
    pub file_count: usize,
    /// File count by role (`video`, `subtitle`, `audio`, `font`, `extra`,
    /// `image`, `ignored`), in the plan's role order; a role with no file is
    /// omitted.
    pub roles: BTreeMap<String, usize>,
    /// The newest modification time among the folder and its files.
    #[serde(with = "time::serde::rfc3339")]
    pub last_changed: OffsetDateTime,
    /// Hash of every path, size and mtime the row showed. The trash action
    /// refuses the path when it no longer matches.
    pub fingerprint: String,
    /// Every file, for the page's tree.
    pub files: Vec<CleanupFileView>,
}

/// The cleanup page's whole answer.
/// @openapi
#[derive(Clone, Debug, PartialEq, Eq, Serialize)]
pub struct CleanupView {
    /// Whether the trash actions are allowed. The list is still shown when it
    /// is false.
    pub enabled: bool,
    /// The quiet period a path needs, in hours.
    pub min_age_hours: u64,
    /// Rows ordered by source root and path.
    pub rows: Vec<CleanupRowView>,
}

/// One path to move to the trash.
/// @openapi
#[derive(Clone, Debug, Deserialize)]
pub struct TrashRequestItem {
    /// The source root the row came from.
    pub root_id: i64,
    /// Folder path relative to the root, or the loose file's name.
    pub rel_path: String,
    /// The fingerprint the list showed for the row.
    pub fingerprint: String,
}

/// The paths one trash action should move.
/// @openapi
#[derive(Clone, Debug, Deserialize)]
pub struct TrashRequest {
    /// One entry per selected row.
    pub items: Vec<TrashRequestItem>,
}

/// One trashed path.
/// @openapi
#[derive(Clone, Debug, PartialEq, Eq, Serialize)]
pub struct TrashItemView {
    /// Store id.
    pub id: i64,
    /// The source root the path came from.
    pub root_id: i64,
    /// Where the path was before it moved.
    pub original_rel_path: String,
    /// Size in bytes when it moved.
    pub size: i64,
    /// Number of files when it moved.
    pub file_count: i64,
    /// Why it was offered for cleanup.
    pub reason: String,
    /// When it moved into the trash.
    #[serde(with = "time::serde::rfc3339")]
    pub trashed_at: OffsetDateTime,
    /// When the purge may delete it.
    #[serde(with = "time::serde::rfc3339")]
    pub purge_after: OffsetDateTime,
    /// `trashed`, `restored` or `purged`.
    pub state: String,
}

/// One selected path the trash action refused.
/// @openapi
#[derive(Clone, Debug, PartialEq, Eq, Serialize)]
pub struct TrashRefusalView {
    /// The source root the request named.
    pub root_id: i64,
    /// The path that was refused.
    pub rel_path: String,
    /// What changed or why it cannot be moved.
    pub reason: String,
}

/// What one trash action did.
/// @openapi
#[derive(Clone, Debug, PartialEq, Eq, Serialize)]
pub struct TrashView {
    /// The paths that moved into the trash.
    pub items: Vec<TrashItemView>,
    /// The paths that were refused, with their reasons.
    pub refused: Vec<TrashRefusalView>,
}
