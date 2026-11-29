//! Activity events and the filters the Activity page uses.

use serde::{Deserialize, Serialize};
use serde_json::Value as Json;
use time::OffsetDateTime;

/// One activity event.
/// @openapi
#[derive(Clone, Debug, PartialEq, Serialize)]
pub struct EventView {
    /// Store row id; the SSE `id` and the ordering key.
    pub id: i64,
    /// When it happened.
    #[serde(with = "time::serde::rfc3339")]
    pub at: OffsetDateTime,
    /// Dotted kind (`release.matched`, `sync.applied`, ...).
    pub kind: String,
    /// The release it is about, when there is one.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub release_id: Option<i64>,
    /// The details the Activity page shows; a person action carries `actor`.
    pub payload: Json,
}

/// The Activity page's filter.
/// @openapi
#[derive(Clone, Debug, Default, Deserialize)]
pub struct ActivityQuery {
    /// How many events to return, newest first; 50 by default, 500 at most.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub limit: Option<u64>,
    /// Only events of one release.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub release_id: Option<i64>,
    /// Only events of these kinds, comma separated.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub kind: Option<String>,
    /// Only events with an id below this one: the cursor of the next page.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub before: Option<i64>,
}
