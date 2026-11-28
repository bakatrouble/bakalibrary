//! `/api/problems`: orphan sidecars, duplicates, conflicts and failures.

use std::collections::BTreeMap;

use axum::extract::State;
use axum::routing::get;
use axum::{Json, Router};
use bakalibrary_schema::FileRole;

use crate::error::ApiError;
use crate::state::ApiState;
use crate::views;
use crate::wire::{ConflictView, OrphanView, ProblemsView, SkippedView};

/// How many failure events the Problems page shows.
const FAILED_LIMIT: usize = 50;

/// Mount the problems route.
pub fn router() -> Router<ApiState> {
    Router::new().route("/problems", get(problems))
}

/// Everything that needs a person's attention.
///
/// Duplicates, skipped releases and conflicts come from the same linking
/// pass the plan uses; the orphan sidecars come from the stored file rows.
/// @route GET /api/problems
/// @tag Problems
/// @scope http
/// @return 200: $ProblemsView "Orphans, duplicates, conflicts, skipped releases and provider failures"
/// @return 500: $ProblemBody application/problem+json "The linking stage or a store read failed"
async fn problems(State(state): State<ApiState>) -> Result<Json<ProblemsView>, ApiError> {
    let releases: BTreeMap<i64, String> = state
        .store
        .releases
        .list_all()
        .await?
        .into_iter()
        .map(|release| (release.id, release.rel_path))
        .collect();
    let files = state.store.files.list_all().await?;
    let orphans = files
        .iter()
        .filter(|file| is_sidecar(file.role) && file.video_id.is_none())
        .filter_map(|file| {
            releases.get(&file.release_id).map(|release| OrphanView {
                release_id: file.release_id,
                release: release.clone(),
                file: views::file(file),
            })
        })
        .collect();

    let preview = state.engine.preview().await?;
    let duplicates = preview
        .linked
        .duplicates
        .problems()
        .map(|(slot, duplicate)| {
            let winner = preview
                .linked
                .duplicates
                .choices
                .iter()
                .find(|choice| choice.slot == *slot)
                .map_or_default(|choice| choice.winner.release.clone());
            views::duplicate(slot, &winner, duplicate)
        })
        .collect();
    let conflicts = preview
        .plan
        .conflicts()
        .iter()
        .map(|conflict| ConflictView {
            path: conflict.path.clone(),
            reason: conflict.reason.to_string(),
        })
        .collect();
    let skipped = preview
        .linked
        .skipped
        .iter()
        .map(|skipped| SkippedView {
            release_id: skipped.release_id,
            rel_path: skipped.rel_path.clone(),
            reason: skipped.reason.clone(),
        })
        .collect();
    let failed_events = state
        .store
        .events
        .recent(500)
        .await?
        .into_iter()
        .filter(|event| event.kind == "release.failed")
        .take(FAILED_LIMIT)
        .map(|event| views::event(&event))
        .collect();
    Ok(Json(ProblemsView {
        orphans,
        duplicates,
        conflicts,
        skipped,
        failed_events,
    }))
}

/// Whether a role is a sidecar that needs a video.
const fn is_sidecar(role: FileRole) -> bool {
    matches!(role, FileRole::Subtitle | FileRole::Audio | FileRole::Font)
}
