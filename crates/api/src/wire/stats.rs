//! The Dashboard counts.

use serde::Serialize;
use time::OffsetDateTime;

use super::events::EventView;

/// How many releases are in one pipeline state.
/// @openapi
#[derive(Clone, Debug, PartialEq, Eq, Serialize)]
pub struct StateCount {
    /// `pending`, `matched`, `review`, `ignored` or `empty`.
    pub state: String,
    /// How many releases have it.
    pub count: u64,
}

/// One provider's rate-limit budget.
/// @openapi
#[derive(Clone, Debug, PartialEq, Eq, Serialize)]
pub struct BudgetView {
    /// `anilist` or `tmdb`.
    pub provider: String,
    /// Requests allowed per minute, when the provider is paced.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub limit_per_minute: Option<u32>,
}

/// The Dashboard's one call.
/// @openapi
#[derive(Clone, Debug, PartialEq, Serialize)]
pub struct StatsView {
    /// Releases per state, every state present.
    pub states: Vec<StateCount>,
    /// Every release in the store.
    pub releases: u64,
    /// Every stored file row.
    pub files: u64,
    /// How many releases the watcher has queued.
    pub queue_depth: usize,
    /// The newest scan time, when anything was scanned.
    #[serde(skip_serializing_if = "Option::is_none")]
    #[serde(with = "time::serde::rfc3339::option")]
    pub last_scan_at: Option<OffsetDateTime>,
    /// The database answered a trivial query.
    pub store_healthy: bool,
    /// Provider rate-limit budgets.
    pub budgets: Vec<BudgetView>,
    /// The newest events, for the Dashboard's activity strip.
    pub recent_events: Vec<EventView>,
    /// The newest `watch.rescan` event, when one happened.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub last_rescan: Option<EventView>,
    /// The newest `sync.applied` event, when one happened.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub last_sync: Option<EventView>,
}
