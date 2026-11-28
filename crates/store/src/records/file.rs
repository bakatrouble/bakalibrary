//! One file inside a release (`file`), including its association to a video.

use bakalibrary_schema::FileRole;
use serde::{Deserialize, Serialize};
use serde_json::Value as Json;
use time::OffsetDateTime;

/// A file as one scan found it, before the store assigns an id.
///
/// [`FileRepo::replace`](crate::repos::FileRepo::replace) takes these and
/// returns the stored [`FileRecord`] rows.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct FileScan {
    /// Path relative to the source root.
    pub rel_path: String,
    /// Inode number at this scan.
    pub inode: u64,
    /// File size in bytes at this scan.
    pub size: u64,
    /// Modification time at this scan.
    pub mtime: OffsetDateTime,
    /// What the file is: video, sidecar, font, extra, image or ignored.
    pub role: FileRole,
    /// Parser output for this file.
    pub parsed: Json,
}

/// One file row. Inode, size and mtime are the snapshot used to carry rows
/// across a release rename; the parsed value and the episode key are output
/// of the parser. `video_id` is set for a sidecar that belongs to a video in
/// the same release.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct FileRecord {
    /// Store-assigned row id.
    pub id: i64,
    /// The release that owns the file.
    pub release_id: i64,
    /// Path relative to the source root.
    pub rel_path: String,
    /// Inode number at the last scan.
    pub inode: i64,
    /// File size in bytes at the last scan.
    pub size: i64,
    /// Modification time at the last scan.
    pub mtime: OffsetDateTime,
    /// What the file is: video, sidecar, font, extra, image or ignored.
    pub role: FileRole,
    /// Parser output for this file.
    pub parsed: Json,
    /// The video a sidecar belongs to; `None` for a video and for an orphan
    /// sidecar.
    pub video_id: Option<i64>,
    /// Episode key the file maps to, in the schema crate's text form.
    pub episode_key: Option<String>,
    /// Jellyfin name of a linked sidecar (`<stem>.<title>.<lang>.ass`).
    pub sidecar_name: Option<String>,
}
