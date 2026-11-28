//! The single factory that builds every outbound `reqwest` client.

use std::collections::BTreeMap;
use std::sync::Arc;
use std::time::Duration;

use bakalibrary_telemetry::redact::redact_url;
use governor::{DefaultDirectRateLimiter, RateLimiter};
use reqwest::{Client, ClientBuilder, NoProxy, Proxy, StatusCode, header::HeaderValue};
use reqwest_middleware::ClientWithMiddleware;
use reqwest_retry::{
    RetryTransientMiddleware, Retryable, RetryableStrategy, default_on_request_failure,
    policies::ExponentialBackoff,
};

use crate::http::settings::{ProxySetting, parse_proxy};
use crate::http::{HttpError, HttpSettings, Provider};

/// Builds and owns the clients and rate limiters for every provider.
#[derive(Debug)]
pub struct HttpClientFactory {
    settings: HttpSettings,
    limiters: BTreeMap<Provider, Arc<DefaultDirectRateLimiter>>,
}

impl HttpClientFactory {
    /// Validate the settings once and create the governor limiters.
    ///
    /// # Errors
    ///
    /// [`HttpError::InvalidProxy`] or [`HttpError::InvalidSetting`] when a
    /// value cannot be used.
    pub fn new(settings: HttpSettings) -> Result<Self, HttpError> {
        settings.validate()?;
        let limiters = settings
            .limits
            .iter()
            .map(|(&provider, &quota)| (provider, Arc::new(RateLimiter::direct(quota))))
            .collect();
        let factory = Self { settings, limiters };
        tracing::debug!(http = %factory.settings.summary(), "HTTP client factory");
        Ok(factory)
    }

    /// The settings this factory was built from.
    #[must_use]
    pub fn settings(&self) -> &HttpSettings {
        &self.settings
    }

    /// A plain client. `tmdb-rs` takes exactly this type, so TMDB traffic
    /// bypasses the retry middleware and relies on the provider for retries.
    ///
    /// # Errors
    ///
    /// [`HttpError::InvalidProxy`] for an unusable override and
    /// [`HttpError::Build`] when `reqwest` rejects the client.
    pub fn client(&self, provider: Provider) -> Result<Client, HttpError> {
        self.builder(provider)?
            .build()
            .map_err(|error| HttpError::Build {
                provider: provider.as_str(),
                reason: error.without_url().to_string(),
            })
    }

    /// A client that never follows a redirect.
    ///
    /// The image proxy uses it: the allowlist checks the requested URL, so a
    /// redirect must not carry the request to a host the API never approved.
    ///
    /// # Errors
    ///
    /// As [`Self::client`].
    pub fn client_without_redirects(&self, provider: Provider) -> Result<Client, HttpError> {
        self.builder(provider)?
            .redirect(reqwest::redirect::Policy::none())
            .build()
            .map_err(|error| HttpError::Build {
                provider: provider.as_str(),
                reason: error.without_url().to_string(),
            })
    }

    /// A client with the retry middleware for providers that can use
    /// `reqwest-middleware`.
    ///
    /// # Errors
    ///
    /// As [`Self::client`].
    pub fn middleware_client(&self, provider: Provider) -> Result<ClientWithMiddleware, HttpError> {
        let client = reqwest_middleware::ClientBuilder::new(self.client(provider)?)
            .with(RetryTransientMiddleware::new_with_policy_and_strategy(
                self.retry_policy(),
                TransientStatus,
            ))
            .build();
        Ok(client)
    }

    /// The retry policy applied by [`Self::middleware_client`], exposed so a
    /// plain-client provider can apply the same count itself.
    #[must_use]
    pub fn retry_policy(&self) -> ExponentialBackoff {
        ExponentialBackoff::builder()
            .retry_bounds(self.settings.retry_min, self.settings.retry_max)
            .build_with_max_retries(self.settings.retries)
    }

    /// This provider's limiter, if the settings give it a quota. The returned
    /// value is shared, so every call site paces against the same bucket.
    #[must_use]
    pub fn rate_limiter(&self, provider: Provider) -> Option<Arc<DefaultDirectRateLimiter>> {
        self.limiters.get(&provider).cloned()
    }

    fn builder(&self, provider: Provider) -> Result<ClientBuilder, HttpError> {
        let agent = HeaderValue::from_str(&self.settings.user_agent).map_err(|_| {
            HttpError::InvalidSetting {
                key: "http.user_agent",
                reason: "is not a valid header value".to_owned(),
            }
        })?;
        let builder = Client::builder()
            .connect_timeout(Duration::from_secs(self.settings.connect_timeout_secs))
            .timeout(Duration::from_secs(self.settings.timeout_secs))
            .user_agent(agent);
        self.apply_proxy(builder, provider)
    }

    fn apply_proxy(
        &self,
        builder: ClientBuilder,
        provider: Provider,
    ) -> Result<ClientBuilder, HttpError> {
        match self.settings.proxy_for(provider) {
            ProxySetting::Environment => Ok(environment(builder, provider)),
            ProxySetting::Direct => Ok(direct(builder, provider)),
            ProxySetting::Url(value) => self.proxied(builder, provider, value),
        }
    }

    fn proxied(
        &self,
        mut builder: ClientBuilder,
        provider: Provider,
        value: &str,
    ) -> Result<ClientBuilder, HttpError> {
        let url = parse_proxy(value, provider.as_str())?;
        let mut proxy = Proxy::all(url).map_err(|error| HttpError::Build {
            provider: provider.as_str(),
            reason: error.without_url().to_string(),
        })?;
        if let Some(list) = self.settings.no_proxy_list() {
            proxy = proxy.no_proxy(NoProxy::from_string(&list));
        }
        builder = builder.proxy(proxy);
        tracing::debug!(
            provider = provider.as_str(),
            proxy = %redact_url(value),
            "outbound HTTP client"
        );
        Ok(builder)
    }
}

/// No configured value anywhere: `reqwest` reads `HTTP_PROXY`, `HTTPS_PROXY`
/// and `ALL_PROXY` itself (the `system-proxy` feature is on).
fn environment(builder: ClientBuilder, provider: Provider) -> ClientBuilder {
    tracing::debug!(
        provider = provider.as_str(),
        proxy = "environment",
        "outbound HTTP client"
    );
    builder
}

/// `proxy = "none"`: clear the proxies and disable the system proxy.
fn direct(mut builder: ClientBuilder, provider: Provider) -> ClientBuilder {
    builder = builder.no_proxy();
    tracing::debug!(
        provider = provider.as_str(),
        proxy = "none",
        "outbound HTTP client"
    );
    builder
}

/// Retries server errors and connection failures, but not 429: AniList and
/// the other clients read `Retry-After` or `X-RateLimit-Reset` themselves and
/// back off for that exact time (PLAN section 5.10).
struct TransientStatus;

impl RetryableStrategy for TransientStatus {
    fn handle(
        &self,
        result: &Result<reqwest::Response, reqwest_middleware::Error>,
    ) -> Option<Retryable> {
        match result {
            Ok(response) => {
                let status = response.status();
                if status.is_server_error() || status == StatusCode::REQUEST_TIMEOUT {
                    Some(Retryable::Transient)
                } else {
                    None
                }
            }
            Err(error) => default_on_request_failure(error),
        }
    }
}
