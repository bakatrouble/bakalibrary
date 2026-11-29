//! `/api/releases`: the list, one release, its match, its overrides and a
//! rescan.

pub(crate) mod parse;

use std::collections::BTreeMap;

use axum::extract::{Path, Query, State};
use axum::http::HeaderMap;
use axum::routing::{get, post};
use axum::{Json, Router};
use bakalibrary_engine::PinFields;
use bakalibrary_schema::ProviderRef;
use bakalibrary_store::records::{MatchRecord, ReleaseRecord};
use serde::Deserialize;

use crate::error::ApiError;
use crate::state::ApiState;
use crate::views;
use crate::wire::{
    MatchRequest, MatchView, OverrideClearedView, OverrideRequest, OverrideView, ReleaseDetail,
    ReleaseRunView, ReleaseSummary, RematchRequest, RescanResponse, RunFailureView,
};

use parse::{candidate_pick, override_payload, parse_media_kind, parse_state};

/// The Releases list filter.
/// @openapi
#[derive(Clone, Debug, Default, Deserialize)]
pub struct ReleasesQuery {
    /// Pipeline state: pending, matched, review, ignored or empty.
    state: Option<String>,
    /// Source root id.
    root_id: Option<i64>,
    /// Media kind of the match: anime, movie or show.
    kind: Option<String>,
    /// Case-insensitive release path substring.
    q: Option<String>,
}

/// Mount the release routes.
pub fn router() -> Router<ApiState> {
    Router::new()
        .route("/releases", get(list))
        .route("/releases/{id}", get(detail))
        .route("/releases/{id}/match", post(accept_match))
        .route(
            "/releases/{id}/overrides",
            get(read_override)
                .put(write_override)
                .delete(clear_override),
        )
        .route("/releases/{id}/rescan", post(rescan))
        .route("/releases/rematch", post(rematch))
}

/// List releases, ordered by path.
///
/// The filters combine. `kind` and a text query read the match row, so a
/// release without a match never answers a kind filter.
/// @route GET /api/releases
/// @tag Releases
/// @scope http
/// @return 200: Vec<$ReleaseSummary> "Releases, ordered by path"
/// @return 400: $ProblemBody application/problem+json "An unknown state or kind"
async fn list(
    State(state): State<ApiState>,
    Query(query): Query<ReleasesQuery>,
) -> Result<Json<Vec<ReleaseSummary>>, ApiError> {
    let wanted_state = query.state.as_deref().map(parse_state).transpose()?;
    let wanted_kind = query.kind.as_deref().map(parse_media_kind).transpose()?;
    let needle = query.q.as_deref().map(str::to_lowercase);
    let matches: BTreeMap<i64, MatchRecord> = state
        .store
        .matches
        .list_all()
        .await?
        .into_iter()
        .map(|record| (record.release_id, record))
        .collect();
    let releases = state.store.releases.list_all().await?;
    let items = releases
        .into_iter()
        .filter(|release| wanted_state.is_none_or(|state| release.state == state))
        .filter(|release| query.root_id.is_none_or(|root| release.root_id == root))
        .filter(|release| {
            needle
                .as_deref()
                .is_none_or(|needle| release.rel_path.to_lowercase().contains(needle))
        })
        .filter(|release| {
            wanted_kind.is_none_or(|kind| {
                matches
                    .get(&release.id)
                    .is_some_and(|record| record.kind == kind)
            })
        })
        .map(|release| views::release(&release, matches.get(&release.id).map(views::matched)))
        .collect();
    Ok(Json(items))
}

/// One release with its files, match, owned paths and effective override.
/// @route GET /api/releases/{id}
/// @tag Releases
/// @scope http
/// @return 200: $ReleaseDetail "The release"
/// @return 404: $ProblemBody application/problem+json "No release has that id"
async fn detail(
    State(state): State<ApiState>,
    Path(id): Path<i64>,
) -> Result<Json<ReleaseDetail>, ApiError> {
    Ok(Json(load_detail(&state, id).await?))
}

