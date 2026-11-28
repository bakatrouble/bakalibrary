//! Resolve desired entries into the kind, target or hash the manifest records.
//!
//! An NFO is hashed from the bytes the layout wrote; an image is downloaded
//! through [`ArtworkSource`] and hashed, because the manifest stores one hash
//! for both and the plan has to know whether the existing file still matches
//! what Jellyfin should show. A symlink records its target and a folder
//! records neither.

use std::path::{Component, PathBuf};

use async_trait::async_trait;
use bakalibrary_schema::{DesiredContent, DesiredEntry};
use bakalibrary_store::records::ManifestEntryKind;

use crate::SyncError;

/// Where the plan gets artwork bytes from.
///
/// The binary backs this with the shared HTTP client (proxy settings
/// included); tests use a fixed map. A dry run still fetches, because the
/// hash is what decides between "unchanged" and "retarget", but it never
/// writes the file.
#[async_trait]
pub trait ArtworkSource: Send + Sync {
    /// The bytes of one image URL.
    ///
    /// # Errors
    ///
    /// The download failed or returned no usable body.
    async fn fetch(&self, url: &str) -> Result<Vec<u8>, SyncError>;
}

/// The BLAKE3 hex digest the manifest stores for a file.
#[must_use]
pub fn content_hash(bytes: &[u8]) -> String {
    blake3::hash(bytes).to_hex().to_string()
}

/// What the apply step writes at a path.
#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) enum Content {
    /// A folder; nothing is written beyond the directory itself.
    Directory,
    /// A symlink to an absolute source path.
    Symlink(String),
    /// The bytes of an NFO document or a downloaded image.
    Bytes(Vec<u8>),
}

/// One desired entry with its manifest values.
#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) struct Resolved {
    pub(crate) kind: ManifestEntryKind,
    pub(crate) target_or_hash: Option<String>,
    pub(crate) content: Content,
}

/// Resolve one desired entry; images are fetched here.
pub(crate) async fn resolve(
    entry: &DesiredEntry,
    artwork: &dyn ArtworkSource,
) -> Result<Resolved, SyncError> {
    let (kind, target_or_hash, content) = match &entry.content {
        DesiredContent::Directory => (ManifestEntryKind::Dir, None, Content::Directory),
        DesiredContent::Symlink { target } => {
            let kind = ManifestEntryKind::Symlink;
            (kind, Some(target.clone()), Content::Symlink(target.clone()))
        }
        DesiredContent::Nfo { xml } => {
            let bytes = xml.as_bytes().to_vec();
            let hash = content_hash(&bytes);
            (ManifestEntryKind::Nfo, Some(hash), Content::Bytes(bytes))
        }
        DesiredContent::Image { url } => {
            let bytes = artwork.fetch(url).await?;
            let hash = content_hash(&bytes);
            (ManifestEntryKind::Image, Some(hash), Content::Bytes(bytes))
        }
    };
    Ok(Resolved {
        kind,
        target_or_hash,
        content,
    })
}

/// Check that an output path is relative and stays under the root.
///
/// The layout writes `/`-separated paths with no empty, `.` or `..` component,
/// so this is the second line of defence for a stale manifest or a hand-built
/// entry.
pub(crate) fn checked_path(path: &str) -> Result<PathBuf, ()> {
    if path.is_empty() || path.contains('\0') {
        return Err(());
    }
    let mut checked = PathBuf::new();
    for component in path.split('/') {
        if component.is_empty() || component == "." || component == ".." {
            return Err(());
        }
        checked.push(component);
    }
    if checked
        .components()
        .any(|component| !matches!(component, Component::Normal(_)))
    {
        return Err(());
    }
    Ok(checked)
}
