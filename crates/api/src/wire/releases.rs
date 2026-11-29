//! Releases, their files, matches, overrides and the actions on them.

use serde::{Deserialize, Serialize};
use serde_json::Value as Json;
use time::OffsetDateTime;

/// One release row as the lists show it.
/// @openapi
#[derive(Clone, Debug, PartialEq, Serialize)]
pub struct ReleaseSummary {
    /// Store id.
    pub id: i64,
    /// Source root the release lives under.
    pub root_id: i64,
    /// Path relative to the source root.
    pub rel_path: String,
    /// Pipeline state (`pending`, `matched`, `review`, `ignored`, `empty`).
    pub state: String,
    /// Parser output (title candidates, season hints and parsed files).
    pub parsed: Json,
    /// When the release was last scanned.
    #[serde(with = "time::serde::rfc3339")]
    pub last_scan_at: OffsetDateTime,
    /// The accepted or suggested match, when there is one.
    #[serde(rename = "match", skip_serializing_if = "Option::is_none")]
    pub matched: Option<MatchView>,
}

/// One file of a release.
/// @openapi
#[derive(Clone, Debug, PartialEq, Serialize)]
pub struct FileView {
    /// Store id.
    pub id: i64,
    /// Path relative to the source root.
    pub rel_path: String,
    /// Video, subtitle, audio, font, extra, image or ignored.
    pub role: String,
    /// Inode at the last scan.
    pub inode: i64,
    /// Size in bytes at the last scan.
    pub size: i64,
    /// Modification time at the last scan.
    #[serde(with = "time::serde::rfc3339")]
    pub mtime: OffsetDateTime,
    /// Parser output for this file.
    pub parsed: Json,
    /// The video a sidecar belongs to; absent for a video or an orphan.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub video_id: Option<i64>,
    /// Episode key the file maps to.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub episode_key: Option<String>,
    /// Jellyfin name of a linked sidecar.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub sidecar_name: Option<String>,
}

/// One accepted match or review suggestion.
/// @openapi
#[derive(Clone, Debug, PartialEq, Serialize)]
pub struct MatchView {
    /// The release it belongs to.
    pub release_id: i64,
    /// `anilist` or `tmdb`.
    pub provider: String,
    /// The provider's own id.
    pub provider_id: String,
    /// `anime`, `movie` or `show`.
    pub kind: String,
    /// Library season, when resolved.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub season: Option<i32>,
    /// Added to every parsed episode number.
    pub episode_offset: i32,
    /// The scorer's winning score; absent for a manual pin.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub score: Option<f64>,
    /// `auto`, `review` or `override`.
    pub method: String,
    /// The scored candidate list the decision was made from.
    pub candidates: Json,
    /// When the match was decided.
    #[serde(with = "time::serde::rfc3339")]
    pub decided_at: OffsetDateTime,
}

/// One output path the release owns.
/// @openapi
#[derive(Clone, Debug, PartialEq, Serialize)]
pub struct ManifestView {
    /// Path relative to the output root.
    pub path: String,
    /// `dir`, `symlink`, `nfo` or `image`.
    pub kind: String,
    /// Symlink target, or the content hash of an NFO or image.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub target_or_hash: Option<String>,
    /// The release that owns the path; absent for a global entry.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub release_id: Option<i64>,
}

/// One override rule.
/// @openapi
#[derive(Clone, Debug, PartialEq, Serialize)]
pub struct OverrideView {
    /// Release path or glob the rule applies to.
    pub key: String,
    /// The rule fields (`ref`, `kind`, `season`, `offset`, `files`,
    /// `sidecars`, `ignore`, `prefer`, `keep`).
    pub payload: Json,
    /// When the rule was last written.
    #[serde(with = "time::serde::rfc3339")]
    pub updated_at: OffsetDateTime,
}

/// One release with its files, match, owned paths and effective override.
/// @openapi
#[derive(Clone, Debug, PartialEq, Serialize)]
pub struct ReleaseDetail {
    /// The release row.
    pub release: ReleaseSummary,
    /// Every scanned file.
    pub files: Vec<FileView>,
    /// Every output path the release owns.
    pub manifest: Vec<ManifestView>,
    /// The rule that applies to this release path, when there is one.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub overrides: Option<OverrideView>,
}

