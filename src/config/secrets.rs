//! The two environment-only secrets.

/// TMDB API token; no default and no TOML key.
pub const TMDB_TOKEN_ENV: &str = "BAKALIBRARY__TMDB_TOKEN";

/// Optional Jellyfin API key for library refreshes.
pub const JELLYFIN_API_KEY_ENV: &str = "BAKALIBRARY__JELLYFIN_API_KEY";

/// Trakt client ID, sent as the `trakt-api-key` header; no TOML key.
pub const TRAKT_CLIENT_ID_ENV: &str = "BAKALIBRARY__TRAKT_CLIENT_ID";

/// Secrets read from the environment. They are deliberately not part of
/// [`Config`](crate::config::Config): `rune_config` never sees them, so a
/// TOML file cannot override or shadow them.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Secrets {
    /// `BAKALIBRARY__TMDB_TOKEN`.
    pub tmdb_token: Option<String>,
    /// `BAKALIBRARY__JELLYFIN_API_KEY`.
    pub jellyfin_api_key: Option<String>,
    /// `BAKALIBRARY__TRAKT_CLIENT_ID`.
    pub trakt_client_id: Option<String>,
}

impl Secrets {
    /// Read both variables through `lookup`. Blank values count as unset.
    #[must_use]
    pub fn from_lookup<F>(lookup: F) -> Self
    where
        F: Fn(&str) -> Option<String>,
    {
        Self {
            tmdb_token: non_empty(lookup(TMDB_TOKEN_ENV)),
            jellyfin_api_key: non_empty(lookup(JELLYFIN_API_KEY_ENV)),
            trakt_client_id: non_empty(lookup(TRAKT_CLIENT_ID_ENV)),
        }
    }

    /// `set`/`unset` per secret, safe to log.
    #[must_use]
    pub fn summary(&self) -> String {
        format!(
            "tmdb_token={} jellyfin_api_key={} trakt_client_id={}",
            set_state(self.tmdb_token.is_some()),
            set_state(self.jellyfin_api_key.is_some()),
            set_state(self.trakt_client_id.is_some()),
        )
    }
}

fn non_empty(value: Option<String>) -> Option<String> {
    value
        .map(|value| value.trim().to_owned())
        .filter(|value| !value.is_empty())
}

const fn set_state(set: bool) -> &'static str {
    if set { "set" } else { "unset" }
}
