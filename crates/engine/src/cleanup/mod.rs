//! Video-less folder cleanup: the list, the trash, restore and the purge.
//!
//! A source root's top-level folder with no video after the ignore rules, and
//! a loose sidecar at a root with no loose video of its stem, are offered for
//! cleanup. Nothing is deleted: an accepted row is renamed into
//! `cleanup.trash_dir`, which must be reachable from every source root by one
//! `rename` (a startup probe proves it), and can be restored until the purge
//! date (PLAN section 5.11).
//!
//! The list is advisory. Every action re-scans the path, compares the
//! fingerprint the UI showed and checks the conditions again, so a folder that
//! gained a video is refused rather than moved.

pub mod list;
pub mod probe;
pub(crate) mod row;
pub mod trash;

use std::path::PathBuf;

use bakalibrary_schema::FileRole;
use bakalibrary_store::records::TrashItemRecord;
use bakalibrary_store::records::state::{CleanupReason, TrashState};
use serde_json::{Value as Json, json};
use thiserror::Error;
use time::{Duration, OffsetDateTime};

/// The `[cleanup]` settings the engine acts on.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct CleanupSettings {
    /// Whether the trash actions are allowed. The list is built either way.
    pub enabled: bool,
    /// The trash root, absolute. A rename needs it on the same mount.
    pub trash_dir: PathBuf,
    /// How long a path must be quiet before it is offered.
    pub min_age: Duration,
    /// How long a trashed path is kept before the purge removes it.
    pub purge_after: Duration,
}

impl CleanupSettings {
    /// Settings with everything given.
    #[must_use]
    pub fn new(
        enabled: bool,
        trash_dir: PathBuf,
        min_age: Duration,
        purge_after: Duration,
    ) -> Self {
        Self {
            enabled,
            trash_dir,
            min_age,
            purge_after,
        }
    }

    /// Cleanup turned off, which is the engine's default and every test's
    /// starting point.
    #[must_use]
    pub fn disabled() -> Self {
        Self::new(
            false,
            PathBuf::new(),
            Duration::hours(24),
            Duration::days(30),
        )
    }
}

/// Whether a cleanup row is a release folder or a loose root file.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum CleanupKind {
    /// A top-level folder under a source root.
    Folder,
    /// A root-level file that belongs to no loose video.
    Loose,
}

/// One file under a cleanup row.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct CleanupFile {
    /// Path relative to the source root.
    pub rel_path: String,
    /// The role the scan gave it.
    pub role: FileRole,
    /// Size in bytes.
    pub size: u64,
    /// Modification time the fingerprint covers.
    pub mtime: OffsetDateTime,
}

/// How many files of one role a row holds.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct CleanupRoleCount {
    /// The role.
    pub role: FileRole,
    /// How many files have it.
    pub count: usize,
}

/// One path the cleanup list offers.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct CleanupRow {
    /// The source root the path lives under.
    pub root_id: i64,
    /// The root's absolute path.
    pub root: PathBuf,
    /// Folder path relative to the root, or the loose file's name.
    pub rel_path: String,
    /// Folder or loose file.
    pub kind: CleanupKind,
    /// Why it qualifies.
    pub reason: CleanupReason,
    /// Whether a person may select it. An unknown loose file is shown but
    /// never selectable.
    pub selectable: bool,
    /// Total size in bytes.
    pub size: u64,
    /// Number of files.
    pub file_count: usize,
    /// File count by role, in a stable role order.
    pub roles: Vec<CleanupRoleCount>,
    /// The newest modification time among the folder and its files.
    pub last_changed: OffsetDateTime,
    /// Hash of every path, size and mtime the UI showed.
    pub fingerprint: String,
    /// Every file, for the page's tree.
    pub files: Vec<CleanupFile>,
}

/// The cleanup page's list and the settings it was built with.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct CleanupList {
    /// Whether trash actions are allowed.
    pub enabled: bool,
    /// The configured quiet period.
    pub min_age: Duration,
    /// Rows ordered by root and path.
    pub rows: Vec<CleanupRow>,
}

