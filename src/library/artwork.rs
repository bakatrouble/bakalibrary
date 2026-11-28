//! Download artwork through the shared HTTP client.

use async_trait::async_trait;
use bakalibrary_sync::{ArtworkSource, SyncError};

/// The image client: one `reqwest::Client` built by the provider factory, so
/// the proxy, timeout and user-agent settings apply.
pub struct ImageArtwork {
    client: reqwest::Client,
}

impl ImageArtwork {
    /// Wrap a client built for [`bakalibrary_providers::http::Provider::Images`].
    #[must_use]
    pub fn new(client: reqwest::Client) -> Self {
        Self { client }
    }
}

#[async_trait]
impl ArtworkSource for ImageArtwork {
    async fn fetch(&self, url: &str) -> Result<Vec<u8>, SyncError> {
        let response = self
            .client
            .get(url)
            .send()
            .await
            .map_err(|error| SyncError::Artwork {
                url: url.to_owned(),
                reason: error.without_url().to_string(),
            })?;
        if !response.status().is_success() {
            return Err(SyncError::Artwork {
                url: url.to_owned(),
                reason: format!("the server answered {}", response.status()),
            });
        }
        response
            .bytes()
            .await
            .map(|bytes| bytes.to_vec())
            .map_err(|error| SyncError::Artwork {
                url: url.to_owned(),
                reason: error.without_url().to_string(),
            })
    }
}
