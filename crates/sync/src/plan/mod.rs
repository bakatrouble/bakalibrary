//! Diff the desired tree against the manifest.
//!
//! The unit of reconcile is the whole library: every planned release
//! contributes its entries, and one diff decides what to create, retarget or
//! remove. Doing it per release would let one release remove a folder another
//! still links into and would make shared `tvshow.nfo`/`season.nfo` files
//! depend on run order. A release whose rows must be left alone (unmatched,
//! review, or skipped for missing metadata) is simply absent from `planned`
//! and its rows are never removed.
//!
//! The diff reads the disk only to decide between "create" and "a foreign file
//! is in the way". A path the manifest does not record is never overwritten;
//! a row whose file no longer matches its recorded hash or target is never
//! deleted. Both become [`Conflict`]s in the returned plan.

use std::collections::{BTreeMap, BTreeSet};
use std::fmt;
use std::fmt::Write as _;
use std::path::Path;

use bakalibrary_schema::DesiredEntry;
use bakalibrary_store::records::{ManifestEntry, ManifestEntryKind};

use crate::entry::{ArtworkSource, Content};
use crate::error::SyncError;

mod diff;

/// One planned release, or the global entries (the fallback-font folder).
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Contribution {
    /// The owning release; `None` for a global entry.
    pub release_id: Option<i64>,
    /// The paths the release wants.
    pub entries: Vec<DesiredEntry>,
}

impl Contribution {
    /// The entries one release wants.
    #[must_use]
    pub fn release(release_id: i64, entries: Vec<DesiredEntry>) -> Self {
        Self {
            release_id: Some(release_id),
            entries,
        }
    }

    /// Entries owned by no release.
    #[must_use]
    pub fn global(entries: Vec<DesiredEntry>) -> Self {
        Self {
            release_id: None,
            entries,
        }
    }
}

/// What one path needs.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub enum Action {
    /// The path does not exist yet.
    Create,
    /// The path exists but holds another target or content.
    Retarget,
    /// The path is owned but no longer wanted.
    Remove,
}

impl Action {
    /// The word the plan text uses.
    #[must_use]
    pub const fn as_str(self) -> &'static str {
        match self {
            Self::Create => "create",
            Self::Retarget => "retarget",
            Self::Remove => "remove",
        }
    }
}

impl fmt::Display for Action {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        formatter.write_str(self.as_str())
    }
}

/// One path the apply step writes or removes.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Operation {
    /// Create, retarget or remove.
    pub action: Action,
    /// Path relative to the output root.
    pub path: String,
    /// The manifest kind.
    pub kind: ManifestEntryKind,
    /// The release the row is written with; `None` for a global entry.
    pub owner: Option<i64>,
    /// The new link target or content hash; for a removal, the recorded one.
    pub target_or_hash: Option<String>,
    pub(crate) content: Option<Content>,
}

impl Operation {
    /// The bytes an NFO or image write uses.
    #[must_use]
    pub fn bytes(&self) -> Option<&[u8]> {
        match &self.content {
            Some(Content::Bytes(bytes)) => Some(bytes),
            None | Some(Content::Directory | Content::Symlink(_)) => None,
        }
    }

    /// One line for the plan text.
    #[must_use]
    pub fn describe(&self) -> String {
        let mut line = format!("{} {} {}", self.action, kind_name(self.kind), self.path);
        if self.action != Action::Remove
            && let Some(Content::Symlink(target)) = &self.content
        {
            line.push_str(" -> ");
            line.push_str(target);
        }
        line
    }
}

/// Why one path was left alone.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum ConflictReason {
    /// The path is absolute, empty or uses `..`.
    UnsafePath,
    /// A symlink target that is not absolute.
    UnsafeTarget,
    /// Two releases wanted the path with different content.
    DuplicatePath,
    /// The disk holds a file the manifest does not record.
    ForeignFile,
    /// The row belongs to a release this run does not plan.
    ForeignOwner {
        /// The owner that keeps the row.
        owner: Option<i64>,
    },
    /// The disk no longer matches the row the manifest recorded.
    ChangedOnDisk,
    /// A recorded folder holds files and cannot be pruned.
    NotEmpty,
}

