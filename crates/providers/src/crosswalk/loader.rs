//! Download the Fribb `anime-lists` dataset and keep a revalidated copy.
//!
//! The dataset is rebuilt upstream daily (PLAN section 5.3), so every load
//! sends a conditional `GET` with the stored `ETag` in `If-None-Match`. A
//! `304` reuses the copy on disk; a `200` replaces it. The copy and its ETag
//! live in `<state_dir>/anime-lists/`; the plan reserves the configured state
//! directory for the SQLite database, the HTTP cache and this copy.
//!
//! The request goes through [`HttpClientFactory::middleware_client`] for
//! [`Provider::Animelists`], so the proxy, user agent, timeouts and retry
//! policy from `[http]` apply (PLAN section 5.10). The client has no cache
//! table: the dataset is one file, and the ETag is the cache validator.
//!
//! A failed revalidation does not lose the working crosswalk. When a copy is
//! on disk and the request fails, answers a non-success status, or the new
//! body does not decode, the previous copy is parsed and used with a warning.
//! Only a load with no usable copy returns an error.

use std::io::Write;
use std::path::{Path, PathBuf};

use reqwest::StatusCode;
use reqwest::header::{ACCEPT, ETAG, HeaderMap, IF_NONE_MATCH};
use reqwest_middleware::ClientWithMiddleware;

use crate::crosswalk::Crosswalk;
use crate::crosswalk::error::CrosswalkError;
use crate::http::{HttpClientFactory, Provider};

/// Where the upstream dataset lives. Tests replace it with
/// [`CrosswalkLoader::with_url`].
pub const SOURCE_URL: &str =
    "https://raw.githubusercontent.com/Fribb/anime-lists/master/anime-list-full.json";

/// The cached copy's file name inside the anime-lists folder.
pub const FILE_NAME: &str = "anime-list-full.json";

/// The folder inside the state directory that holds the copy.
const DIR_NAME: &str = "anime-lists";

/// The file that holds the last `ETag` beside the copy.
const ETAG_FILE_NAME: &str = "anime-list-full.json.etag";

/// The longest error body repeated in an error.
const ERROR_BODY_CHARS: usize = 200;

/// Downloads the crosswalk and keeps its ETag-revalidated copy.
pub struct CrosswalkLoader {
    http: ClientWithMiddleware,
    url: String,
    dir: PathBuf,
}

impl CrosswalkLoader {
    /// Build the loader with the shared HTTP stack.
    ///
    /// `state_dir` is the configured state directory; the copy goes into its
    /// `anime-lists` subfolder.
    ///
    /// # Errors
    ///
    /// [`CrosswalkError::Client`] when the factory cannot build the client.
    pub fn new(
        factory: &HttpClientFactory,
        state_dir: impl Into<PathBuf>,
    ) -> Result<Self, CrosswalkError> {
        Ok(Self {
            http: factory.middleware_client(Provider::Animelists)?,
            url: SOURCE_URL.to_owned(),
            dir: state_dir.into().join(DIR_NAME),
        })
    }

    /// Point the loader at a fixture server or a mirror.
    #[must_use]
    pub fn with_url(mut self, url: impl Into<String>) -> Self {
        self.url = url.into();
        self
    }

    /// The path of the cached dataset copy.
    #[must_use]
    pub fn copy_path(&self) -> PathBuf {
        self.dir.join(FILE_NAME)
    }

    /// Fetch the dataset, or reuse the copy when upstream answers `304`.
    ///
    /// # Errors
    ///
    /// Any client, transport, status or decode failure when no usable copy is
    /// on disk; [`CrosswalkError::Io`] when the copy cannot be read or
    /// written.
    pub async fn load(&self) -> Result<Crosswalk, CrosswalkError> {
        let cached = read_optional(&self.copy_path()).await?;
        let etag = self.read_etag().await;
        match self.download(etag.as_deref()).await {
            Ok(Downloaded::Unchanged) => Self::unchanged(cached),
            Ok(Downloaded::Body { bytes, etag }) => self.accept(bytes, etag, cached).await,
            Err(error) => Self::previous(cached, error),
        }
    }

    /// Parse and store a freshly downloaded body.
    async fn accept(
        &self,
        bytes: Vec<u8>,
        etag: Option<String>,
        cached: Option<Vec<u8>>,
    ) -> Result<Crosswalk, CrosswalkError> {
        match Crosswalk::from_json(&bytes) {
            Ok(index) => self.stored(index, &bytes, etag.as_deref()).await,
            Err(error) => {
                tracing::warn!(%error, "the downloaded anime-lists dataset does not decode");
                Self::previous(cached, error)
            }
        }
    }

    /// Write an accepted body together with its ETag.
    async fn stored(
        &self,
        index: Crosswalk,
        bytes: &[u8],
        etag: Option<&str>,
    ) -> Result<Crosswalk, CrosswalkError> {
        self.store(bytes, etag).await?;
        tracing::info!(
            entries = index.len(),
            bytes = bytes.len(),
            "downloaded the anime-lists crosswalk"
        );
        Ok(index)
    }

