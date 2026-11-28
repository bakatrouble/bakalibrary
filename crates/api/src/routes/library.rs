//! `/api/library`: the output tree as Jellyfin sees it.

use axum::extract::State;
use axum::routing::get;
use axum::{Json, Router};

use crate::error::ApiError;
use crate::state::ApiState;
use crate::views;
use crate::wire::{LibraryEntryView, LibraryReleaseView, LibraryView};

/// Mount the library route.
pub fn router() -> Router<ApiState> {
    Router::new().route("/library", get(library))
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
