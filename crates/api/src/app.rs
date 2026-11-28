//! Mount the API under `/api`.
//!
//! The binary merges this router with the OpenAPI document and the web bundle;
//! unknown `/api/*` paths stay 404, so the SPA fallback never answers an API
//! request with HTML.

use axum::Router;

use crate::routes;
use crate::state::ApiState;

/// The API surface: one nest and its 404 fallback.
pub fn router(state: ApiState) -> Router {
    Router::new().nest("/api", routes::router(state))
}
