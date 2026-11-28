//! `/api/cleanup` and `/api/trash`: video-less folders and the trash.

use axum::extract::{Path, State};
use axum::http::HeaderMap;
use axum::routing::{delete, get, post};
use axum::{Json, Router};
use bakalibrary_store::records::state::TrashState;

use crate::error::ApiError;
use crate::state::ApiState;
use crate::views;
use crate::wire::{CleanupView, TrashItemView, TrashRefusalView, TrashRequest, TrashView};

/// Mount the cleanup routes.
pub fn router() -> Router<ApiState> {
    Router::new()
        .route("/cleanup", get(cleanup))
        .route("/cleanup/trash", post(trash))
        .route("/trash", get(list_trash))
        .route("/trash/{id}/restore", post(restore))
        .route("/trash/{id}", delete(purge))
}

/// The video-less folders and loose sidecars, with their fingerprints.
///
/// The list is built from a fresh scan of every source root. It is shown even
/// when cleanup is disabled; `enabled` says whether the actions are allowed.
/// @route GET /api/cleanup
/// @tag Cleanup
/// @scope http
/// @return 200: $CleanupView "The rows, their reasons and their fingerprints"
/// @return 500: $ProblemBody application/problem+json "A source root could not be read, or a store read failed"
async fn cleanup(State(state): State<ApiState>) -> Result<Json<CleanupView>, ApiError> {
    let list = state
        .engine
        .cleanup(time::OffsetDateTime::now_utc())
        .await?;
    let min_age_hours = u64::try_from(list.min_age.whole_hours()).unwrap_or(0);
    Ok(Json(CleanupView {
        enabled: list.enabled,
        min_age_hours,
        rows: list.rows.iter().map(views::cleanup_row).collect(),
    }))
}

/// Move the selected paths into the trash.
///
/// Every path is re-scanned and compared with the fingerprint from the list;
/// a path that changed, gained a video or stopped being a direct child of its
/// root is refused with its reason and the others still move. The caller's
/// forward-auth name is recorded in the activity log.
/// @route POST /api/cleanup/trash
/// @tag Cleanup
/// @scope http
/// @body $TrashRequest "The selected paths and the fingerprints the list showed"
/// @return 200: $TrashView "The trashed rows and the refused paths"
/// @return 400: $ProblemBody application/problem+json "Cleanup is not enabled"
/// @return 500: $ProblemBody application/problem+json "A store read or write failed; a failed record write puts the folder back"
async fn trash(
    State(state): State<ApiState>,
    headers: HeaderMap,
    Json(body): Json<TrashRequest>,
) -> Result<Json<TrashView>, ApiError> {
    let requests: Vec<bakalibrary_engine::TrashRequest> = body
        .items
        .into_iter()
        .map(|item| bakalibrary_engine::TrashRequest {
            root_id: item.root_id,
            rel_path: item.rel_path,
            fingerprint: item.fingerprint,
        })
        .collect();
    let actor = state.actor(&headers);
    let outcome = state
        .engine
        .trash(&requests, actor.as_deref(), time::OffsetDateTime::now_utc())
        .await?;
    Ok(Json(TrashView {
        items: outcome.trashed.iter().map(views::trash_item).collect(),
        refused: outcome
            .refused
            .iter()
            .map(|refusal| TrashRefusalView {
                root_id: refusal.root_id,
                rel_path: refusal.rel_path.clone(),
                reason: refusal.reason.clone(),
            })
            .collect(),
    }))
}

/// The paths currently in the trash, oldest first.
/// @route GET /api/trash
/// @tag Cleanup
/// @scope http
/// @return 200: Vec<$TrashItemView> "Trashed rows with their purge dates"
/// @return 500: $ProblemBody application/problem+json "A store read failed"
async fn list_trash(State(state): State<ApiState>) -> Result<Json<Vec<TrashItemView>>, ApiError> {
    let items = state.store.trash.list(TrashState::Trashed).await?;
    Ok(Json(items.iter().map(views::trash_item).collect()))
}

/// Move one trashed path back to its original place.
///
/// A path that now exists again refuses the restore instead of overwriting it.
/// @route POST /api/trash/{id}/restore
/// @tag Cleanup
/// @scope http
/// @return 200: $TrashItemView "The row after the restore"
/// @return 400: $ProblemBody application/problem+json "Cleanup is off, the row is not trashed, or its original path is occupied"
/// @return 404: $ProblemBody application/problem+json "No trash row has that id"
async fn restore(
    State(state): State<ApiState>,
    Path(id): Path<i64>,
    headers: HeaderMap,
) -> Result<Json<TrashItemView>, ApiError> {
    let actor = state.actor(&headers);
    let item = state
        .engine
        .restore_trash(id, actor.as_deref(), time::OffsetDateTime::now_utc())
        .await?;
    Ok(Json(views::trash_item(&item)))
}

/// Delete one trashed path for good, before its purge date.
/// @route DELETE /api/trash/{id}
/// @tag Cleanup
/// @scope http
/// @return 200: $TrashItemView "The row after the removal"
/// @return 400: $ProblemBody application/problem+json "Cleanup is off, or the row is not trashed"
/// @return 404: $ProblemBody application/problem+json "No trash row has that id"
async fn purge(
    State(state): State<ApiState>,
    Path(id): Path<i64>,
    headers: HeaderMap,
) -> Result<Json<TrashItemView>, ApiError> {
    let actor = state.actor(&headers);
    let item = state
        .engine
        .purge_trash_item(id, actor.as_deref(), time::OffsetDateTime::now_utc())
        .await?;
    Ok(Json(views::trash_item(&item)))
}
