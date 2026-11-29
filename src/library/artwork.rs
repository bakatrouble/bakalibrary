//! Download artwork through the shared HTTP client, with a copy on disk.
//!
//! The plan needs the bytes of every image to hash it, and the apply needs
//! them to write it. Without a copy, every Plan or Problems load downloads
//! every poster and still again. The copy lives in the state folder, so it
//! survives a restart.
//!
//! Keys are the image URLs. A provider that replaces an image under the same
//! URL keeps the old copy; the copy is removed with the state folder.

use std::path::{Path, PathBuf};

use async_trait::async_trait;
use bakalibrary_sync::{ArtworkSource, SyncError};

/// The folder under the state folder that holds the copies.
pub const CACHE_FOLDER: &str = "artwork";

/// The image client, and the folder its copies are written to.
pub struct ImageArtwork {
    client: reqwest::Client,
    cache: PathBuf,
}

impl ImageArtwork {
    /// Wrap a client built for [`bakalibrary_providers::http::Provider::Images`],
    /// with copies kept under `state_dir`.
    #[must_use]
    pub fn new(client: reqwest::Client, state_dir: &Path) -> Self {
        Self {
            client,
            cache: state_dir.join(CACHE_FOLDER),
        }
    }

    /// The copy path of one URL: the hash of the URL, so any URL is a safe
    /// file name.
    fn copy_path(&self, url: &str) -> PathBuf {
        self.cache
            .join(blake3::hash(url.as_bytes()).to_hex().as_str())
    }

    async fn download(&self, url: &str) -> Result<Vec<u8>, SyncError> {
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

#[async_trait]
impl ArtworkSource for ImageArtwork {
    async fn fetch(&self, url: &str) -> Result<Vec<u8>, SyncError> {
        let path = self.copy_path(url);
        if let Ok(bytes) = tokio::fs::read(&path).await {
            return Ok(bytes);
        }
        let bytes = self.download(url).await?;
        if let Err(error) = store(&self.cache, &path, &bytes).await {
            // The image is still good for this pass; the next one downloads it again.
            tracing::warn!(%error, "cannot keep an artwork copy");
        }
        Ok(bytes)
    }
}

/// Write one copy atomically: a temporary file, then a rename, so a reader
/// never sees half an image.
async fn store(folder: &Path, path: &Path, bytes: &[u8]) -> std::io::Result<()> {
    tokio::fs::create_dir_all(folder).await?;
    let temporary = path.with_extension("part");
    tokio::fs::write(&temporary, bytes).await?;
    tokio::fs::rename(&temporary, path).await
}
