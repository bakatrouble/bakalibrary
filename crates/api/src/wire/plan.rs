//! The plan preview and the apply result.

use serde::Serialize;
use serde_json::Value as Json;

/// One operation the reconcile would perform.
/// @openapi
#[derive(Clone, Debug, PartialEq, Serialize)]
pub struct OperationView {
    /// `create`, `retarget` or `remove`.
    pub action: String,
    /// Path relative to the output root.
    pub path: String,
    /// `dir`, `symlink`, `nfo` or `image`.
    pub kind: String,
    /// The release that owns the path.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub owner: Option<i64>,
    /// The new link target or content hash; for a removal, the old one.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub target_or_hash: Option<String>,
}

/// A path the plan left alone and why.
/// @openapi
#[derive(Clone, Debug, PartialEq, Serialize)]
pub struct ConflictView {
    /// Path relative to the output root.
    pub path: String,
    /// The conflict's explanation.
    pub reason: String,
}

/// A matched release the layout could not plan.
/// @openapi
#[derive(Clone, Debug, PartialEq, Serialize)]
pub struct SkippedView {
    /// Store id.
    pub release_id: i64,
    /// Release path relative to its source root.
    pub rel_path: String,
    /// Why it could not be planned.
    pub reason: String,
}

/// The counts above a plan.
/// @openapi
#[derive(Clone, Debug, PartialEq, Serialize)]
pub struct PlanSummary {
    /// Releases the plan owns.
    pub releases: usize,
    /// Created paths.
    pub create: usize,
    /// Retargeted paths.
    pub retarget: usize,
    /// Removed paths.
    pub remove: usize,
    /// Paths left alone because of a conflict.
    pub conflicts: usize,
    /// Releases the layout could not plan.
    pub skipped: usize,
    /// Releases that lost a duplicate slot.
    pub duplicates: usize,
    /// Font files linked into the fallback folder.
    pub fonts_linked: usize,
    /// Font files no subtitle referenced.
    pub fonts_skipped: usize,
    /// Font files that could not be read.
    pub font_issues: usize,
    /// Total bytes in the fallback folder.
    pub fonts_bytes: u64,
}

/// The dry run: every operation and conflict, with the counts.
/// @openapi
#[derive(Clone, Debug, PartialEq, Serialize)]
pub struct PlanView {
    /// Every operation, writes first and removals deepest-first.
    pub operations: Vec<OperationView>,
    /// Every path the plan left alone.
    pub conflicts: Vec<ConflictView>,
    /// The counts above the list.
    pub summary: PlanSummary,
    /// Matched releases the layout could not plan.
    pub skipped: Vec<SkippedView>,
}

/// What one reconcile wrote.
/// @openapi
#[derive(Clone, Debug, PartialEq, Serialize)]
pub struct SyncView {
    /// Paths created or retargeted.
    pub written: usize,
    /// Paths removed.
    pub removed: usize,
    /// Paths the plan left alone.
    pub conflicts: usize,
    /// Releases the plan owns.
    pub planned: usize,
    /// Releases that lost a duplicate slot.
    pub duplicates: usize,
}

/// The result of an apply.
/// @openapi
#[derive(Clone, Debug, PartialEq, Serialize)]
pub struct ApplyResponse {
    /// What the reconcile wrote.
    pub sync: SyncView,
    /// Matched releases the layout could not plan.
    pub skipped: Vec<SkippedView>,
}

/// A duplicate that lost its slot, for the Problems page.
/// @openapi
#[derive(Clone, Debug, PartialEq, Serialize)]
pub struct DuplicateView {
    /// The library slot, as the matcher wrote it (a tagged JSON object).
    pub slot: Json,
    /// The release that links the slot.
    pub winner: String,
    /// The release that lost.
    pub duplicate: String,
    /// `override`, `source`, `resolution`, `version` or `tie`.
    pub reason: String,
}

/// An orphan sidecar: a subtitle, audio or font file no video owns.
/// @openapi
#[derive(Clone, Debug, PartialEq, Serialize)]
pub struct OrphanView {
    /// The release the file sits in.
    pub release_id: i64,
    /// The release path relative to its source root.
    pub release: String,
    /// The file row.
    pub file: super::releases::FileView,
}

/// The Problems page's one call.
/// @openapi
#[derive(Clone, Debug, PartialEq, Serialize)]
pub struct ProblemsView {
    /// Sidecars with no video in their release.
    pub orphans: Vec<OrphanView>,
    /// Releases that lost a duplicate slot.
    pub duplicates: Vec<DuplicateView>,
    /// Output paths a reconcile would leave alone.
    pub conflicts: Vec<ConflictView>,
    /// Matched releases the layout could not plan.
    pub skipped: Vec<SkippedView>,
    /// The newest `release.failed` events, with their provider errors.
    pub failed_events: Vec<super::events::EventView>,
}