    /// Parse the copy a `304` refers to.
    fn unchanged(cached: Option<Vec<u8>>) -> Result<Crosswalk, CrosswalkError> {
        let Some(bytes) = cached else {
            return Err(CrosswalkError::UnchangedWithoutCopy);
        };
        let index = Crosswalk::from_json(&bytes)?;
        tracing::info!(
            entries = index.len(),
            "anime-lists answered 304; the copy is current"
        );
        Ok(index)
    }

    /// Use the copy on disk after a failed download.
    fn previous(
        cached: Option<Vec<u8>>,
        error: CrosswalkError,
    ) -> Result<Crosswalk, CrosswalkError> {
        let Some(bytes) = cached else {
            return Err(error);
        };
        match Crosswalk::from_json(&bytes) {
            Ok(index) => {
                tracing::warn!(
                    %error,
                    entries = index.len(),
                    "using the previous anime-lists copy"
                );
                Ok(index)
            }
            Err(cached_error) => {
                tracing::warn!(
                    %cached_error,
                    %error,
                    "the previous anime-lists copy does not decode"
                );
                Err(error)
            }
        }
    }

    /// Send the conditional request and read the body.
    async fn download(&self, etag: Option<&str>) -> Result<Downloaded, CrosswalkError> {
        let mut request = self.http.get(&self.url).header(ACCEPT, "application/json");
        if let Some(etag) = etag {
            request = request.header(IF_NONE_MATCH, etag);
        }
        let response = request
            .send()
            .await
            .map_err(|error| CrosswalkError::Transport(error.without_url().to_string()))?;
        let status = response.status();
        if status == StatusCode::NOT_MODIFIED {
            return Ok(Downloaded::Unchanged);
        }
        if !status.is_success() {
            let body = response.text().await.unwrap_or_default();
            return Err(CrosswalkError::Http {
                status: status.as_u16(),
                message: body.chars().take(ERROR_BODY_CHARS).collect(),
            });
        }
        let etag = etag_of(response.headers());
        let bytes = response
            .bytes()
            .await
            .map_err(|error| CrosswalkError::Transport(error.without_url().to_string()))?
            .to_vec();
        Ok(Downloaded::Body { bytes, etag })
    }

    /// Write the body and the ETag that validates it.
    async fn store(&self, bytes: &[u8], etag: Option<&str>) -> Result<(), CrosswalkError> {
        tokio::fs::create_dir_all(&self.dir).await?;
        write_atomic(&self.copy_path(), bytes)?;
        match etag {
            Some(etag) => write_atomic(&self.etag_path(), etag.as_bytes())?,
            None => remove_optional(&self.etag_path()).await?,
        }
        Ok(())
    }

    /// The last `ETag`, when it is readable and not blank.
    async fn read_etag(&self) -> Option<String> {
        let path = self.etag_path();
        let bytes = match tokio::fs::read(&path).await {
            Ok(bytes) => bytes,
            Err(error) if error.kind() == std::io::ErrorKind::NotFound => return None,
            Err(error) => {
                tracing::warn!(path = %path.display(), %error, "cannot read the anime-lists ETag");
                return None;
            }
        };
        let etag = String::from_utf8(bytes).ok()?;
        let etag = etag.trim();
        (!etag.is_empty()).then(|| etag.to_owned())
    }

    fn etag_path(&self) -> PathBuf {
        self.dir.join(ETAG_FILE_NAME)
    }
}

/// What one conditional request produced.
enum Downloaded {
    /// `304 Not Modified`: the copy and its ETag are still current.
    Unchanged,
    /// A full body and the ETag that came with it.
    Body {
        bytes: Vec<u8>,
        etag: Option<String>,
    },
}

/// The response's `ETag`, when it is a valid header string.
fn etag_of(headers: &HeaderMap) -> Option<String> {
    headers
        .get(ETAG)
        .and_then(|value| value.to_str().ok())
        .map(str::to_owned)
}

/// Read a file, treating an absent one as `None`.
async fn read_optional(path: &Path) -> Result<Option<Vec<u8>>, std::io::Error> {
    match tokio::fs::read(path).await {
        Ok(bytes) => Ok(Some(bytes)),
        Err(error) if error.kind() == std::io::ErrorKind::NotFound => Ok(None),
        Err(error) => Err(error),
    }
}

/// Remove a file, treating an absent one as already removed.
async fn remove_optional(path: &Path) -> Result<(), std::io::Error> {
    match tokio::fs::remove_file(path).await {
        Ok(()) => Ok(()),
        Err(error) if error.kind() == std::io::ErrorKind::NotFound => Ok(()),
        Err(error) => Err(error),
    }
}

/// Replace a file through a temporary sibling, so a crash never leaves half a
/// dataset behind.
fn write_atomic(path: &Path, bytes: &[u8]) -> Result<(), std::io::Error> {
    let parent = path.parent().ok_or_else(|| {
        std::io::Error::new(
            std::io::ErrorKind::InvalidInput,
            "the anime-lists copy has no parent folder",
        )
    })?;
    let mut file = tempfile::NamedTempFile::new_in(parent)?;
    file.write_all(bytes)?;
    file.persist(path).map_err(|error| error.error)?;
    Ok(())
}
