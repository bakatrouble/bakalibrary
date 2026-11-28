//! HTTP routes, one module per page or action group.

pub mod activity;
pub mod cleanup;
pub mod config;
pub mod events;
pub mod images;
pub mod library;
pub mod overrides;
pub mod plan;
pub mod problems;
pub mod releases;
pub mod review;
pub mod search;
pub mod sources;
pub mod stats;

use axum::Router;

use crate::error;
use crate::state::ApiState;

/// The `/api` router with its own 404 fallback.
pub fn router(state: ApiState) -> Router {
    Router::new()
        .merge(activity::router())
        .merge(cleanup::router())
        .merge(config::router())
        .merge(events::router())
        .merge(images::router())
        .merge(library::router())
        .merge(overrides::router())
        .merge(plan::router())
        .merge(problems::router())
        .merge(releases::router())
        .merge(review::router())
        .merge(search::router())
        .merge(sources::router())
        .merge(stats::router())
        .fallback(error::not_found)
        .with_state(state)
}
