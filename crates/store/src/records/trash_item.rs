//! A path moved to the cleanup trash (`trash_item`): a release folder or
//! a loose sidecar.

use serde::{Deserialize, Serialize};
use time::OffsetDateTime;

use super::state::{CleanupReason, TrashState};

/// One trashed path, with what it held and when it is due for purging.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct TrashItemRecord {
    /// Store-assigned row id.
    pub id: i64,
    /// The source root the path came from.
    pub source_root_id: i64,
    /// Original path relative to the source root (a folder or a loose
    /// sidecar); restore puts it back here.
    pub original_rel_path: String,
    /// Path inside the trash folder.
    pub trash_path: String,
    /// Total size in bytes at trash time.
    pub size: i64,
    /// Number of files at trash time (one for a loose sidecar).
    pub file_count: i64,
    /// Why the path was offered for cleanup.
    pub reason: CleanupReason,
    /// When it was moved into the trash.
    pub trashed_at: OffsetDateTime,
    /// When the purge sweeper may delete it.
    pub purge_after: OffsetDateTime,
    /// Trashed, restored or purged.
    pub state: TrashState,
}
