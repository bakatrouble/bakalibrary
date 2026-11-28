//! The environment layer: `BAKALIBRARY_*` names mapped to config keys.
//!
//! Only the names in [`KEYS`] are read; any other variable of the process is
//! ignored, so a stray `BAKALIBRARY_TMDB_TOKEN` (a secret, loaded by
//! [`Secrets`](crate::config::Secrets)) never becomes a config key. The
//! mapping is explicit because the documented names (`BAKALIBRARY_HTTP_PROXY`,
//! `BAKALIBRARY_HTTP_TMDB_PROXY`) do not follow one prefix rule.
//!
//! Lists are comma-separated. Numbers must parse; a bad value is reported
//! with the variable name, not the key, so the operator knows which layer to
//! fix.

use figment::value::{Dict, Map, Value};

use crate::config::ConfigError;

/// Type an environment value is parsed as before figment sees it.
#[derive(Debug, Clone, Copy)]
enum Kind {
    /// String; serde parses paths and socket addresses from it.
    Str,
    /// Unsigned integer.
    U64,
    /// Floating-point number.
    F64,
    /// `true`/`false`, plus `1`/`0`, `yes`/`no`, `on`/`off`.
    Bool,
    /// Comma-separated list of strings.
    List,
}

/// Every environment name this service reads, with its dotted key.
const KEYS: &[(&str, &str, Kind)] = &[
    ("BAKALIBRARY_OUTPUT", "output", Kind::Str),
    ("BAKALIBRARY_STATE_DIR", "state_dir", Kind::Str),
    ("BAKALIBRARY_LISTEN", "listen", Kind::Str),
    ("BAKALIBRARY_SETTLE_SECS", "settle_secs", Kind::U64),
    ("BAKALIBRARY_RESCAN_HOURS", "rescan_hours", Kind::U64),
    ("BAKALIBRARY_CLEANUP_ENABLED", "cleanup.enabled", Kind::Bool),
    (
        "BAKALIBRARY_CLEANUP_TRASH_DIR",
        "cleanup.trash_dir",
        Kind::Str,
    ),
    (
        "BAKALIBRARY_CLEANUP_MIN_AGE_HOURS",
        "cleanup.min_age_hours",
        Kind::U64,
    ),
    (
        "BAKALIBRARY_CLEANUP_PURGE_AFTER_DAYS",
        "cleanup.purge_after_days",
        Kind::U64,
    ),
    ("BAKALIBRARY_HTTP_PROXY", "http.proxy", Kind::Str),
    ("BAKALIBRARY_HTTP_NO_PROXY", "http.no_proxy", Kind::List),
    (
        "BAKALIBRARY_HTTP_TIMEOUT_SECS",
        "http.timeout_secs",
        Kind::U64,
    ),
    (
        "BAKALIBRARY_HTTP_ANILIST_PROXY",
        "http.anilist.proxy",
        Kind::Str,
    ),
    ("BAKALIBRARY_HTTP_TMDB_PROXY", "http.tmdb.proxy", Kind::Str),
    (
        "BAKALIBRARY_HTTP_JELLYFIN_PROXY",
        "http.jellyfin.proxy",
        Kind::Str,
    ),
    (
        "BAKALIBRARY_MATCHING_AUTO_THRESHOLD",
        "matching.auto_threshold",
        Kind::F64,
    ),
    ("BAKALIBRARY_MATCHING_MARGIN", "matching.margin", Kind::F64),
    (
        "BAKALIBRARY_NAMING_ANIME_TITLE",
        "naming.anime_title",
        Kind::Str,
    ),
    (
        "BAKALIBRARY_NAMING_ANIME_ALT_TITLE",
        "naming.anime_alt_title",
        Kind::Str,
    ),
    (
        "BAKALIBRARY_NAMING_TMDB_TITLE",
        "naming.tmdb_title",
        Kind::Str,
    ),
    (
        "BAKALIBRARY_NAMING_METADATA_LANGUAGE",
        "naming.metadata_language",
        Kind::Str,
    ),
    (
        "BAKALIBRARY_TELEMETRY_LOG_FILTER",
        "telemetry.log_filter",
        Kind::Str,
    ),
];

/// The environment layer as a nested figment map, read through `lookup`.
pub(super) fn overrides<F>(lookup: &F) -> Result<Dict, ConfigError>
where
    F: Fn(&str) -> Option<String>,
{
    let mut root = Map::new();
    for &(name, key, kind) in KEYS {
        if let Some(raw) = lookup(name) {
            let value = parse(name, kind, &raw)?;
            insert(&mut root, key, value);
        }
    }
    Ok(root)
}

fn parse(name: &'static str, kind: Kind, raw: &str) -> Result<Value, ConfigError> {
    let invalid = |reason: &str| ConfigError::Env {
        name,
        value: raw.to_owned(),
        reason: reason.to_owned(),
    };
    match kind {
        Kind::Str => Ok(Value::from(raw)),
        Kind::U64 => raw
            .trim()
            .parse::<u64>()
            .map(Value::from)
            .map_err(|_| invalid("expected an unsigned integer")),
        Kind::F64 => raw
            .trim()
            .parse::<f64>()
            .map(Value::from)
            .map_err(|_| invalid("expected a number")),
        Kind::Bool => parse_bool(raw)
            .map(Value::from)
            .ok_or_else(|| invalid("expected true or false")),
        Kind::List => Ok(Value::from(
            raw.split(',')
                .map(str::trim)
                .filter(|item| !item.is_empty())
                .map(str::to_owned)
                .collect::<Vec<_>>(),
        )),
    }
}

fn parse_bool(raw: &str) -> Option<bool> {
    match raw.trim().to_lowercase().as_str() {
        "1" | "true" | "yes" | "on" => Some(true),
        "0" | "false" | "no" | "off" => Some(false),
        _ => None,
    }
}

/// Insert `value` at the dotted `path`, creating the intermediate dicts.
fn insert(root: &mut Dict, path: &str, value: Value) {
    match path.split_once('.') {
        None => {
            root.insert(path.to_owned(), value);
        }
        Some((head, rest)) => {
            let entry = root
                .entry(head.to_owned())
                .or_insert_with(|| Value::from(Map::<String, Value>::new()));
            if let Value::Dict(_, dict) = entry {
                insert(dict, rest, value);
            }
        }
    }
}
