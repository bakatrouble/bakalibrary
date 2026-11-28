//! A configured source root (`source_root`).

use serde::{Deserialize, Serialize};

/// One source root: the folder whose top-level entries are releases.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct SourceRootRecord {
    /// Store-assigned row id.
    pub id: i64,
    /// Absolute path of the root, as configured.
    pub path: String,
    /// The config kind hint, `anime` or `auto`, stored verbatim.
    pub kind_hint: String,
}
