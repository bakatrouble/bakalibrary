//! Size, mtime and inode of one file, read at scan time.
//!
//! The snapshot carries file rows across a release rename: the same inode, size
//! and mtime means the same file. A changed size or mtime means the file is
//! still being written or was replaced, and the settle window applies.

use std::path::Path;

use time::OffsetDateTime;

use crate::error::ScanError;

/// The recorded state of one file.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Snapshot {
    /// File size in bytes.
    pub size: u64,
    /// Modification time, before the settle window is applied.
    pub mtime: OffsetDateTime,
    /// Inode number. Zero on platforms without one.
    pub inode: u64,
}

impl Snapshot {
    /// Read a snapshot from already-fetched metadata.
    pub fn read(metadata: &std::fs::Metadata, path: &Path) -> Result<Self, ScanError> {
        let modified = metadata.modified().map_err(|source| ScanError::Io {
            path: path.to_path_buf(),
            source,
        })?;
        Ok(Self {
            size: metadata.len(),
            mtime: OffsetDateTime::from(modified),
            inode: inode(metadata),
        })
    }

    /// True when the file grew, shrank or was rewritten since `other`.
    #[must_use]
    pub fn changed(&self, other: &Self) -> bool {
        self.size != other.size || self.mtime != other.mtime
    }

    /// True when the path now names a different file. The release rows must be
    /// re-keyed rather than reused when this is true.
    #[must_use]
    pub fn replaced(&self, other: &Self) -> bool {
        self.inode != other.inode
    }
}

#[cfg(unix)]
fn inode(metadata: &std::fs::Metadata) -> u64 {
    use std::os::unix::fs::MetadataExt;

    metadata.ino()
}

#[cfg(not(unix))]
const fn inode(_metadata: &std::fs::Metadata) -> u64 {
    0
}
