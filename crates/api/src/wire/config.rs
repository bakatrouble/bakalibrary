//! The Settings page's read-only configuration view.

use serde::Serialize;

/// The read-only configuration the Settings page shows.
///
/// The object shape follows the config struct; proxy URLs keep their scheme
/// and host but lose credentials, and the two secrets are never part of it.
/// @openapi
#[derive(Clone, Debug, PartialEq, Serialize)]
#[serde(transparent)]
pub struct ConfigView(pub serde_json::Value);
