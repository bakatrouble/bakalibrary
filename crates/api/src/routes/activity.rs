//! `/api/activity`: the stored history behind the Activity page.

use axum::extract::{Query, State};
use axum::routing::get;
use axum::{Json, Router};

use crate::error::ApiError;
use crate::state::ApiState;
use crate::views;
use crate::wire::{ActivityQuery, EventView};

/// The default page size.
const DEFAULT_LIMIT: u64 = 50;

/// The largest page a client can ask for.
const MAX_LIMIT: u64 = 500;

/// Mount the activity route.
pub fn router() -> Router<ApiState> {
    Router::new().route("/activity", get(activity))
}

/// The stored activity, newest first.
///
/// This is the history the SSE stream cannot give a page that just loaded; a
/// live stream starts at the moment it subscribes.
/// @route GET /api/activity
/// @tag Activity
/// @scope http
/// @query-param limit: i64 optional "Page size, 50 by default and 500 at most"
/// @query-param release_id: i64 optional "Only events of one release"
/// @query-param kind: String optional "Comma-separated kinds to keep"
/// @query-param before: i64 optional "Only events with an id below this one"
/// @return 200: Vec<$EventView> "Events, newest first"
async fn activity(
    State(state): State<ApiState>,
    Query(query): Query<ActivityQuery>,
) -> Result<Json<Vec<EventView>>, ApiError> {
    let limit = query.limit.unwrap_or(DEFAULT_LIMIT).clamp(1, MAX_LIMIT);
    let kinds: Vec<&str> = match query.kind.as_deref() {
        Some(kinds) => kinds
            .split(',')
            .map(str::trim)
            .filter(|kind| !kind.is_empty())
            .collect(),
        None => Vec::new(),
    };
    let events = state
        .store
        .events
        .filtered(limit, query.release_id, &kinds, query.before)
        .await?
        .iter()
        .map(views::event)
        .collect();
    Ok(Json(events))
}
