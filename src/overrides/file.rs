//! `bakalibrary overrides export|import`: the TOML copy of every rule.
//!
//! The file is an array of `[[override]]` tables. The key, the provider ref,
//! the kind and the numbers are plain values; per-file episode keys are their
//! `s01e03` text form, which is what a person reads and edits:
//!
//! ```toml
//! [[override]]
//! key = "Anime/Frieren"
//! ref = "anilist:154587"
//! kind = "anime"
//! season = 1
//!
//! [override.files]
//! "Anime/Frieren/Frieren - 01.mkv" = "s01e01"
//! ```
//!
//! Import merges: a rule in the file replaces the stored rule with the same
//! key, and stored rules the file omits stay. Every rule is validated before
//! the first write, and the write is one transaction.

use std::collections::{BTreeMap, BTreeSet};
use std::path::Path;

use bakalibrary_schema::{EpisodeKey, MediaKind, ProviderRef};
use bakalibrary_store::Store;
use bakalibrary_store::records::{OverridePayload, OverrideRecord};
use serde::{Deserialize, Serialize};
use time::OffsetDateTime;

use super::OverridesError;

/// First line of an exported file; the importer ignores it as a comment.
const HEADER: &str = "# bakalibrary overrides. Import with `bakalibrary overrides import <file>`.";

/// The whole file.
#[derive(Debug, Deserialize, Serialize)]
#[serde(deny_unknown_fields)]
struct OverridesFile {
    #[serde(default, rename = "override")]
    rules: Vec<RuleFile>,
}

/// One rule as the file writes it.
#[derive(Debug, Deserialize, Serialize)]
#[serde(deny_unknown_fields)]
struct RuleFile {
    key: String,
    #[serde(default, rename = "ref", skip_serializing_if = "Option::is_none")]
    reference: Option<ProviderRef>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    kind: Option<MediaKind>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    season: Option<i32>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    offset: Option<i32>,
    #[serde(default, skip_serializing_if = "BTreeMap::is_empty")]
    files: BTreeMap<String, String>,
    #[serde(default, skip_serializing_if = "BTreeMap::is_empty")]
    sidecars: BTreeMap<String, String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    ignore: Option<bool>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    prefer: Option<bool>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    keep: Option<bool>,
}

impl RuleFile {
    fn from_record(record: &OverrideRecord) -> Result<Self, OverridesError> {
        let payload = record
            .decoded_payload()
            .map_err(|source| OverridesError::Decode {
                key: record.key.clone(),
                source,
            })?;
        Ok(Self {
            key: record.key.clone(),
            reference: payload.reference,
            kind: payload.kind,
            season: payload.season,
            offset: payload.offset,
            files: payload
                .files
                .into_iter()
                .map(|(path, key)| (path, key.to_string()))
                .collect(),
            sidecars: payload.sidecars,
            ignore: payload.ignore.then_some(true),
            prefer: payload.prefer.then_some(true),
            keep: payload.keep.then_some(true),
        })
    }

    fn into_payload(self) -> Result<(String, OverridePayload), OverridesError> {
        let Self {
            key,
            reference,
            kind,
            season,
            offset,
            files,
            sidecars,
            ignore,
            prefer,
            keep,
        } = self;
        let mut decoded_files = BTreeMap::new();
        for (path, text) in files {
            let episode: EpisodeKey = text.parse().map_err(|source| OverridesError::Invalid {
                key: key.clone(),
                reason: format!("file {path:?}: {source}"),
            })?;
            decoded_files.insert(path, episode);
        }
        let payload = OverridePayload {
            reference,
            kind,
            season,
            offset,
            files: decoded_files,
            sidecars,
            ignore: ignore.unwrap_or(false),
            prefer: prefer.unwrap_or(false),
            keep: keep.unwrap_or(false),
        };
        payload
            .validate()
            .map_err(|reason| OverridesError::Invalid {
                key: key.clone(),
                reason,
            })?;
        Ok((key, payload))
    }
}

/// Write every stored rule to `path`, ordered by key.
///
/// # Errors
///
/// A store failure, a stored rule that does not decode, a serialization
/// failure, or a file that cannot be written.
pub async fn export(store: &Store, path: &Path) -> Result<usize, OverridesError> {
    let records = store.overrides.list().await?;
    let mut rules = Vec::with_capacity(records.len());
    for record in &records {
        rules.push(RuleFile::from_record(record)?);
    }
    let file = OverridesFile { rules };
    let body = toml::to_string_pretty(&file)?;
    let text = format!("{HEADER}\n\n{body}");
    std::fs::write(path, text).map_err(|source| OverridesError::Write {
        path: path.to_path_buf(),
        source,
    })?;
    Ok(records.len())
}

/// Read the rules in `path` and upsert them, merging with the stored rules.
///
/// Returns how many rules the file held. The file must not name one key
/// twice, and every rule is validated before the write starts.
///
/// # Errors
///
/// A file that cannot be read or parsed, a duplicate key, an invalid rule, or
/// a store failure.
pub async fn import(
    store: &Store,
    path: &Path,
    updated_at: OffsetDateTime,
) -> Result<usize, OverridesError> {
    let text = std::fs::read_to_string(path).map_err(|source| OverridesError::Read {
        path: path.to_path_buf(),
        source,
    })?;
    let file: OverridesFile = toml::from_str(&text).map_err(|source| OverridesError::Toml {
        path: path.to_path_buf(),
        source,
    })?;
    let mut seen = BTreeSet::new();
    let mut rules = Vec::with_capacity(file.rules.len());
    for rule in file.rules {
        let key = rule.key.clone();
        if !seen.insert(key.clone()) {
            return Err(OverridesError::DuplicateKey(key));
        }
        rules.push(rule.into_payload()?);
    }
    let count = store.overrides.put_many(&rules, updated_at).await?;
    Ok(count)
}
