//! The source roots and the path-to-release mapping.
//!
//! A filesystem event names an absolute path. The first component below a
//! watched root is the release (a top-level folder), except at the root
//! itself, where a loose video is its own release and a loose sidecar belongs
//! to the video whose stem it extends. [`Mapper`] applies the scanner's rule
//! through [`Scanner::release_path`], so the watcher and the scan stage agree
//! on what a release is.

use std::path::{Path, PathBuf};

use bakalibrary_engine::queue::ReleaseKey;
use bakalibrary_scan::Scanner;
use bakalibrary_store::records::SourceRootRecord;

use crate::error::WatchError;

/// One watched source root: the store id its releases hang under and the
/// absolute path on disk.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct SourceRoot {
    /// The store id of the root (`source_root.id`).
    pub id: i64,
    /// Absolute path of the source root.
    pub path: PathBuf,
}

impl SourceRoot {
    /// A watched root.
    #[must_use]
    pub fn new(id: i64, path: impl Into<PathBuf>) -> Self {
        Self {
            id,
            path: path.into(),
        }
    }
}

impl From<SourceRootRecord> for SourceRoot {
    fn from(record: SourceRootRecord) -> Self {
        Self::new(record.id, record.path)
    }
}

/// Maps event paths to the releases they change.
#[derive(Clone, Debug)]
pub struct Mapper {
    roots: Vec<SourceRoot>,
}

impl Mapper {
    /// A mapper over the roots. When roots nest, the longest matching one
    /// wins, so a root inside another root is still keyed correctly.
    #[must_use]
    pub fn new(mut roots: Vec<SourceRoot>) -> Self {
        roots.sort_by(|left, right| {
            right
                .path
                .components()
                .count()
                .cmp(&left.path.components().count())
                .then_with(|| left.path.cmp(&right.path))
        });
        Self { roots }
    }

    /// The roots, longest first.
    #[must_use]
    pub fn roots(&self) -> &[SourceRoot] {
        &self.roots
    }

    /// The root that contains `path`, if any.
    #[must_use]
    pub fn root_for(&self, path: &Path) -> Option<&SourceRoot> {
        self.roots.iter().find(|root| path.starts_with(&root.path))
    }

    /// The release a path belongs to, existing or not.
    ///
    /// `None` means the path is outside every root, ignored by the scan globs,
    /// or a stray root file no video owns.
    ///
    /// # Errors
    ///
    /// The root cannot be read, or a root-level entry cannot be resolved.
    pub fn key(&self, path: &Path) -> Result<Option<ReleaseKey>, WatchError> {
        let Some(root) = self.root_for(path) else {
            return Ok(None);
        };
        let Ok(rel_path) = path.strip_prefix(&root.path) else {
            return Ok(None);
        };
        if rel_path.as_os_str().is_empty() {
            return Ok(None);
        }
        let release = Scanner::new(&root.path)
            .release_path(rel_path)
            .map_err(|source| WatchError::Scan {
                path: path.to_path_buf(),
                source,
            })?;
        Ok(release.map(|rel_path| ReleaseKey::new(root.id, rel_path)))
    }
}
