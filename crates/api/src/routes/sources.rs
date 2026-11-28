//! `/api/sources`: the configured roots the Releases page filters by.

use axum::extract::State;
use axum::routing::get;
use axum::{Json, Router};

use crate::error::ApiError;
use crate::state::ApiState;
use crate::views;
use crate::wire::SourceRootView;

/// Mount the source-root route.
pub fn router() -> Router<ApiState> {
    Router::new().route("/sources", get(list_sources))
}

/// Every configured source root, ordered by path.
///
/// The rows are the ones the scan stage registers at startup, so a release's
/// `root_id` resolves here.
/// @route GET /api/sources
/// @tag Releases
/// @scope http
/// @return 200: Vec<$SourceRootView> "Source roots, ordered by path"
async fn list_sources(
    State(state): State<ApiState>,
) -> Result<Json<Vec<SourceRootView>>, ApiError> {
    let roots = state.store.sources.list().await?;
    Ok(Json(roots.iter().map(views::source_root).collect()))
}
