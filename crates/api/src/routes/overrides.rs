//! `/api/overrides`: the whole rule set, for the Settings page's export and
//! import.
//!
//! A rule's key is a release path or a glob, and its payload is the same text
//! shape the per-release routes take: `files` maps a path to `s01e02`, not to
//! the stored `{"season": 1, "episode": 2}` object. Export converts the stored
//! shape, so a downloaded file imports back unchanged.

use std::collections::BTreeSet;

use axum::extract::State;
use axum::http::HeaderMap;
use axum::routing::get;
use axum::{Json, Router};
use bakalibrary_schema::EpisodeKey;
use serde_json::{Map as JsonMap, Value};

use crate::error::ApiError;
use crate::routes::releases::parse::override_payload;
use crate::state::ApiState;
use crate::wire::{OverrideImport, OverrideImportView, OverrideRequest, OverrideRule};

/// Mount the overrides routes.
pub fn router() -> Router<ApiState> {
    Router::new().route("/overrides", get(export_overrides).put(import_overrides))
}

/// Every stored override rule, ordered by key.
///
/// This is the export the Settings page downloads. The file is portable to
/// another instance: it carries only the key and the rule fields, not row ids
/// or timestamps.
/// @route GET /api/overrides
/// @tag Settings
/// @scope http
/// @return 200: Vec<$OverrideRule> "Every stored rule, ordered by key"
async fn export_overrides(
    State(state): State<ApiState>,
) -> Result<Json<Vec<OverrideRule>>, ApiError> {
    let rules = state
        .store
        .overrides
        .list()
        .await?
        .into_iter()
        .map(|record| OverrideRule {
            key: record.key,
            payload: request_payload(&record.payload),
        })
        .collect();
    Ok(Json(rules))
}

/// Merge the rules of an import into the stored set.
///
/// A rule replaces the stored rule with the same key; rules the request omits
/// stay. Every rule is validated before the first write, and a key may appear
/// once. Release states are not changed here: the rules apply on the next
/// pipeline pass, which is what the `overrides import` command promises too.
/// The caller's forward-auth name is recorded in the activity log.
/// @route PUT /api/overrides
/// @tag Settings
/// @scope http
/// @body $OverrideImport "The rules to store, one per key"
/// @return 200: $OverrideImportView "How many rules the import wrote"
/// @return 400: $ProblemBody application/problem+json "A rule does not decode, sets nothing, or names a key twice"
async fn import_overrides(
    State(state): State<ApiState>,
    headers: HeaderMap,
    Json(body): Json<OverrideImport>,
) -> Result<Json<OverrideImportView>, ApiError> {
    let mut seen = BTreeSet::new();
    let mut rules = Vec::with_capacity(body.rules.len());
    for rule in body.rules {
        if !seen.insert(rule.key.clone()) {
            return Err(ApiError::BadRequest(format!(
                "the import names the override key {:?} more than once",
                rule.key
            )));
        }
        let request: OverrideRequest = serde_json::from_value(rule.payload).map_err(|error| {
            ApiError::BadRequest(format!("override {:?} does not decode: {error}", rule.key))
        })?;
        rules.push((rule.key, override_payload(request)?));
    }
    let actor = state.actor(&headers);
    let imported = state
        .engine
        .import_overrides(rules, actor.as_deref(), time::OffsetDateTime::now_utc())
        .await?;
    Ok(Json(OverrideImportView { imported }))
}

/// One stored payload as the request shape the routes take.
fn request_payload(payload: &Value) -> Value {
    let Value::Object(fields) = payload else {
        return payload.clone();
    };
    let mut fields = fields.clone();
    if let Some(Value::Object(files)) = fields.get("files") {
        let converted: JsonMap<String, Value> = files
            .iter()
            .map(|(path, value)| (path.clone(), Value::String(episode_text(value))))
            .collect();
        fields.insert("files".to_owned(), Value::Object(converted));
    }
    Value::Object(fields)
}

/// An episode key in its `s01e02` text form, whatever shape the row holds.
fn episode_text(value: &Value) -> String {
    if let Some(text) = value.as_str() {
        return text.to_owned();
    }
    serde_json::from_value::<EpisodeKey>(value.clone())
        .map_or_else(|_| value.to_string(), |key| key.to_string())
}
