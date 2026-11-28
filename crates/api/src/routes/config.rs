//! `/api/config`: the read-only configuration the Settings page shows.

use axum::extract::State;
use axum::routing::get;
use axum::{Json, Router};

use crate::error::ApiError;
use crate::state::ApiState;
use crate::wire::ConfigView;

/// Mount the config route.
pub fn router() -> Router<ApiState> {
    Router::new().route("/config", get(config))
}

/// The merged configuration with every secret and proxy credential hidden.
///
/// The view is built by the binary, which owns the typed config; the API only
/// serves the already-redacted value. Secrets are not part of the
/// configuration struct at all.
/// @route GET /api/config
/// @tag Settings
/// @scope http
/// @return 200: serde_json::Value "The redacted configuration"
async fn config(State(state): State<ApiState>) -> Result<Json<ConfigView>, ApiError> {
    Ok(Json(ConfigView(state.config.clone())))
}