/// One path a person asked to move to the trash.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct TrashRequest {
    /// The source root the row came from.
    pub root_id: i64,
    /// Folder path relative to the root, or the loose file's name.
    pub rel_path: String,
    /// The fingerprint the list showed.
    pub fingerprint: String,
}

/// One path the trash action refused, with the reason the page shows.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct CleanupRefusal {
    /// The source root the request named.
    pub root_id: i64,
    /// The path that was refused.
    pub rel_path: String,
    /// What changed or why it cannot be moved.
    pub reason: String,
}

/// What one trash action did.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct TrashOutcome {
    /// The rows that moved into the trash.
    pub trashed: Vec<TrashItemRecord>,
    /// The rows that were refused, with their reasons.
    pub refused: Vec<CleanupRefusal>,
}

/// A cleanup operation failed before it could touch one path.
#[derive(Debug, Error)]
pub enum CleanupError {
    /// The configuration does not allow trash actions.
    #[error("cleanup is not enabled, so nothing can be moved to the trash")]
    Disabled,
    /// The page named a path that is not one direct child of a source root.
    #[error("{rel_path:?} is not a direct child of a source root")]
    InvalidPath {
        /// The path the request named.
        rel_path: String,
    },
    /// The original path is now taken, so a restore would overwrite it.
    #[error("{} is occupied, so the trash item cannot be restored there", path.display())]
    Occupied {
        /// The path that exists again.
        path: PathBuf,
    },
    /// A trash row the request named does not exist.
    #[error("trash item {id} is not in the store")]
    MissingTrash {
        /// The id the request named.
        id: i64,
    },
    /// A trash row is not in the trashed state.
    #[error("trash item {id} is already {state}")]
    NotTrashed {
        /// The id the request named.
        id: i64,
        /// Its current state.
        state: &'static str,
    },
    /// A source root id the request named is not registered.
    #[error("source root {id} is not registered")]
    MissingRoot {
        /// The id the request named.
        id: i64,
    },
    /// A trash path or the original path could not be read, renamed or removed.
    #[error("{}: {source}", path.display())]
    Io {
        /// The path that failed.
        path: PathBuf,
        /// Why it failed.
        #[source]
        source: std::io::Error,
    },
    /// The startup probe could not rename a folder from the root into the
    /// trash and back.
    #[error(
        "the cleanup trash {} cannot be reached from {} by rename: {source}",
        trash.display(),
        root.display()
    )]
    Probe {
        /// The source root that was probed.
        root: PathBuf,
        /// The configured trash folder.
        trash: PathBuf,
        /// The rename error.
        #[source]
        source: std::io::Error,
    },
}

impl CleanupError {
    /// Refuse an action when cleanup is off.
    pub(crate) fn require_enabled(settings: &CleanupSettings) -> Result<(), Self> {
        if settings.enabled {
            Ok(())
        } else {
            Err(Self::Disabled)
        }
    }
}

/// The text form of a trash state, for a refusal message.
pub(crate) const fn trash_state_name(state: TrashState) -> &'static str {
    match state {
        TrashState::Trashed => "trashed",
        TrashState::Restored => "restored",
        TrashState::Purged => "purged",
    }
}

/// The event payload for one trash row.
pub(crate) fn item_payload(item: &TrashItemRecord) -> Json {
    json!({
        "id": item.id,
        "source_root_id": item.source_root_id,
        "original_rel_path": item.original_rel_path,
        "trash_path": item.trash_path,
        "size": item.size,
        "file_count": item.file_count,
        "reason": item.reason,
        "state": item.state,
    })
}

/// The refused half of a trash event.
pub(crate) fn refusal_payload(refusals: &[CleanupRefusal]) -> Vec<Json> {
    refusals
        .iter()
        .map(|refusal| {
            json!({
                "root_id": refusal.root_id,
                "rel_path": refusal.rel_path,
                "reason": refusal.reason,
            })
        })
        .collect()
}
