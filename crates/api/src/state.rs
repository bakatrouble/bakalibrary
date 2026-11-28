//! The state every route reads: the engine, the store and the proxy seams.

use std::path::PathBuf;
use std::sync::Arc;

use axum::http::{HeaderMap, HeaderName};
use bakalibrary_engine::Engine;
use bakalibrary_store::Store;
use serde_json::Value as Json;
use time::OffsetDateTime;

use crate::images::ImageFetch;

/// The longest actor name the activity log keeps.
///
/// A proxy sends a user name; the cap keeps a hostile header from filling the
/// event table.
pub const ACTOR_MAX_CHARS: usize = 128;

/// The header a reverse proxy passes the authenticated user name in.
pub const DEFAULT_ACTOR_HEADER: &str = "x-auth-request-user";

/// Everything a handler reads.
#[derive(Clone)]
pub struct ApiState {
    /// The engine the routes call; no route runs a pipeline stage itself.
    pub engine: Arc<Engine>,
    /// The store, for the read-only views the engine does not expose.
    pub store: Store,
    /// Absolute output root, for the library view.
    pub output: PathBuf,
    /// The redacted configuration the Settings page shows.
    pub config: Json,
    /// Header that carries the forward-auth user name.
    pub actor_header: HeaderName,
    /// Folder under the state directory the image proxy caches in.
    pub image_cache: PathBuf,
    /// The outbound seam the image proxy downloads through.
    pub image_fetch: Arc<dyn ImageFetch>,
    /// When the process started, for an uptime line on the Dashboard.
    pub started_at: OffsetDateTime,
}

impl ApiState {
    /// Build the state.
    #[allow(
        clippy::too_many_arguments,
        reason = "one constructor for the fixed state fields; a builder would not make the wiring clearer"
    )]
    #[must_use]
    pub fn new(
        engine: Arc<Engine>,
        store: Store,
        output: PathBuf,
        config: Json,
        actor_header: HeaderName,
        image_cache: PathBuf,
        image_fetch: Arc<dyn ImageFetch>,
        started_at: OffsetDateTime,
    ) -> Self {
        Self {
            engine,
            store,
            output,
            config,
            actor_header,
            image_cache,
            image_fetch,
            started_at,
        }
    }

    /// The forward-auth user name, when the proxy passed one.
    ///
    /// The value is trimmed and capped. It is only recorded in the activity
    /// log; nothing authorizes on it (PLAN section 9, decision 9).
    #[must_use]
    pub fn actor(&self, headers: &HeaderMap) -> Option<String> {
        let value = headers.get(&self.actor_header)?;
        let text = value.to_str().ok()?.trim();
        if text.is_empty() {
            return None;
        }
        Some(text.chars().take(ACTOR_MAX_CHARS).collect())
    }
}

/// Parse the configured actor header name.
///
/// # Errors
///
/// The value is not a valid HTTP header name.
pub fn parse_actor_header(value: &str) -> Result<HeaderName, String> {
    HeaderName::from_bytes(value.trim().as_bytes())
        .map_err(|error| format!("{value:?} is not a header name: {error}"))
}