/// The review queue.
/// @openapi
#[derive(Clone, Debug, PartialEq, Serialize)]
pub struct ReviewView {
    /// One item per release in the review state, ordered by path.
    pub items: Vec<ReviewItemView>,
}

/// One release waiting for a person.
/// @openapi
#[derive(Clone, Debug, PartialEq, Serialize)]
pub struct ReviewItemView {
    /// The release needing a decision.
    pub release: ReleaseSummary,
    /// The matcher's suggestion, when its search found a candidate.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub suggestion: Option<MatchView>,
    /// The override rule that applies to this release path, when there is one.
    ///
    /// The card merges it into every write, because the override route
    /// replaces the whole payload.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub overrides: Option<OverrideView>,
}

/// Accept a candidate or pin the release to a provider reference.
///
/// The body names either a `candidate` index from the stored list, or a `ref`.
/// The reference's own kind is used unless `kind` says otherwise; the season
/// and offset override the automatic resolution for this release.
/// @openapi
#[derive(Clone, Debug, Deserialize)]
pub struct MatchRequest {
    /// Index into `match.candidates` the release should link to.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub candidate: Option<usize>,
    /// `anilist:<id>`, `tmdb-tv:<id>` or `tmdb-movie:<id>`.
    #[serde(rename = "ref", skip_serializing_if = "Option::is_none")]
    pub reference: Option<String>,
    /// `anime`, `movie` or `show`; must agree with the reference.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub kind: Option<String>,
    /// Library season to force.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub season: Option<i32>,
    /// Added to every parsed episode number.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub offset: Option<i32>,
}

/// The typed override payload the web UI writes.
///
/// Every field is optional; see `OverridePayload` for the rules. `ignore` and
/// `keep` cannot both be set.
/// @openapi
#[derive(Clone, Debug, Deserialize, Serialize)]
pub struct OverrideRequest {
    /// The provider entry to link to.
    #[serde(rename = "ref", skip_serializing_if = "Option::is_none")]
    pub reference: Option<String>,
    /// The media kind, when it must be forced.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub kind: Option<String>,
    /// The library season.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub season: Option<i32>,
    /// Added to every parsed episode number.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub offset: Option<i32>,
    /// Per-file episode keys, by path relative to the source root.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub files: Option<std::collections::BTreeMap<String, String>>,
    /// Sidecar-to-video moves, by path relative to the source root.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub sidecars: Option<std::collections::BTreeMap<String, String>>,
    /// Do not link the release.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub ignore: Option<bool>,
    /// Link this release instead of the duplicate winner.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub prefer: Option<bool>,
    /// Never offer the folder for cleanup.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub keep: Option<bool>,
}

/// The release ids to clear and match again.
/// @openapi
#[derive(Clone, Debug, Deserialize, Serialize)]
pub struct RematchRequest {
    /// Store ids of the releases; an unknown id refuses the whole request.
    pub ids: Vec<i64>,
}

/// Whether the override rule for one release's path was removed.
/// @openapi
#[derive(Clone, Debug, PartialEq, Serialize)]
pub struct OverrideClearedView {
    /// False when the release's path had no rule to remove.
    pub removed: bool,
}

/// What one release's pipeline pass did.
/// @openapi
#[derive(Clone, Debug, PartialEq, Serialize)]
pub struct ReleaseRunView {
    /// Store id.
    pub release_id: i64,
    /// Pipeline state after the pass.
    pub state: String,
    /// How many file rows the scan stored.
    pub files: usize,
    /// How many main videos the release holds.
    pub videos: usize,
}

/// A release the rescan could not process.
/// @openapi
#[derive(Clone, Debug, PartialEq, Serialize)]
pub struct RunFailureView {
    /// The release path.
    pub rel_path: String,
    /// The stage error.
    pub reason: String,
}

/// The result of an explicit rescan.
/// @openapi
#[derive(Clone, Debug, PartialEq, Serialize)]
pub struct RescanResponse {
    /// Releases whose pass completed.
    pub releases: Vec<ReleaseRunView>,
    /// Releases that failed, with their reason.
    pub failures: Vec<RunFailureView>,
    /// What the reconcile after the pass wrote.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub sync: Option<super::plan::SyncView>,
}
