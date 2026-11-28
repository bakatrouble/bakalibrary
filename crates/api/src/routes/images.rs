//! `/api/images`: the poster proxy the browser uses instead of a provider.
//!
//! The API accepts only an allowlisted provider image URL, downloads it
//! through [`ImageFetch`] (the binary's shared client, so proxies apply) and
//! caches the bytes under the state folder. A second request for the same URL
//! is answered from the cache; the browser never talks to AniList or TMDB.

use axum::Router;
use axum::body::Body;
use axum::extract::{Query, State};
use axum::http::{StatusCode, header};
use axum::response::{IntoResponse, Response};
use axum::routing::get;
use serde::Deserialize;

use crate::error::ApiError;
use crate::images;
use crate::state::ApiState;

/// How long a browser may keep a proxied image.
const CACHE_CONTROL: &str = "public, max-age=86400";

/// The proxy query.
/// @openapi
#[derive(Clone, Debug, Deserialize)]
struct ImageQuery {
    /// The provider image URL, percent-encoded; https on s4.anilist.co or
    /// image.tmdb.org.
    url: String,
}

/// Mount the image proxy.
pub fn router() -> Router<ApiState> {
    Router::new().route("/images", get(image))
}

/// Fetch one allowlisted provider image.
///
/// The URL must be `https` on `s4.anilist.co` or `image.tmdb.org`. The bytes
/// are cached by URL hash, so the provider is asked once per image.
/// @route GET /api/images
/// @tag Images
/// @scope http
/// @return 200: String image/jpeg "The image bytes"
/// @return 400: $ProblemBody application/problem+json "The URL is not an allowlisted provider image"
/// @return 502: $ProblemBody application/problem+json "The provider request failed"
async fn image(
    State(state): State<ApiState>,
    Query(query): Query<ImageQuery>,
) -> Result<Response, ApiError> {
    let url = url::Url::parse(query.url.trim())
        .map_err(|error| ApiError::BadRequest(format!("invalid image URL: {error}")))?;
    if !images::allowed(&url) {
        return Err(ApiError::BadRequest(
            "only https images on s4.anilist.co and image.tmdb.org are proxied".to_owned(),
        ));
    }
    let key = blake3::hash(url.as_str().as_bytes()).to_hex().to_string();
    let cache_path = state.image_cache.join(&key);
    if let Ok(bytes) = std::fs::read(&cache_path) {
        let content_type = images::sniff(&bytes);
        return Ok(serve(bytes, content_type));
    }
    let fetched = state
        .image_fetch
        .fetch(url.as_str())
        .await
        .map_err(ApiError::Upstream)?;
    if fetched.bytes.is_empty() {
        return Err(ApiError::Upstream("the provider sent no image".to_owned()));
    }
    cache(&state, &cache_path, &fetched.bytes);
    let content_type = fetched
        .content_type
        .as_deref()
        .filter(|value| value.starts_with("image/"))
        .unwrap_or_else(|| images::sniff(&fetched.bytes));
    Ok(serve(fetched.bytes, content_type))
}

/// Build the image response.
fn serve(bytes: Vec<u8>, content_type: &str) -> Response {
    (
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
                header::HeaderValue::from_static(CACHE_CONTROL),
            ),
        ],
        Body::from(bytes),
    )
        .into_response()
}

/// Write the cache file; a failure only costs a refetch next time.
fn cache(state: &ApiState, path: &std::path::Path, bytes: &[u8]) {
    if let Err(error) = write_cache(&state.image_cache, path, bytes) {
        tracing::warn!(%error, "cannot cache the image");
    }
}

fn write_cache(dir: &std::path::Path, path: &std::path::Path, bytes: &[u8]) -> std::io::Result<()> {
    std::fs::create_dir_all(dir)?;
    std::fs::write(path, bytes)
}
