//! Value redaction for log lines: API keys and the credentials inside URLs.
//!
//! The service handles three secrets: the TMDB token, the optional Jellyfin
//! API key and the proxy password. None of them may reach a log line or the
//! Settings page in clear text. [`redact_value`] is the single entry point
//! for typed values; [`redact_url`] is used where a proxy URL is logged as a
//! whole.

/// Replacement for a value that must not be logged.
pub const REDACTED: &str = "[REDACTED]";

/// Lower-case key fragments that mark a secret value.
const SECRET_MARKERS: [&str; 8] = [
    "token",
    "secret",
    "password",
    "passwd",
    "api_key",
    "api-key",
    "apikey",
    "authorization",
];

/// Proxy schemes whose URL shape is kept while the credentials go away.
const URL_SCHEMES: [&str; 4] = ["http", "https", "socks5", "socks5h"];

/// Whether `key` names a value that is never logged as-is. Matching is
/// case-insensitive and by fragment, so `tmdb_token`, `TMDB_TOKEN` and
/// `jellyfin_api_key` all match.
#[must_use]
pub fn is_secret_key(key: &str) -> bool {
    let key = key.to_lowercase();
    SECRET_MARKERS.iter().any(|marker| key.contains(marker))
}

/// Redact one typed value: a secret key becomes [`REDACTED`], a URL keeps
/// only its scheme, credentials marker and host, and anything else is
/// returned unchanged.
#[must_use]
pub fn redact_value(key: &str, value: &str) -> String {
    if is_secret_key(key) {
        return REDACTED.to_owned();
    }
    redact_url(value)
}

/// Keep `scheme://host:port`, masking any user info as `***` and dropping
/// the path, query and fragment. A string with `://` that does not parse as
/// a URL is redacted whole; a string without it is not a URL (a path, a
/// level name) and passes through.
#[must_use]
pub fn redact_url(value: &str) -> String {
    let trimmed = value.trim();
    let Ok(url) = url::Url::parse(trimmed) else {
        return if trimmed.contains("://") {
            REDACTED.to_owned()
        } else {
            value.to_owned()
        };
    };
    if !URL_SCHEMES.contains(&url.scheme()) {
        return value.to_owned();
    }
    let Some(host) = url.host_str() else {
        return REDACTED.to_owned();
    };
    let host = match url.port() {
        Some(port) => format!("{host}:{port}"),
        None => host.to_owned(),
    };
    if url.username().is_empty() && url.password().is_none() {
        format!("{}://{host}", url.scheme())
    } else {
        format!("{}://***@{host}", url.scheme())
    }
}
