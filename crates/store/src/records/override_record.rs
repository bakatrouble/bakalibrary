//! A user override (`override`).

use serde::{Deserialize, Serialize};
use serde_json::Value as Json;
use time::OffsetDateTime;

/// One override rule, keyed by a release path or a glob.
///
/// The payload is the override's fields (`ref`, `kind`, `season`, `offset`,
/// file keys, sidecar moves, `ignore`, `keep`). Keeping it as JSON lets the
/// web UI edit a rule without a schema migration for every new field; the
/// engine is the one that interprets it.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct OverrideRecord {
    /// Store-assigned row id.
    pub id: i64,
    /// Release path or glob the rule applies to.
    pub key: String,
    /// Rule fields; see the override payload in PLAN §5.3.
    pub payload: Json,
    /// When the rule was last written.
    pub updated_at: OffsetDateTime,
}
