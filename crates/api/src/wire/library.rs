//! The output tree as Jellyfin sees it, from the manifest.

use serde::Serialize;

/// One owned output path.
/// @openapi
#[derive(Clone, Debug, PartialEq, Eq, Serialize)]
pub struct LibraryEntryView {
    /// Path relative to the output root; the four library folders are the
    /// first segment, so a client can group the tree from these values.
    pub path: String,
    /// `dir`, `symlink`, `nfo` or `image`.
    pub kind: String,
    /// Symlink target, or the content hash of an NFO or image.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub target_or_hash: Option<String>,
    /// The release that owns the path; absent for the fallback-font folder.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub release_id: Option<i64>,
}

/// One release that contributes to the library.
/// @openapi
#[derive(Clone, Debug, PartialEq, Eq, Serialize)]
pub struct LibraryReleaseView {
    /// Store id.
    pub id: i64,
    /// Path relative to its source root.
    pub rel_path: String,
    /// Pipeline state.
    pub state: String,
}

/// The output tree and the releases it comes from.
/// @openapi
#[derive(Clone, Debug, PartialEq, Eq, Serialize)]
pub struct LibraryView {
    /// Absolute output root.
    pub output: String,
    /// Every owned path, ordered.
    pub entries: Vec<LibraryEntryView>,
    /// Every release the store knows, so a path's owner has a name.
    pub releases: Vec<LibraryReleaseView>,
}
