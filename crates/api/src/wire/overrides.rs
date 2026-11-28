//! The override rules the Settings page exports and imports.
//!
//! The shape is the stored one: a key (a release path or a glob) and the rule
//! fields. An import merges by key, so a rule replaces the stored rule with
//! the same key and every other stored rule stays.

use serde::{Deserialize, Serialize};
use serde_json::Value as Json;

/// One override rule as the Settings page reads and writes it.
/// @openapi
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct OverrideRule {
    /// Release path or glob the rule applies to.
    pub key: String,
    /// The rule fields (`ref`, `kind`, `season`, `offset`, `files`, `sidecars`,
    /// `ignore`, `prefer`, `keep`).
    pub payload: Json,
}

/// The rules a person imports.
/// @openapi
#[derive(Clone, Debug, PartialEq, Deserialize)]
pub struct OverrideImport {
    /// Every rule to store; a key must appear once.
    pub rules: Vec<OverrideRule>,
}

/// What one import wrote.
/// @openapi
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize)]
pub struct OverrideImportView {
    /// How many rules the request carried.
    pub imported: usize,
}
