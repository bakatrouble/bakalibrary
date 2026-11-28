//! The committed HTTP OpenAPI document.
//!
//! `build.rs` regenerates `src/docs/openapi.yaml` from the annotations in this
//! tree and `crates/api/src`; the binary embeds the committed file with
//! `include_str!`, so the served document is exactly what was reviewed. The
//! web client is generated from the same file.

use axum::Router;
use axum::http::{HeaderValue, header};
use axum::response::{IntoResponse, Response};
use axum::routing::get;

/// Root of the HTTP document.
///
/// oas-forge reads this block as the document root. The API has no login of
/// its own: the reverse proxy's forward auth guards it, and the user header it
/// passes is only recorded in the activity log.
/// @openapi
/// @scope http
/// openapi: 3.1.0
/// info:
///   title: bakalibrary
///   version: "{{CARGO_PKG_VERSION}}"
///   description: >-
///     Build a Jellyfin library from torrent folders. Every route lives under
///     `/api`; the reverse proxy's forward auth is the only authentication.
// Anchor for the generator only; never called from Rust code.
#[allow(dead_code, reason = "anchors the OpenAPI doc comments; never called")]
fn http_api_root() {}

/// The generated document, embedded at compile time.
const OPENAPI_YAML: &str = include_str!("docs/openapi.yaml");

/// The committed document.
#[must_use]
pub const fn document() -> &'static str {
    OPENAPI_YAML
}

async fn openapi_yaml() -> Response {
    (
        [(
            header::CONTENT_TYPE,
            HeaderValue::from_static("application/yaml"),
        )],
        OPENAPI_YAML,
    )
        .into_response()
}

/// Serve `GET /api/openapi.yaml`.
pub fn router() -> Router {
    Router::new().route("/api/openapi.yaml", get(openapi_yaml))
}
