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

/// Every release in the review state, with its suggestion.
///
/// A release whose search found nothing has no suggestion; a person may still
/// pin a reference by hand.
/// @route GET /api/review
/// @tag Review
/// @scope http
/// @return 200: $ReviewView "The review queue, ordered by path"
async fn queue(State(state): State<ApiState>) -> Result<Json<ReviewView>, ApiError> {
    let items = state.store.matches.review_queue().await?;
    Ok(Json(ReviewView {
        items: items
            .iter()
            .map(|item| ReviewItemView {
                release: views::release(
                    &item.release,
                    item.suggestion.as_ref().map(views::matched),
                ),
                suggestion: item.suggestion.as_ref().map(views::matched),
            })
            .collect(),
    }))
}
