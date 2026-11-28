//! Outbound HTTP: one client factory for every provider.
//!
//! Every request the service makes goes through a `reqwest::Client` built
//! here from [`HttpSettings`]. No provider crate builds its own client, so the
//! proxy, timeout, user-agent and retry settings from `[http]` apply
//! everywhere (PLAN section 5.10).
//!
//! [`HttpClientFactory::client`] returns a plain `reqwest::Client`, which is
//! what `tmdb-rs` accepts. [`HttpClientFactory::middleware_client`] adds the
//! retry middleware for the providers that use `reqwest-middleware`.
//! [`HttpClientFactory::rate_limiter`] hands out the `governor` limiter for a
//! provider when one is configured.

mod error;
mod factory;
mod settings;

pub use error::HttpError;
pub use factory::HttpClientFactory;
pub use settings::{HttpSettings, Provider, ProviderProxy, ProxySetting, redact_proxy_url};
