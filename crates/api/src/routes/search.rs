//! `/api/search/{provider}`: a manual provider search for the review cards.

use axum::extract::{Path, Query, State};
use axum::routing::get;
use axum::{Json, Router};
use bakalibrary_engine::CatalogError;
use bakalibrary_schema::MediaKind;

use crate::error::ApiError;
use crate::state::ApiState;
use crate::views;
use crate::wire::{SearchHitView, SearchQuery, SearchView};

/// Mount the search route.
pub fn router() -> Router<ApiState> {
    Router::new().route("/search/{provider}", get(search))
}

/// Search one provider by title.
///
/// The request goes through the provider client, so its disk cache, rate
/// limit and metadata cache apply. `tmdb-movie` and `tmdb-tv` choose the TMDB
/// endpoint; `anilist` searches anime.
/// @route GET /api/search/{provider}
/// @tag Search
/// @scope http
/// @query-param q: String "Title to search for"
/// @query-param year: i32 optional "Release year, for the TMDB endpoints"
/// @return 200: $SearchView "The provider hits"
/// @return 400: $ProblemBody application/problem+json "An empty query or an unknown provider"
/// @return 502: $ProblemBody application/problem+json "The provider request failed or the provider is not configured"
async fn search(
    State(state): State<ApiState>,
    Path(provider): Path<String>,
    Query(query): Query<SearchQuery>,
) -> Result<Json<SearchView>, ApiError> {
    let query_text = query.q.trim();
    if query_text.is_empty() {
        return Err(ApiError::BadRequest("the query is empty".to_owned()));
    }
    let hits = match provider.as_str() {
        "anilist" => state
            .engine
            .catalog()
            .search_anilist(query_text)
            .await
            .map_err(|error| upstream(&error))?,
        "tmdb-movie" => state
            .engine
            .catalog()
            .search_tmdb(MediaKind::Movie, query_text, query.year)
            .await
            .map_err(|error| upstream(&error))?,
        "tmdb-tv" => state
            .engine
            .catalog()
            .search_tmdb(MediaKind::Show, query_text, query.year)
            .await
            .map_err(|error| upstream(&error))?,
        other => {
            return Err(ApiError::BadRequest(format!(
                "unknown provider {other:?}; want anilist, tmdb-movie or tmdb-tv"
            )));
        }
    };
    Ok(Json(SearchView {
        provider,
        query: query_text.to_owned(),
        hits: hits
            .iter()
            .map(views::search_hit)
            .collect::<Vec<SearchHitView>>(),
    }))
}

/// A provider failure is an upstream failure, not a server bug.
fn upstream(error: &CatalogError) -> ApiError {
    ApiError::Upstream(error.to_string())
}
