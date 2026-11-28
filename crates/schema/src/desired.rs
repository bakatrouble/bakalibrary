//! One entry of the desired output tree.
//!
//! The layout stage builds a list of [`DesiredEntry`] values: the folders it
//! owns, the symlinks to the source files, the NFO documents and the artwork
//! downloads. The sync stage diffs that list against the manifest (PLAN
//! section 5.7). Nothing here touches the disk, and a path is always relative
//! to the output root with `/` separators, so a tree can be compared and
//! stored without resolving it.

use serde::{Deserialize, Serialize};

/// What bakalibrary writes at a [`DesiredEntry`] path.
///
/// The variants match the manifest's `entry_kind` text. An NFO and an image
/// carry their content with them, so the sync stage needs no second lookup and
/// hashes exactly the bytes it would write.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case", tag = "kind")]
pub enum DesiredContent {
    /// A folder the library needs; its parents are implied.
    Directory,
    /// A symlink to an absolute source path.
    Symlink {
        /// The absolute path the link points at.
        target: String,
    },
    /// An NFO document; `xml` is the whole file, declaration included.
    Nfo {
        /// The document, ready to write.
        xml: String,
    },
    /// An image downloaded from `url`.
    Image {
        /// The provider URL of the artwork.
        url: String,
    },
}

/// One path in the desired tree and what it holds.
///
/// The path is the identity: two entries with one path describe one output
/// file. [`DesiredContent`] gives the manifest its kind and the value the sync
/// stage compares (a link target, or an NFO or image hash).
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct DesiredEntry {
    /// Path relative to the output root, with `/` separators.
    pub path: String,
    /// What is written at that path.
    pub content: DesiredContent,
}

impl DesiredEntry {
    /// A folder the layout owns.
    #[must_use]
    pub fn directory(path: impl Into<String>) -> Self {
        Self {
            path: path.into(),
            content: DesiredContent::Directory,
        }
    }

    /// A symlink to an absolute source path.
    #[must_use]
    pub fn symlink(path: impl Into<String>, target: impl Into<String>) -> Self {
        Self {
            path: path.into(),
            content: DesiredContent::Symlink {
                target: target.into(),
            },
        }
    }

    /// An NFO document.
    #[must_use]
    pub fn nfo(path: impl Into<String>, xml: impl Into<String>) -> Self {
        Self {
            path: path.into(),
            content: DesiredContent::Nfo { xml: xml.into() },
        }
    }

    /// An artwork download.
    #[must_use]
    pub fn image(path: impl Into<String>, url: impl Into<String>) -> Self {
        Self {
            path: path.into(),
            content: DesiredContent::Image { url: url.into() },
        }
    }
}
