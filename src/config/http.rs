//! The `[http]` table: one global proxy plus per-provider overrides.

use std::collections::BTreeMap;

use bakalibrary_providers::http::{
    HttpError, HttpSettings, Provider, ProviderProxy, redact_proxy_url,
};
use serde::{Deserialize, Serialize};

use super::ConfigError;

/// Outbound HTTP: one global proxy plus a per-provider override.
#[derive(Clone, Deserialize, Serialize)]
#[serde(default)]
pub struct HttpConfig {
    /// Proxy URL used for every scheme.
    pub proxy: Option<String>,
    /// Hosts and domains that skip the proxy.
    pub no_proxy: Vec<String>,
    /// Connect timeout, in seconds.
    pub connect_timeout_secs: u64,
    /// Whole-request timeout, in seconds.
    pub timeout_secs: u64,
    /// `User-Agent` sent with every request; a generic product name only.
    pub user_agent: String,
    /// How many times a transient failure is retried.
    pub retries: u32,
    /// AniList override (`[http.anilist]`).
    pub anilist: ProviderHttp,
    /// TMDB override (`[http.tmdb]`).
    pub tmdb: ProviderHttp,
    /// Jellyfin override (`[http.jellyfin]`).
    pub jellyfin: ProviderHttp,
    /// Trakt override (`[http.trakt]`).
    pub trakt: ProviderHttp,
}

impl std::fmt::Debug for HttpConfig {
    fn fmt(&self, formatter: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        formatter
            .debug_struct("HttpConfig")
            .field("proxy", &self.proxy.as_deref().map(redact_proxy_url))
            .field("no_proxy", &self.no_proxy)
            .field("connect_timeout_secs", &self.connect_timeout_secs)
            .field("timeout_secs", &self.timeout_secs)
            .field("user_agent", &self.user_agent)
            .field("retries", &self.retries)
            .field("anilist", &self.anilist)
            .field("tmdb", &self.tmdb)
            .field("jellyfin", &self.jellyfin)
            .field("trakt", &self.trakt)
            .finish()
    }
}

impl Default for HttpConfig {
    fn default() -> Self {
        Self {
            proxy: None,
            no_proxy: vec![
                "localhost".to_owned(),
                "127.0.0.1".to_owned(),
                "::1".to_owned(),
            ],
            connect_timeout_secs: 10,
            timeout_secs: 30,
            user_agent: concat!("bakalibrary/", env!("CARGO_PKG_VERSION")).to_owned(),
            retries: 2,
            anilist: ProviderHttp::default(),
            tmdb: ProviderHttp::default(),
            jellyfin: ProviderHttp::default(),
            trakt: ProviderHttp::default(),
        }
    }
}

impl HttpConfig {
    /// Reject a proxy URL the factory cannot use. Called from
    /// [`Config::validate`](super::Config::validate) so startup fails before
    /// the summary is logged, and so an unsupported scheme cannot reach a log
    /// line even when its credentials are present.
    ///
    /// # Errors
    ///
    /// [`ConfigError::Invalid`] with the provider's key; the message never
    /// repeats the URL.
    pub fn validate_proxies(&self) -> Result<(), ConfigError> {
        match self.settings().validate() {
            Ok(()) => Ok(()),
            Err(HttpError::InvalidProxy { provider, reason }) => Err(ConfigError::Invalid {
                key: proxy_key(provider),
                reason: format!("invalid proxy for {provider}: {reason}"),
            }),
            Err(HttpError::InvalidSetting { key, reason }) => {
                Err(ConfigError::Invalid { key, reason })
            }
            Err(error) => Err(ConfigError::Invalid {
                key: "http",
                reason: error.to_string(),
            }),
        }
    }

    /// The factory settings this table describes. The per-provider entries
    /// exist only for the three providers the user can override; the
    /// crosswalk and image clients inherit the global proxy.
    #[must_use]
    pub fn settings(&self) -> HttpSettings {
        let mut settings = HttpSettings::default();
        settings.proxy.clone_from(&self.proxy);
        settings.no_proxy.clone_from(&self.no_proxy);
        settings.connect_timeout_secs = self.connect_timeout_secs;
        settings.timeout_secs = self.timeout_secs;
        settings.user_agent.clone_from(&self.user_agent);
        settings.retries = self.retries;
        settings.providers = BTreeMap::from([
            (
                Provider::Anilist,
                ProviderProxy {
                    proxy: self.anilist.proxy.clone(),
                },
            ),
            (
                Provider::Tmdb,
                ProviderProxy {
                    proxy: self.tmdb.proxy.clone(),
                },
            ),
            (
                Provider::Jellyfin,
                ProviderProxy {
                    proxy: self.jellyfin.proxy.clone(),
                },
            ),
            (
                Provider::Trakt,
                ProviderProxy {
                    proxy: self.trakt.proxy.clone(),
                },
            ),
        ]);
        settings
    }
}

/// Config key for the provider named in an [`HttpError::InvalidProxy`].
fn proxy_key(provider: &str) -> &'static str {
    match provider {
        "anilist" => "http.anilist.proxy",
        "tmdb" => "http.tmdb.proxy",
        "jellyfin" => "http.jellyfin.proxy",
        _ => "http.proxy",
    }
}

/// One provider's proxy override. `proxy = "none"` forces a direct
/// connection; an unset value uses the global proxy.
#[derive(Clone, Default, Deserialize, Serialize)]
#[serde(default)]
pub struct ProviderHttp {
    /// Proxy URL for this provider only.
    pub proxy: Option<String>,
}

impl std::fmt::Debug for ProviderHttp {
    fn fmt(&self, formatter: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        formatter
            .debug_struct("ProviderHttp")
            .field("proxy", &self.proxy.as_deref().map(redact_proxy_url))
            .finish()
    }
}
