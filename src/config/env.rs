//! The environment layer: `BAKALIBRARY_*` names mapped to config keys.
//!
//! Only the names in [`KEYS`] are read; any other variable of the process is
//! ignored, so a stray `BAKALIBRARY__TMDB_TOKEN` (a secret, loaded by
//! [`Secrets`](crate::config::Secrets)) never becomes a config key. The
//! mapping is explicit (`rune_config::EnvMapping::var_as`, no prefix
//! splitting) because the documented names (`BAKALIBRARY_HTTP_PROXY`,
//! `BAKALIBRARY_HTTP_TMDB_PROXY`) do not follow one prefix rule.

use rune_config::{EnvMapping, ValueKind};

/// Every environment name this service reads, with its dotted key and the
/// value kind the name (not the key) decides, so a value that looks like a
/// number or a list is read correctly.
const KEYS: &[(&str, &str, ValueKind)] = &[
    ("BAKALIBRARY_OUTPUT", "output", ValueKind::String),
    ("BAKALIBRARY_STATE_DIR", "state_dir", ValueKind::String),
    ("BAKALIBRARY_LISTEN", "listen", ValueKind::String),
    ("BAKALIBRARY_SETTLE_SECS", "settle_secs", ValueKind::Integer),
    (
        "BAKALIBRARY_RESCAN_HOURS",
        "rescan_hours",
        ValueKind::Integer,
    ),
    (
        "BAKALIBRARY_CLEANUP_ENABLED",
        "cleanup.enabled",
        ValueKind::Boolean,
    ),
    (
        "BAKALIBRARY_CLEANUP_TRASH_DIR",
        "cleanup.trash_dir",
        ValueKind::String,
    ),
    (
        "BAKALIBRARY_CLEANUP_MIN_AGE_HOURS",
        "cleanup.min_age_hours",
        ValueKind::Integer,
    ),
    (
        "BAKALIBRARY_CLEANUP_PURGE_AFTER_DAYS",
        "cleanup.purge_after_days",
        ValueKind::Integer,
    ),
    ("BAKALIBRARY_HTTP_PROXY", "http.proxy", ValueKind::String),
    (
        "BAKALIBRARY_HTTP_NO_PROXY",
        "http.no_proxy",
        ValueKind::StringList,
    ),
    (
        "BAKALIBRARY_HTTP_CONNECT_TIMEOUT_SECS",
        "http.connect_timeout_secs",
        ValueKind::Integer,
    ),
    (
        "BAKALIBRARY_HTTP_TIMEOUT_SECS",
        "http.timeout_secs",
        ValueKind::Integer,
    ),
    (
        "BAKALIBRARY_HTTP_USER_AGENT",
        "http.user_agent",
        ValueKind::String,
    ),
    (
        "BAKALIBRARY_HTTP_RETRIES",
        "http.retries",
        ValueKind::Integer,
    ),
    (
        "BAKALIBRARY_HTTP_ANILIST_PROXY",
        "http.anilist.proxy",
        ValueKind::String,
    ),
    (
        "BAKALIBRARY_HTTP_TMDB_PROXY",
        "http.tmdb.proxy",
        ValueKind::String,
    ),
    (
        "BAKALIBRARY_HTTP_JELLYFIN_PROXY",
        "http.jellyfin.proxy",
        ValueKind::String,
    ),
    (
        "BAKALIBRARY_FONTS_ONLY_REFERENCED",
        "fonts.only_referenced",
        ValueKind::Boolean,
    ),
    (
        "BAKALIBRARY_MATCHING_AUTO_THRESHOLD",
        "matching.auto_threshold",
        ValueKind::Float,
    ),
    (
        "BAKALIBRARY_MATCHING_MARGIN",
        "matching.margin",
        ValueKind::Float,
    ),
    (
        "BAKALIBRARY_NAMING_ANIME_TITLE",
        "naming.anime_title",
        ValueKind::String,
    ),
    (
        "BAKALIBRARY_NAMING_ANIME_ALT_TITLE",
        "naming.anime_alt_title",
        ValueKind::String,
    ),
    (
        "BAKALIBRARY_NAMING_TMDB_TITLE",
        "naming.tmdb_title",
        ValueKind::String,
    ),
    (
        "BAKALIBRARY_NAMING_METADATA_LANGUAGE",
        "naming.metadata_language",
        ValueKind::String,
    ),
    (
        "BAKALIBRARY_NAMING_RELEASE_RANK",
        "naming.release_rank",
        ValueKind::StringList,
    ),
    (
        "BAKALIBRARY_TELEMETRY_LOG_FILTER",
        "telemetry.log_filter",
        ValueKind::String,
    ),
    (
        "BAKALIBRARY_WEB_USER_HEADER",
        "web.user_header",
        ValueKind::String,
    ),
];

/// The mapping from [`KEYS`] names to config keys, for
/// [`rune_config::ConfigLoader::with_env`].
#[must_use]
pub(super) fn mapping() -> EnvMapping {
    KEYS.iter()
        .fold(EnvMapping::new(), |mapping, &(name, key, kind)| {
            mapping.var_as(name, key, kind)
        })
}

/// Every name [`mapping`] reads, so the caller can pick only these out of a
/// larger environment (the process's, or a test's fixed set).
pub(super) fn names() -> impl Iterator<Item = &'static str> {
    KEYS.iter().map(|&(name, _, _)| name)
}
