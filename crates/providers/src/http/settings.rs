//! The settings every client is built from, and the proxy precedence rules.

use std::collections::BTreeMap;
use std::num::NonZeroU32;
use std::time::Duration;

use bakalibrary_telemetry::redact::{REDACTED, redact_url};
use governor::Quota;
use url::Url;

use crate::http::HttpError;

/// A place that talks to a provider, and therefore needs a client.
///
/// The config has a `[http.<provider>]` section only for the three providers
/// the user can override. The crosswalk and artwork downloads share the
/// global proxy but get their own clients and log labels.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum Provider {
    /// AniList GraphQL.
    Anilist,
    /// TMDB, which takes a plain `reqwest::Client`.
    Tmdb,
    /// The optional Jellyfin refresh calls.
    Jellyfin,
    /// The Fribb `anime-lists` crosswalk download.
    Animelists,
    /// Poster and fanart downloads, and the image proxy.
    Images,
    /// Trakt search, the fallback for titles TMDB's search does not find.
    Trakt,
}

impl Provider {
    /// Every provider the factory serves.
    pub const ALL: [Provider; 6] = [
        Provider::Anilist,
        Provider::Tmdb,
        Provider::Jellyfin,
        Provider::Animelists,
        Provider::Images,
        Provider::Trakt,
    ];

    /// Lower-case name used in the config, logs and errors.
    #[must_use]
    pub const fn as_str(self) -> &'static str {
        match self {
            Provider::Anilist => "anilist",
            Provider::Tmdb => "tmdb",
            Provider::Jellyfin => "jellyfin",
            Provider::Animelists => "anime-lists",
            Provider::Images => "images",
            Provider::Trakt => "trakt",
        }
    }
}

/// One provider's proxy override.
#[derive(Clone, Default, PartialEq, Eq)]
pub struct ProviderProxy {
    /// Proxy URL for this provider only. `None` inherits the global proxy and
    /// `"none"` connects directly.
    pub proxy: Option<String>,
}

impl std::fmt::Debug for ProviderProxy {
    fn fmt(&self, formatter: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        formatter
            .debug_struct("ProviderProxy")
            .field("proxy", &redacted(self.proxy.as_deref()))
            .finish()
    }
}

/// What the factory does with a provider's traffic.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ProxySetting<'a> {
    /// `proxy = "none"`: never use a proxy, not even the environment's.
    Direct,
    /// Send every scheme to this proxy.
    Url(&'a str),
    /// Nothing configured: keep `reqwest`'s own `HTTP_PROXY`,
    /// `HTTPS_PROXY` and `ALL_PROXY` handling.
    Environment,
}

/// The `[http]` table as the factory reads it.
///
/// The root crate converts its `HttpConfig` into this type, so `providers`
/// does not depend on the binary crate.
#[derive(Clone)]
pub struct HttpSettings {
    /// Proxy URL used for every scheme and provider unless overridden.
    pub proxy: Option<String>,
    /// Hosts and domains that skip a configured proxy.
    pub no_proxy: Vec<String>,
    /// Connect timeout, in seconds.
    pub connect_timeout_secs: u64,
    /// Whole-request timeout, in seconds.
    pub timeout_secs: u64,
    /// `User-Agent` for every request; a generic product name only.
    pub user_agent: String,
    /// How many times a transient failure is retried.
    pub retries: u32,
    /// First retry delay.
    pub retry_min: Duration,
    /// Longest retry delay.
    pub retry_max: Duration,
    /// Per-provider proxy overrides.
    pub providers: BTreeMap<Provider, ProviderProxy>,
    /// Per-provider `governor` quotas; a missing entry means unlimited.
    pub limits: BTreeMap<Provider, Quota>,
}

impl std::fmt::Debug for HttpSettings {
    fn fmt(&self, formatter: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        formatter
            .debug_struct("HttpSettings")
            .field("summary", &self.summary())
            .field("limits", &self.limits)
            .finish_non_exhaustive()
    }
}

impl Default for HttpSettings {
    fn default() -> Self {
        let mut limits = BTreeMap::new();
        // AniList documents 90/min but currently serves 30/min, and also has
        // an undocumented burst limiter, so one request every two seconds
        // with a burst of one (spike: anilist-client).
        if let Some(quota) = Quota::with_period(Duration::from_secs(2)) {
            limits.insert(Provider::Anilist, quota.allow_burst(nonzero(1)));
        }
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
            retry_min: Duration::from_secs(1),
            retry_max: Duration::from_secs(60),
            providers: BTreeMap::new(),
            limits,
        }
    }
}

