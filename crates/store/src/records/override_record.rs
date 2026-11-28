//! A user override (`override`).

use std::collections::BTreeMap;

use bakalibrary_schema::{EpisodeKey, MediaKind, ProviderRef};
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
    /// Rule fields; see [`OverridePayload`].
    pub payload: Json,
    /// When the rule was last written.
    pub updated_at: OffsetDateTime,
}

impl OverrideRecord {
    /// The payload as the typed shape.
    ///
    /// Rows written through `OverrideRepo` decode cleanly; this is fallible
    /// so a row written by an older or newer build reports the mismatch
    /// instead of panicking.
    ///
    /// # Errors
    ///
    /// The stored JSON does not match [`OverridePayload`].
    pub fn decoded_payload(&self) -> Result<OverridePayload, serde_json::Error> {
        OverridePayload::from_json(&self.payload)
    }
}

/// The fields of one override.
///
/// Every field is optional: a rule that only says `ignore = true` keeps the
/// other stages out of the way, while one that only sets a `ref` pins the
/// match and leaves the season and episode offset to the automatic stages.
/// `ignore` and `keep` cannot both be set, and a rule must set at least one
/// field.
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct OverridePayload {
    /// The provider entry the release must link to (`anilist:12345`).
    #[serde(default, rename = "ref", skip_serializing_if = "Option::is_none")]
    pub reference: Option<ProviderRef>,
    /// The media kind to use instead of the parser's hint.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub kind: Option<MediaKind>,
    /// The library season for the whole release.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub season: Option<i32>,
    /// Added to every parsed episode number of the release.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub offset: Option<i32>,
    /// Episode keys for individual files, by path relative to the source
    /// root.
    #[serde(default, skip_serializing_if = "BTreeMap::is_empty")]
    pub files: BTreeMap<String, EpisodeKey>,
    /// A sidecar moved to another video, by paths relative to the source
    /// root: sidecar first, target video second.
    #[serde(default, skip_serializing_if = "BTreeMap::is_empty")]
    pub sidecars: BTreeMap<String, String>,
    /// Do not link the release at all (`release.state = ignored`).
    #[serde(default, skip_serializing_if = "is_false")]
    pub ignore: bool,
    /// Link this release instead of the one the duplicate ranking picks
    /// (PLAN decision 3). It only matters when another release claims the
    /// same episode or film.
    #[serde(default, skip_serializing_if = "is_false")]
    pub prefer: bool,
    /// Never offer the folder for cleanup (PLAN section 5.11).
    #[serde(default, skip_serializing_if = "is_false")]
    pub keep: bool,
}

impl OverridePayload {
    /// Decode a stored payload.
    ///
    /// # Errors
    ///
    /// The JSON does not match [`OverridePayload`]; unknown fields are
    /// rejected so a typo in an imported file is reported rather than
    /// dropped.
    pub fn from_json(value: &Json) -> Result<Self, serde_json::Error> {
        serde_json::from_value(value.clone())
    }

    /// Encode the payload for storage.
    ///
    /// # Errors
    ///
    /// The value cannot be written as JSON (it never carries a non-finite
    /// number or a map with a non-string key).
    pub fn to_json(&self) -> Result<Json, serde_json::Error> {
        serde_json::to_value(self)
    }

    /// True when no field is set, which makes the rule do nothing.
    #[must_use]
    pub fn is_empty(&self) -> bool {
        self.reference.is_none()
            && self.kind.is_none()
            && self.season.is_none()
            && self.offset.is_none()
            && self.files.is_empty()
            && self.sidecars.is_empty()
            && !self.ignore
            && !self.prefer
            && !self.keep
    }

    /// Check that the fields make sense together.
    ///
    /// # Errors
    ///
    /// The payload sets no field, both `ignore` and `keep` (or `ignore` and
    /// `prefer`), a negative season, a `kind` that disagrees with its `ref`,
    /// or a blank file or sidecar path.
    pub fn validate(&self) -> Result<(), String> {
        if self.is_empty() {
            return Err("the payload sets no field".to_owned());
        }
        if self.ignore && self.keep {
            return Err("ignore and keep cannot both be set".to_owned());
        }
        if self.ignore && self.prefer {
            return Err("ignore and prefer cannot both be set".to_owned());
        }
        if self.season.is_some_and(|season| season < 0) {
            return Err("season must not be negative".to_owned());
        }
        if let (Some(reference), Some(kind)) = (self.reference, self.kind)
            && reference.kind() != kind
        {
            return Err("kind disagrees with the provider ref".to_owned());
        }
        if self.files.keys().any(|path| path.trim().is_empty()) {
            return Err("a file key has an empty path".to_owned());
        }
        if self
            .sidecars
            .iter()
            .any(|(sidecar, video)| sidecar.trim().is_empty() || video.trim().is_empty())
        {
            return Err("a sidecar move has an empty path".to_owned());
        }
        Ok(())
    }
}

#[allow(
    clippy::trivially_copy_pass_by_ref,
    reason = "serde's skip_serializing_if calls this with the field by reference"
)]
fn is_false(value: &bool) -> bool {
    !*value
}
