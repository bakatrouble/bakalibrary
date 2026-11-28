//! One activity entry (`event`).

use serde::{Deserialize, Serialize};
use serde_json::Value as Json;
use time::OffsetDateTime;

/// One event: what happened, when, to which release.
///
/// The table backs the Activity page and is pruned to a bounded period. The
/// `kind` vocabulary belongs to the engine, so it is stored verbatim rather
/// than as a store enum; the payload carries the details the page shows.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct EventRecord {
    /// Store-assigned row id; ordering is by this id.
    pub id: i64,
    /// When the event happened.
    pub at: OffsetDateTime,
    /// Engine event kind (`release.matched`, `sync.done`, `watch.overflow`).
    pub kind: String,
    /// The release the event is about, when there is one.
    pub release_id: Option<i64>,
    /// Event details as the engine wrote them.
    pub payload: Json,
}
