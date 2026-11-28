//! A release: one top-level folder, or a loose root video with its sidecars
//! (`release`).

use serde::{Deserialize, Serialize};
use serde_json::Value as Json;
use time::OffsetDateTime;

use super::state::ReleaseState;

/// One watched release. The pair `(root_id, rel_path)` identifies it in the
/// source tree; `id` is what children reference.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct ReleaseRecord {
    /// Store-assigned row id.
    pub id: i64,
    /// The source root the release sits under.
    pub root_id: i64,
    /// Path relative to the source root.
    pub rel_path: String,
    /// Pipeline state.
    pub state: ReleaseState,
    /// Parser output (title candidates, season hints, parsed files).
    pub parsed: Json,
    /// When the release was last scanned.
    pub last_scan_at: OffsetDateTime,
}