/// Accept a reviewed candidate, or pin the release to a provider reference.
///
/// The body carries either `candidate` (an index into the release's stored
/// candidate list) or `ref`. The resulting override rule is keyed by the
/// release path, so every release at that path moves to `matched`. The
/// caller's forward-auth name is recorded in the activity log.
/// @route POST /api/releases/{id}/match
/// @tag Releases
/// @scope http
/// @body $MatchRequest "A candidate index or a provider reference"
/// @return 200: $ReleaseDetail "The release after the decision"
/// @return 400: $ProblemBody application/problem+json "Neither a candidate nor a reference, or a malformed value"
/// @return 404: $ProblemBody application/problem+json "No release has that id, or the candidate index is out of range"
async fn accept_match(
    State(state): State<ApiState>,
    Path(id): Path<i64>,
    headers: HeaderMap,
    Json(body): Json<MatchRequest>,
) -> Result<Json<ReleaseDetail>, ApiError> {
    let release = state
        .store
        .releases
        .get(id)
        .await?
        .ok_or_else(|| ApiError::NotFound(format!("release {id} is not in the store")))?;
    let (reference, kind, season, offset) = match (body.candidate, body.reference.as_deref()) {
        (Some(index), None) => candidate_pick(&state, &release, index, &body).await?,
        (None, Some(reference)) => {
            let reference: ProviderRef = reference
                .parse::<ProviderRef>()
                .map_err(|error| ApiError::BadRequest(error.to_string()))?;
            let kind = body
                .kind
                .as_deref()
                .map(parse_media_kind)
                .transpose()?
                .unwrap_or_else(|| reference.kind());
            (reference, kind, body.season, body.offset)
        }
        _ => {
            return Err(ApiError::BadRequest(
                "send exactly one of `candidate` or `ref`".to_owned(),
            ));
        }
    };
    let actor = state.actor(&headers);
    state
        .engine
        .pin_release(
            id,
            reference,
            PinFields {
                kind: Some(kind),
                season,
                offset,
            },
            actor.as_deref(),
            time::OffsetDateTime::now_utc(),
        )
        .await?;
    Ok(Json(load_detail(&state, id).await?))
}

/// The effective override rule of one release.
/// @route GET /api/releases/{id}/overrides
/// @tag Releases
/// @scope http
/// @return 200: $OverrideView "The rule that applies to this release path"
/// @return 404: $ProblemBody application/problem+json "No release has that id or no rule applies"
async fn read_override(
    State(state): State<ApiState>,
    Path(id): Path<i64>,
) -> Result<Json<OverrideView>, ApiError> {
    let release = load_release(&state, id).await?;
    let rule = state
        .store
        .overrides
        .resolve(&release.rel_path)
        .await?
        .ok_or_else(|| {
            ApiError::NotFound(format!("no override applies to {:?}", release.rel_path))
        })?;
    Ok(Json(views::overridden(&rule)))
}

/// Write the override rule for one release's path.
///
/// A rule with a reference marks the release matched; `ignore` marks it
/// ignored; any other rule puts it back in `pending` so the next pass
/// recomputes, unless its only change is `prefer` or `keep`: those steer the
/// duplicate ranking and the cleanup list and leave the release state alone.
/// The caller's forward-auth name is recorded in the activity log.
/// @route PUT /api/releases/{id}/overrides
/// @tag Releases
/// @scope http
/// @body $OverrideRequest "The rule fields to store"
/// @return 200: $OverrideView "The stored rule"
/// @return 400: $ProblemBody application/problem+json "A field cannot be parsed, or the rule sets nothing"
/// @return 404: $ProblemBody application/problem+json "No release has that id"
async fn write_override(
    State(state): State<ApiState>,
    Path(id): Path<i64>,
    headers: HeaderMap,
    Json(body): Json<OverrideRequest>,
) -> Result<Json<OverrideView>, ApiError> {
    let payload = override_payload(body)?;
    let actor = state.actor(&headers);
    let stored = state
        .engine
        .write_override(
            id,
            payload,
            actor.as_deref(),
            time::OffsetDateTime::now_utc(),
        )
        .await?;
    Ok(Json(views::overridden(&stored)))
}

