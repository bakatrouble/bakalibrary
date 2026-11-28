//! The image proxy's outbound seam.
//!
//! The browser never calls AniList or TMDB directly, so it spends none of the
//! rate-limit budget and never sees the API key. The API validates the URL,
//! caches the bytes under the state folder and serves them; the binary backs
//! [`ImageFetch`] with the shared HTTP client from `providers::http`, so the
//! proxy settings apply (PLAN sections 5.9 and 5.10).

use async_trait::async_trait;

/// An image the proxy downloaded.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct FetchedImage {
    /// The response body.
    pub bytes: Vec<u8>,
    /// The provider's `Content-Type`, when it sent one.
    pub content_type: Option<String>,
}

/// Where the proxy gets an image from.
#[async_trait]
pub trait ImageFetch: Send + Sync {
    /// Download one image URL.
    ///
    /// # Errors
    ///
    /// The request failed or the provider answered with a non-success status;
    /// the message is shown as the problem detail.
    async fn fetch(&self, url: &str) -> Result<FetchedImage, String>;
}

/// Hosts the proxy may fetch from.
///
/// The list is closed: a release or integration test cannot point the proxy at
/// an internal address. AniList serves its cover art and banners from
/// `s4.anilist.co`; TMDB serves every size from `image.tmdb.org`.
pub const IMAGE_HOSTS: [&str; 2] = ["s4.anilist.co", "image.tmdb.org"];

/// Whether a URL is safe for the proxy to fetch.
///
/// Only `https`, no credentials, the default port, and one of [`IMAGE_HOSTS`].
#[must_use]
pub fn allowed(url: &url::Url) -> bool {
    url.scheme() == "https"
        && url.username().is_empty()
        && url.password().is_none()
        && url.port().is_none()
        && url
            .host_str()
            .is_some_and(|host| IMAGE_HOSTS.contains(&host))
}

/// The content type for a cached body, from its first bytes.
///
/// The cache stores only the bytes, so a restart does not need a metadata
/// sidecar; the provider formats are few and unambiguous.
#[must_use]
pub fn sniff(bytes: &[u8]) -> &'static str {
    if bytes.starts_with(&[0xFF, 0xD8, 0xFF]) {
        "image/jpeg"
    } else if bytes.starts_with(b"\x89PNG\r\n\x1a\n") {
        "image/png"
    } else if bytes.starts_with(b"GIF8") {
        "image/gif"
    } else if bytes.len() > 12 && bytes.starts_with(b"RIFF") && &bytes[8..12] == b"WEBP" {
        "image/webp"
    } else if bytes.len() > 12 && &bytes[4..8] == b"ftyp" && &bytes[8..12] == b"avif" {
        "image/avif"
    } else {
        "application/octet-stream"
    }
}
