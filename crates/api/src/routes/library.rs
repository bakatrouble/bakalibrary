//! `/api/library`: the output tree as Jellyfin sees it.

use std::path::{Component, Path};

use axum::body::Body;
use axum::extract::{Query, State};
use axum::http::{StatusCode, header};
use axum::response::{IntoResponse, Response};
use axum::routing::get;
use axum::{Json, Router};
use bakalibrary_store::records::ManifestEntryKind;
use serde::Deserialize;

use crate::error::ApiError;
use crate::images;
use crate::state::ApiState;
use crate::views;
use crate::wire::{LibraryEntryView, LibraryReleaseView, LibraryView};

/// Mount the library routes.
pub fn router() -> Router<ApiState> {
    Router::new()
        .route("/library", get(library))
        .route("/library/image", get(library_image))
}

/// The query naming one image of the library.
#[derive(Clone, Debug, Deserialize)]
struct ImageQuery {
    /// The manifest path of an image entry, relative to the output root.
    path: String,
}

/// Every owned output path, with the release that contributes it.
///
/// The paths are relative to the output root and start with one of the four
/// library folders, so a client can group the tree from the strings alone.
/// The compare tree comes from the manifest: what the sync stage actually
/// wrote, not what the matcher would like to write.
/// @route GET /api/library
/// @tag Library
/// @scope http
/// @return 200: $LibraryView "The manifest tree and the releases it names"
async fn library(State(state): State<ApiState>) -> Result<Json<LibraryView>, ApiError> {
    let entries = state.store.manifest.list().await?;
    let releases = state.store.releases.list_all().await?;
    Ok(Json(LibraryView {
        output: state.output.display().to_string(),
        entries: entries
            .iter()
            .map(|entry| LibraryEntryView {
                path: entry.path.clone(),
                kind: views::manifest_kind_name(entry.entry_kind).to_owned(),
                target_or_hash: entry.target_or_hash.clone(),
                release_id: entry.release_id,
            })
            .collect(),
        releases: releases
            .iter()
            .map(|release| LibraryReleaseView {
                id: release.id,
                rel_path: release.rel_path.clone(),
                state: views::state_name(release.state).to_owned(),
            })
            .collect(),
    }))
}

/// One image the output tree holds, read from the output root.
///
/// Only a path the manifest lists as an image is read, and the path must be a
/// plain relative path, so the query cannot reach any other file.
/// @route GET /api/library/image
/// @tag Library
/// @scope http
/// @return 200: String image/jpeg "The image bytes"
/// @return 400: $ProblemBody application/problem+json "The path is not a plain relative path"
/// @return 404: $ProblemBody application/problem+json "The path is not an image in the library"
async fn library_image(
    State(state): State<ApiState>,
    Query(query): Query<ImageQuery>,
) -> Result<Response, ApiError> {
    let relative = Path::new(&query.path);
    if relative.as_os_str().is_empty()
        || !relative
            .components()
            .all(|component| matches!(component, Component::Normal(_)))
    {
        return Err(ApiError::BadRequest(
            "the image path must be a plain relative path".to_owned(),
        ));
    }
    let entries = state.store.manifest.list().await?;
    let known = entries
        .iter()
        .any(|entry| entry.path == query.path && entry.entry_kind == ManifestEntryKind::Image);
    if !known {
        return Err(ApiError::NotFound(format!(
            "{} is not an image in the library",
            query.path
        )));
    }
    let bytes = tokio::fs::read(state.output.join(relative))
        .await
        .map_err(|error| ApiError::NotFound(format!("{} cannot be read: {error}", query.path)))?;
    let content_type = images::sniff(&bytes);
    Ok((
        StatusCode::OK,
        [
            (
                header::CONTENT_TYPE,
                header::HeaderValue::from_str(content_type).unwrap_or_else(|_| {
                    header::HeaderValue::from_static("application/octet-stream")
                }),
            ),
            (
                header::CACHE_CONTROL,
                header::HeaderValue::from_static("private, max-age=3600"),
            ),
        ],
        Body::from(bytes),
    )
        .into_response())
}
