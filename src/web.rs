//! The web bundle: embedded `web/dist` in release, the Vite dev server in
//! debug.
//!
//! The router is merged last, after the API and the OpenAPI document, so every
//! `/api/*` path keeps its handler and an unknown one stays a 404 JSON
//! problem instead of the SPA's HTML.

/// The production bundle. The web build writes `web/dist`; a checkout without
/// a build serves the committed placeholder page.
#[derive(Clone, Copy, rust_embed::Embed)]
#[folder = "web/dist/"]
pub struct WebDist;

/// The SPA router.
///
/// Release serves the embedded bundle with the `index.html` fallback (200).
/// Debug proxies the Vite dev server from `WEB_DEV_URL` (default
/// `http://127.0.0.1:5173`), so hot reload works while the Rust server runs.
pub fn spa_router() -> axum::Router {
    axum_vite_spa_bundle::spa_router(axum_vite_spa_bundle::SpaConfig::new(
        WebDist,
        "WEB_DEV_URL",
        "http://127.0.0.1:5173",
        ["/api/"],
    ))
}
