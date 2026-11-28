//! `/api/plan` and `/api/apply`: the reconcile preview and its execution.

use axum::extract::State;
use axum::http::HeaderMap;
use axum::routing::{get, post};
use axum::{Json, Router};
use bakalibrary_engine::SyncReport;
use bakalibrary_sync::Action;

use crate::error::ApiError;
use crate::state::ApiState;
use crate::wire::{
    ApplyResponse, ConflictView, OperationView, PlanSummary, PlanView, SkippedView, SyncView,
};

/// Mount the plan and apply routes.
pub fn router() -> Router<ApiState> {
    Router::new()
        .route("/plan", get(preview))
        .route("/apply", post(apply))
}

/// Build the plan for the whole library without writing anything.
///
/// Artwork is downloaded to hash it, because the hash decides between
/// "unchanged" and "retarget"; the output root is not touched.
/// @route GET /api/plan
/// @tag Output
/// @scope http
/// @return 200: $PlanView "Every operation and conflict"
/// @return 500: $ProblemBody application/problem+json "The linking stage or the disk read failed"
async fn preview(State(state): State<ApiState>) -> Result<Json<PlanView>, ApiError> {
    let preview = state.engine.preview().await?;
    let plan = &preview.plan;
    Ok(Json(PlanView {
        operations: plan
            .operations()
            .iter()
            .map(|operation| OperationView {
                action: operation.action.as_str().to_owned(),
                path: operation.path.clone(),
                kind: crate::views::manifest_kind_name(operation.kind).to_owned(),
                owner: operation.owner,
                target_or_hash: operation.target_or_hash.clone(),
            })
            .collect(),
        conflicts: plan
            .conflicts()
            .iter()
            .map(|conflict| ConflictView {
                path: conflict.path.clone(),
                reason: conflict.reason.to_string(),
            })
            .collect(),
        summary: PlanSummary {
            releases: preview.linked.releases.len(),
            create: plan.count(Action::Create),
            retarget: plan.count(Action::Retarget),
            remove: plan.count(Action::Remove),
            conflicts: plan.conflicts().len(),
            skipped: preview.linked.skipped.len(),
            duplicates: preview.linked.duplicate_count,
            fonts_linked: preview.linked.fonts_linked,
            fonts_skipped: preview.linked.fonts_skipped,
            font_issues: preview.linked.font_issues,
            fonts_bytes: preview.linked.fonts_bytes,
        },
        skipped: preview
            .linked
            .skipped
            .iter()
            .map(|skipped| SkippedView {
                release_id: skipped.release_id,
                rel_path: skipped.rel_path.clone(),
                reason: skipped.reason.clone(),
            })
            .collect(),
    }))
}

/// Relink the library and apply the resulting operations.
///
/// The releases are not rescanned: the stored matches and metadata decide the
/// tree. The caller's forward-auth name is recorded in the activity log.
/// @route POST /api/apply
/// @tag Output
/// @scope http
/// @return 200: $ApplyResponse "What the reconcile wrote"
/// @return 500: $ProblemBody application/problem+json "The linking stage, the artwork download or a write failed"
async fn apply(
    State(state): State<ApiState>,
    headers: HeaderMap,
) -> Result<Json<ApplyResponse>, ApiError> {
    let actor = state.actor(&headers);
    let report = state
        .engine
        .apply_now(actor.as_deref(), time::OffsetDateTime::now_utc())
        .await?;
    Ok(Json(ApplyResponse {
        sync: sync_view(&report),
        skipped: report
            .skipped
            .iter()
            .map(|skipped| SkippedView {
                release_id: skipped.release_id,
                rel_path: skipped.rel_path.clone(),
                reason: skipped.reason.clone(),
            })
            .collect(),
    }))
}

/// Map a reconcile report to the wire shape.
#[must_use]
pub(crate) fn sync_view(report: &SyncReport) -> SyncView {
    SyncView {
        written: report.written,
        removed: report.removed,
        conflicts: report.conflicts,
        planned: report.planned,
        duplicates: report.duplicates,
    }
}