impl fmt::Display for ConflictReason {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::UnsafePath => formatter.write_str("path is not relative to the output root"),
            Self::UnsafeTarget => formatter.write_str("symlink target is not absolute"),
            Self::DuplicatePath => formatter.write_str("two releases want this path"),
            Self::ForeignFile => {
                formatter.write_str("a file the manifest does not own is in the way")
            }
            Self::ForeignOwner { owner: Some(id) } => {
                write!(formatter, "the path belongs to release {id}")
            }
            Self::ForeignOwner { owner: None } => formatter.write_str("the path is a global entry"),
            Self::ChangedOnDisk => {
                formatter.write_str("the file on disk no longer matches the manifest")
            }
            Self::NotEmpty => formatter.write_str("the folder is not empty"),
        }
    }
}

/// A path the plan left alone and why.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Conflict {
    /// Path relative to the output root.
    pub path: String,
    /// What stopped the operation.
    pub reason: ConflictReason,
}

impl Conflict {
    fn new(path: impl Into<String>, reason: ConflictReason) -> Self {
        Self {
            path: path.into(),
            reason,
        }
    }
}

impl fmt::Display for Conflict {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(formatter, "conflict {}: {}", self.path, self.reason)
    }
}

/// The operations one reconcile run needs.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Plan {
    operations: Vec<Operation>,
    conflicts: Vec<Conflict>,
}

impl Plan {
    /// Diff the contributions, the manifest and the disk.
    ///
    /// `planned` holds every release id whose rows this run may remove; rows
    /// of any other release are left alone. Rows owned by no release (an
    /// orphan after a release deletion, or a global entry) are always
    /// considered.
    ///
    /// # Errors
    ///
    /// The output root is not absolute, the disk cannot be read, a manifest
    /// row cannot be decoded as a path, or an image cannot be downloaded.
    pub async fn build(
        root: &Path,
        contributions: &[Contribution],
        manifest: &[ManifestEntry],
        planned: &BTreeSet<i64>,
        artwork: &dyn ArtworkSource,
    ) -> Result<Self, SyncError> {
        if !root.is_absolute() {
            return Err(SyncError::Root {
                path: root.to_path_buf(),
                reason: "must be an absolute path".to_owned(),
            });
        }
        if diff::metadata(root)?.is_some() && !root.is_dir() {
            return Err(SyncError::Root {
                path: root.to_path_buf(),
                reason: "is not a folder".to_owned(),
            });
        }

        let mut plan = Self::default();
        let desired = diff::desired_map(contributions, artwork, &mut plan.conflicts).await?;
        let manifest: BTreeMap<&str, &ManifestEntry> = manifest
            .iter()
            .map(|row| (row.path.as_str(), row))
            .collect();

        plan.writes(root, &desired.entries, &manifest, planned)?;
        plan.removals(root, &desired, &manifest, planned)?;
        plan.conflicts
            .sort_by(|left, right| left.path.cmp(&right.path));
        Ok(plan)
    }

    /// Every operation, writes first and removals deepest-first.
    #[must_use]
    pub fn operations(&self) -> &[Operation] {
        &self.operations
    }

    /// Every path left alone.
    #[must_use]
    pub fn conflicts(&self) -> &[Conflict] {
        &self.conflicts
    }

    /// True when the tree already matches.
    #[must_use]
    pub fn is_empty(&self) -> bool {
        self.operations.is_empty()
    }

    /// How many operations have this action.
    #[must_use]
    pub fn count(&self, action: Action) -> usize {
        self.operations
            .iter()
            .filter(|operation| operation.action == action)
            .count()
    }

    /// The plan as text: one line per operation and per conflict.
    #[must_use]
    pub fn render(&self) -> String {
        let mut text = format!(
            "{} operation{}: {} create, {} retarget, {} remove\n",
            self.operations.len(),
            if self.operations.len() == 1 { "" } else { "s" },
            self.count(Action::Create),
            self.count(Action::Retarget),
            self.count(Action::Remove)
        );
        for operation in &self.operations {
            text.push_str(&operation.describe());
            text.push('\n');
        }
        if !self.conflicts.is_empty() {
            let _ = writeln!(
                text,
                "{} conflict{}",
                self.conflicts.len(),
                if self.conflicts.len() == 1 { "" } else { "s" }
            );
            for conflict in &self.conflicts {
                let _ = writeln!(text, "{conflict}");
            }
        }
        text
    }
}

fn kind_name(kind: ManifestEntryKind) -> &'static str {
    match kind {
        ManifestEntryKind::Dir => "dir",
        ManifestEntryKind::Symlink => "symlink",
        ManifestEntryKind::Nfo => "nfo",
        ManifestEntryKind::Image => "image",
    }
}
