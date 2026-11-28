//! `/api/stats`: the Dashboard's counts, queue depth and recent activity.

use axum::extract::State;
use axum::routing::get;
use axum::{Json, Router};
use bakalibrary_store::records::ReleaseState;

use crate::error::ApiError;
use crate::state::ApiState;
use crate::views;
use crate::wire::{BudgetView, EventView, StateCount, StatsView};

/// How many events the Dashboard strip shows.
const RECENT_LIMIT: u64 = 10;

/// How far back the rescan and sync lookups scan.
const LOOKBACK: u64 = 500;

/// Mount the stats route.
pub fn router() -> Router<ApiState> {
    Router::new().route("/stats", get(stats))
}

/// The Dashboard's one call: state counts, queue depth, budgets, activity.
/// @route GET /api/stats
/// @tag Dashboard
/// @scope http
/// @return 200: $StatsView "Counts and the newest activity"
/// @return 500: $ProblemBody application/problem+json "A store read failed"
async fn stats(State(state): State<ApiState>) -> Result<Json<StatsView>, ApiError> {
    let releases = state.store.releases.list_all().await?;
    let files = state.store.files.list_all().await?;
    let states = [
        ReleaseState::Pending,
        ReleaseState::Matched,
        ReleaseState::Review,
        ReleaseState::Ignored,
        ReleaseState::Empty,
    ]
    .into_iter()
    .map(|wanted| StateCount {
        state: views::state_name(wanted).to_owned(),
        count: u64::try_from(
            releases
                .iter()
                .filter(|release| release.state == wanted)
                .count(),
        )
        .unwrap_or(u64::MAX),
    })
    .collect();
    let last_scan_at = releases.iter().map(|release| release.last_scan_at).max();
    let budgets = state
        .engine
        .catalog()
        .budgets()
        .await
        .into_iter()
        .map(|budget| BudgetView {
            provider: budget.provider,
            limit_per_minute: budget.limit_per_minute,
        })
        .collect();
    let recent: Vec<EventView> = state
        .store
        .events
        .recent(LOOKBACK)
        .await?
        .iter()
        .map(views::event)
        .collect();
    let recent_events = recent
        .iter()
        .take(usize::try_from(RECENT_LIMIT).unwrap_or(10))
        .cloned()
        .collect();
    let last_rescan = recent
        .iter()
        .find(|event| event.kind == "watch.rescan")
        .cloned();
    let last_sync = recent
        .iter()
        .find(|event| event.kind == "sync.applied")
        .cloned();
    Ok(Json(StatsView {
        states,
        releases: u64::try_from(releases.len()).unwrap_or(u64::MAX),
        files: u64::try_from(files.len()).unwrap_or(u64::MAX),
        queue_depth: state.engine.queue().len(),
        last_scan_at,
        store_healthy: state.store.is_healthy().await,
        budgets,
        recent_events,
        last_rescan,
        last_sync,
    }))
}