impl HttpSettings {
    /// Resolve one provider's proxy: its own value, then the global one, then
    /// `reqwest`'s environment handling. A non-blank per-provider value always
    /// wins; a blank one is unset and falls through to the global proxy.
    #[must_use]
    pub fn proxy_for(&self, provider: Provider) -> ProxySetting<'_> {
        if let Some(value) = self
            .providers
            .get(&provider)
            .and_then(|entry| entry.proxy.as_deref())
        {
            let setting = ProxySetting::from_value(value);
            if !matches!(setting, ProxySetting::Environment) {
                return setting;
            }
        }
        self.global_setting()
    }

    /// The comma-separated list `reqwest::NoProxy` expects, when there is one.
    #[must_use]
    pub fn no_proxy_list(&self) -> Option<String> {
        let entries: Vec<&str> = self
            .no_proxy
            .iter()
            .map(|entry| entry.trim())
            .filter(|entry| !entry.is_empty())
            .collect();
        (!entries.is_empty()).then(|| entries.join(","))
    }

    /// Check every proxy URL and the remaining values once, before a client
    /// is built, so a bad config fails at startup rather than on first use.
    ///
    /// # Errors
    ///
    /// [`HttpError::InvalidProxy`] for an unusable URL and
    /// [`HttpError::InvalidSetting`] for an empty timeout or user agent, or
    /// retry bounds in the wrong order.
    pub fn validate(&self) -> Result<(), HttpError> {
        check_proxy(self.proxy.as_deref(), "global")?;
        for (&provider, entry) in &self.providers {
            check_proxy(entry.proxy.as_deref(), provider.as_str())?;
        }
        if self.connect_timeout_secs == 0 {
            return Err(HttpError::InvalidSetting {
                key: "http.connect_timeout_secs",
                reason: "must be at least 1".to_owned(),
            });
        }
        if self.timeout_secs == 0 {
            return Err(HttpError::InvalidSetting {
                key: "http.timeout_secs",
                reason: "must be at least 1".to_owned(),
            });
        }
        if self.retry_min > self.retry_max {
            return Err(HttpError::InvalidSetting {
                key: "http.retries",
                reason: "the first retry delay is longer than the last".to_owned(),
            });
        }
        if self.user_agent.trim().is_empty() {
            return Err(HttpError::InvalidSetting {
                key: "http.user_agent",
                reason: "must not be empty".to_owned(),
            });
        }
        if reqwest::header::HeaderValue::from_str(&self.user_agent).is_err() {
            return Err(HttpError::InvalidSetting {
                key: "http.user_agent",
                reason: "is not a valid header value".to_owned(),
            });
        }
        Ok(())
    }

    /// One-line, non-secret summary for the startup log and the Settings
    /// page. Every proxy URL is redacted; the global value is repeated under
    /// its resolved `proxy=` key.
    #[must_use]
    pub fn summary(&self) -> String {
        let providers: Vec<String> = Provider::ALL
            .iter()
            .map(|provider| {
                format!(
                    "{}={}",
                    provider.as_str(),
                    describe(self.proxy_for(*provider))
                )
            })
            .collect();
        format!(
            "proxy={} providers=[{}] no_proxy={:?} connect_timeout_secs={} \
             timeout_secs={} retries={} user_agent={:?}",
            describe(self.global_setting()),
            providers.join(","),
            self.no_proxy,
            self.connect_timeout_secs,
            self.timeout_secs,
            self.retries,
            self.user_agent,
        )
    }

    fn global_setting(&self) -> ProxySetting<'_> {
        self.proxy
            .as_deref()
            .map_or(ProxySetting::Environment, ProxySetting::from_value)
    }
}

impl<'a> ProxySetting<'a> {
    /// `"none"` becomes [`ProxySetting::Direct`]; a blank value counts as
    /// unset, so an empty environment variable does not shadow the default.
    #[must_use]
    pub fn from_value(value: &'a str) -> Self {
        let value = value.trim();
        if value.is_empty() {
            return ProxySetting::Environment;
        }
        if value.eq_ignore_ascii_case("none") {
            return ProxySetting::Direct;
        }
        ProxySetting::Url(value)
    }
}

/// Redacted form of an optional proxy value, for `Debug` output.
fn redacted(value: Option<&str>) -> Option<String> {
    value.map(|value| describe(ProxySetting::from_value(value)))
}

/// Human-readable, credential-free form of one resolved setting.
fn describe(setting: ProxySetting<'_>) -> String {
    match setting {
        ProxySetting::Direct => "none".to_owned(),
        ProxySetting::Environment => "environment".to_owned(),
        ProxySetting::Url(value) => redact_proxy_url(value),
    }
}

/// Keep the scheme, host and port of a proxy URL and drop its credentials,
/// path and query.
///
/// Unlike the telemetry helper this also covers schemes the factory rejects,
/// because the config summary is logged before the factory runs and an
/// unsupported scheme must not leak its password.
#[must_use]
pub fn redact_proxy_url(value: &str) -> String {
    let Ok(url) = Url::parse(value.trim()) else {
        return redact_url(value);
    };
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

fn nonzero(value: u32) -> NonZeroU32 {
    NonZeroU32::new(value).unwrap_or(NonZeroU32::MIN)
}

/// Validate one configured proxy URL without echoing it.
pub(crate) fn check_proxy(value: Option<&str>, provider: &'static str) -> Result<(), HttpError> {
    let Some(value) = value else {
        return Ok(());
    };
    match ProxySetting::from_value(value) {
        ProxySetting::Environment | ProxySetting::Direct => Ok(()),
        ProxySetting::Url(url) => parse_proxy(url, provider).map(|_| ()),
    }
}

/// Parse a proxy URL and restrict it to the schemes `reqwest` can use.
///
/// # Errors
///
/// [`HttpError::InvalidProxy`]; the reason never repeats the URL.
pub(crate) fn parse_proxy(value: &str, provider: &'static str) -> Result<Url, HttpError> {
    let url = Url::parse(value.trim()).map_err(|error| HttpError::InvalidProxy {
        provider,
        reason: error.to_string(),
    })?;
    match url.scheme() {
        "http" | "https" | "socks5" | "socks5h" => {}
        other => {
            return Err(HttpError::InvalidProxy {
                provider,
                reason: format!("unsupported scheme \"{other}\""),
            });
        }
    }
    if url.host_str().is_none() {
        return Err(HttpError::InvalidProxy {
            provider,
            reason: "missing host".to_owned(),
        });
    }
    Ok(url)
}
