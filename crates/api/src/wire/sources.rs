//! The configured source roots, for the Releases page filter.

use serde::Serialize;

/// One source root as the Releases page shows it.
/// @openapi
#[derive(Clone, Debug, PartialEq, Eq, Serialize)]
pub struct SourceRootView {
    /// Store id a release's `root_id` names.
    pub id: i64,
    /// Absolute path of the root, as configured.
    pub path: String,
    /// The configured kind hint, `anime` or `auto`.
    pub kind_hint: String,
}
