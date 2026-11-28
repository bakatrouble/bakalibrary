//! `/api/review`: the queue of releases that need a person.

use axum::extract::State;
use axum::routing::get;
use axum::{Json, Router};

use crate::error::ApiError;
use crate::state::ApiState;
use crate::views;
use crate::wire::{ReviewItemView, ReviewView};

/// Mount the review route.
pub fn router() -> Router<ApiState> {
    Router::new().route("/review", get(queue))
}

/// Every release in the review state, with its suggestion and effective rule.
///
/// A release whose search found nothing has no suggestion; a person may still
/// pin a reference by hand. The effective override travels with the item
/// because a write replaces the whole rule, and the card must carry the file
/// and sidecar maps it did not touch.
/// @route GET /api/review
/// @tag Review
/// @scope http
/// @return 200: $ReviewView "The review queue, ordered by path"
async fn queue(State(state): State<ApiState>) -> Result<Json<ReviewView>, ApiError> {
    let queued = state.store.matches.review_queue().await?;
    let mut items = Vec::with_capacity(queued.len());
    for item in queued {
        let overrides = state
            .store
            .overrides
            .resolve(&item.release.rel_path)
            .await?
            .as_ref()
            .map(views::overridden);
        items.push(ReviewItemView {
            release: views::release(&item.release, item.suggestion.as_ref().map(views::matched)),
            suggestion: item.suggestion.as_ref().map(views::matched),
            overrides,
        });
    }
    Ok(Json(ReviewView { items }))
}
