//! The image proxy's HTTP client, built by the one factory.

use async_trait::async_trait;
use bakalibrary_api::{FetchedImage, ImageFetch};

/// Fetches provider images through the shared `reqwest` client, so the proxy,
/// timeout and user-agent settings from `[http]` apply.
pub struct HttpImages {
    client: reqwest::Client,
}

impl HttpImages {
    /// Wrap a client built for [`Provider::Images`](bakalibrary_providers::http::Provider::Images).
    #[must_use]
    pub fn new(client: reqwest::Client) -> Self {
        Self { client }
    }
}

#[async_trait]
impl ImageFetch for HttpImages {
    async fn fetch(&self, url: &str) -> Result<FetchedImage, String> {
        let response = self
            .client
            .get(url)
            .send()
            .await
            .map_err(|error| error.without_url().to_string())?;
        // The client is built with redirects off, so a provider cannot send
        // the proxy to another host; this check is the second line of defence
        // for a client built elsewhere.
        if !bakalibrary_api::images::allowed(response.url()) {
            return Err("the image redirected off the allowlist".to_owned());
        }
        if !response.status().is_success() {
            return Err(format!("the provider answered {}", response.status()));
        }
        let content_type = response
            .headers()
            .get(reqwest::header::CONTENT_TYPE)
            .and_then(|value| value.to_str().ok())
            .map(str::to_owned);
        let bytes = response
            .bytes()
            .await
            .map_err(|error| error.without_url().to_string())?
            .to_vec();
        Ok(FetchedImage {
            bytes,
            content_type,
        })
    }
}
