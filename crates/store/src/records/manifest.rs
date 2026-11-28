//! One output path bakalibrary created (`manifest`).

use serde::{Deserialize, Serialize};

use super::state::ManifestEntryKind;

/// One owned path in the output tree. The path is the identity; the kind says
/// what to do on reconcile, and the target or hash says whether it matches
/// what the release now wants.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct ManifestEntry {
    /// Output path, relative to the output root.
    pub path: String,
    /// Folder, symlink, NFO or artwork.
    pub entry_kind: ManifestEntryKind,
    /// Symlink target, or the BLAKE3 hash of an NFO or image; a folder has
    /// neither.
    pub target_or_hash: Option<String>,
    /// The release that owns the entry; `None` for a global entry such as the
    /// fallback-font folder.
    pub release_id: Option<i64>,
}