/// Remove the override rule for one release's path, if any.
///
/// Every stored rule must set at least one field, so clearing a rule down to
/// nothing (the Problems page's repeated switch-in lifts a `prefer` that was
/// the rule's only field) removes the row instead of writing it back empty.
/// Removing a rule that only steered `prefer` or `keep` leaves the targets'
/// states alone; removing anything else puts them back in `pending`, the
/// same as writing a non-reference rule does.
/// @route DELETE /api/releases/{id}/overrides
/// @tag Releases
/// @scope http
/// @return 200: $OverrideClearedView "Whether a rule was removed"
/// @return 404: $ProblemBody application/problem+json "No release has that id"
async fn clear_override(
    State(state): State<ApiState>,
    Path(id): Path<i64>,
    headers: HeaderMap,
) -> Result<Json<OverrideClearedView>, ApiError> {
    let actor = state.actor(&headers);
    let removed = state
        .engine
        .clear_override(id, actor.as_deref(), time::OffsetDateTime::now_utc())
        .await?;
    Ok(Json(OverrideClearedView { removed }))
}

/// Rescan one release now, then reconcile the library.
///
/// The pass runs the same stages the watcher feeds. Its own queue entry is
/// not consumed, so a pending filesystem event still fires later.
/// @route POST /api/releases/{id}/rescan
/// @tag Releases
/// @scope http
/// @return 200: $RescanResponse "What the pass did"
/// @return 404: $ProblemBody application/problem+json "No release has that id"
async fn rescan(
    State(state): State<ApiState>,
    Path(id): Path<i64>,
    headers: HeaderMap,
) -> Result<Json<RescanResponse>, ApiError> {
    let actor = state.actor(&headers);
    let report = state
        .engine
        .rescan_by_id(id, actor.as_deref(), time::OffsetDateTime::now_utc())
        .await?;
    Ok(Json(run_view(&report)))
}

/// Clear the stored match of each named release and match it again.
///
/// A pinned override still wins on this pass. An unknown id refuses the whole
/// request and changes nothing.
/// @route POST /api/releases/rematch
/// @tag Releases
/// @scope http
/// @body $RematchRequest "The release ids to match again"
/// @return 200: $RescanResponse "What the pass did"
/// @return 404: $ProblemBody application/problem+json "A release id is unknown"
async fn rematch(
    State(state): State<ApiState>,
    headers: HeaderMap,
    Json(body): Json<RematchRequest>,
) -> Result<Json<RescanResponse>, ApiError> {
    let actor = state.actor(&headers);
    let report = state
        .engine
        .rematch_releases(&body.ids, actor.as_deref(), time::OffsetDateTime::now_utc())
        .await?;
    Ok(Json(run_view(&report)))
}

/// The wire view of one pipeline run.
fn run_view(report: &bakalibrary_engine::RunReport) -> RescanResponse {
    RescanResponse {
        releases: report
            .releases
            .iter()
            .map(|release| ReleaseRunView {
                release_id: release.release_id,
                state: views::state_name(release.state).to_owned(),
                files: release.files,
                videos: release.videos,
            })
            .collect(),
        failures: report
            .failures
            .iter()
            .map(|failure| RunFailureView {
                rel_path: failure.key.rel_path.clone(),
                reason: failure.reason.clone(),
            })
            .collect(),
        sync: report.sync.as_ref().map(crate::routes::plan::sync_view),
    }
}

/// Load one release or fail with 404.
async fn load_release(state: &ApiState, id: i64) -> Result<ReleaseRecord, ApiError> {
    state
        .store
        .releases
        .get(id)
        .await?
        .ok_or_else(|| ApiError::NotFound(format!("release {id} is not in the store")))
}

/// The full detail of one release.
pub(crate) async fn load_detail(state: &ApiState, id: i64) -> Result<ReleaseDetail, ApiError> {
    let release = load_release(state, id).await?;
    let matched: Option<MatchView> = state
        .store
        .matches
        .get(id)
        .await?
        .as_ref()
        .map(views::matched);
    let files = state.store.files.list(id).await?;
    let manifest = state.store.manifest.list_for_release(id).await?;
    let overrides = state
        .store
        .overrides
        .resolve(&release.rel_path)
        .await?
        .as_ref()
        .map(views::overridden);
    Ok(ReleaseDetail {
        release: views::release(&release, matched),
        files: files.iter().map(views::file).collect(),
        manifest: manifest.iter().map(views::manifest).collect(),
        overrides,
    })
}
