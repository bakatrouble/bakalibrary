//! Turning a fresh scan into a cleanup row, and the checks an action runs
//! again before it moves anything.

use std::path::Path;

use bakalibrary_scan::{Release, ReleaseKind, ScannedFile};
use bakalibrary_schema::FileRole;
use bakalibrary_store::records::state::CleanupReason;
use time::OffsetDateTime;

use super::{CleanupFile, CleanupKind, CleanupRoleCount, CleanupRow, CleanupSettings};
use bakalibrary_scan::ignore::IgnoreMatcher;

/// The role order the page shows.
const ROLE_ORDER: [FileRole; 7] = [
    FileRole::Video,
    FileRole::Subtitle,
    FileRole::Audio,
    FileRole::Font,
    FileRole::Extra,
    FileRole::Image,
    FileRole::Ignored,
];

/// Why one path is not offered for cleanup.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Blocker {
    /// The folder now holds a video, extras included.
    Video,
    /// A partial-download marker is still in the folder.
    Markers,
    /// An override marks the folder `keep`.
    Kept,
    /// The path changed inside `cleanup.min_age`.
    NotQuiet,
    /// The path vanished after the scan.
    Missing,
}

impl Blocker {
    /// The sentence the Trash action reports for a refreshed row.
    pub(crate) const fn reason(self) -> &'static str {
        match self {
            Self::Video => "the folder now holds a video",
            Self::Markers => "the folder holds an unfinished download",
            Self::Kept => "an override keeps this folder",
            Self::NotQuiet => "the folder changed inside the minimum age",
            Self::Missing => "the path no longer exists",
        }
    }
}

/// The settings and clock one assessment reads.
pub(crate) struct Assessment<'a> {
    /// The cleanup settings.
    pub(crate) settings: &'a CleanupSettings,
    /// The ignore globs the scan applied.
    pub(crate) matcher: &'a IgnoreMatcher,
    /// The moment the list or action runs.
    pub(crate) now: OffsetDateTime,
}

impl Assessment<'_> {
    /// One folder release, or why it is not offered.
    ///
    /// `modified` is the folder's own mtime, which makes an empty folder's
    /// last change visible; `keep` is the effective override's `keep`.
    pub(crate) fn folder(
        &self,
        root_id: i64,
        root: &Path,
        release: &Release,
        modified: OffsetDateTime,
        keep: bool,
    ) -> Result<CleanupRow, Blocker> {
        if release.kind != ReleaseKind::Directory {
            return Err(Blocker::Video);
        }
        if release.has_video() {
            return Err(Blocker::Video);
        }
        if release.files.iter().any(|file| is_marker(&file.rel_path)) {
            return Err(Blocker::Markers);
        }
        if keep {
            return Err(Blocker::Kept);
        }
        let last_changed = release
            .files
            .iter()
            .map(|file| file.snapshot.mtime)
            .fold(modified, OffsetDateTime::max);
        if self.now - last_changed < self.settings.min_age {
            return Err(Blocker::NotQuiet);
        }
        Ok(row(
            root_id,
            root,
            &release.rel_path,
            CleanupKind::Folder,
            folder_reason(release, self.matcher),
            true,
            last_changed,
            files(&release.files),
        ))
    }

    /// One loose root file, or why it is not offered.
    ///
    /// An unknown or image file is shown but never selectable, so it is not
    /// subject to `min_age`: it is information, not an action. A sidecar a
    /// torrent wrote before its video is left quiet first.
    pub(crate) fn loose(
        &self,
        root_id: i64,
        root: &Path,
        file: &ScannedFile,
    ) -> Result<CleanupRow, Blocker> {
        let selectable = is_sidecar(file.role);
        if selectable && self.now - file.snapshot.mtime < self.settings.min_age {
            return Err(Blocker::NotQuiet);
        }
        let reason = if selectable {
            CleanupReason::LooseSidecar
        } else {
            CleanupReason::IgnoredFilesOnly
        };
        Ok(row(
            root_id,
            root,
            &file.rel_path,
            CleanupKind::Loose,
            reason,
            selectable,
            file.snapshot.mtime,
            files(std::slice::from_ref(file)),
        ))
    }
}

/// The page's file tree, from the scan.
fn files(scanned: &[ScannedFile]) -> Vec<CleanupFile> {
    scanned
        .iter()
        .map(|file| CleanupFile {
            rel_path: file.rel_path.clone(),
            role: file.role,
            size: file.snapshot.size,
            mtime: file.snapshot.mtime,
        })
        .collect()
}

/// Build one row from the pieces both kinds share.
#[allow(
    clippy::too_many_arguments,
    reason = "one private constructor called twice with the same fixed shape; a builder would not be clearer"
)]
fn row(
    root_id: i64,
    root: &Path,
    rel_path: &str,
    kind: CleanupKind,
    reason: CleanupReason,
    selectable: bool,
    last_changed: OffsetDateTime,
    files: Vec<CleanupFile>,
) -> CleanupRow {
    let size = files
        .iter()
        .fold(0_u64, |total, file| total.saturating_add(file.size));
    let file_count = files.len();
    let fingerprint = fingerprint(rel_path, &files);
    CleanupRow {
        root_id,
        root: root.to_path_buf(),
        rel_path: rel_path.to_owned(),
        kind,
        reason,
        selectable,
        size,
        file_count,
        roles: role_counts(&files),
        last_changed,
        fingerprint,
        files,
    }
}

/// Why a video-less folder qualifies.
///
/// A folder holding only files an ignore glob matched is `ignored_files_only`;
/// anything else left is the release's own metadata (`sidecars only`). An
/// empty folder is its own reason.
fn folder_reason(release: &Release, matcher: &IgnoreMatcher) -> CleanupReason {
    if release.files.is_empty() {
        return CleanupReason::Empty;
    }
    let only_ignored = release.files.iter().all(|file| {
        file.role == FileRole::Ignored && matcher.is_ignored(Path::new(&file.rel_path))
    });
    if only_ignored {
        CleanupReason::IgnoredFilesOnly
    } else {
        CleanupReason::SidecarsOnly
    }
}

/// True for the partial-download markers the plan names.
fn is_marker(rel_path: &str) -> bool {
    let parts = Path::new(rel_path)
        .extension()
        .and_then(|extension| extension.to_str())
        .is_some_and(|extension| extension.eq_ignore_ascii_case("parts"));
    parts || rel_path.to_ascii_lowercase().ends_with(".!qb")
}

/// True for the roles a loose root file may be trashed for.
const fn is_sidecar(role: FileRole) -> bool {
    matches!(role, FileRole::Subtitle | FileRole::Audio | FileRole::Font)
}

fn role_counts(files: &[CleanupFile]) -> Vec<CleanupRoleCount> {
    ROLE_ORDER
        .iter()
        .filter_map(|role| {
            let count = files.iter().filter(|file| file.role == *role).count();
            (count > 0).then_some(CleanupRoleCount { role: *role, count })
        })
        .collect()
}

/// A hash of every path, size and mtime the UI showed.
///
/// The row's path is part of the input, so two empty folders do not share a
/// value; a file that appeared, grew or was rewritten changes it.
fn fingerprint(rel_path: &str, files: &[CleanupFile]) -> String {
    let mut hasher = blake3::Hasher::new();
    hasher.update(b"bakalibrary-cleanup-v1\0");
    hasher.update(rel_path.as_bytes());
    hasher.update(b"\0");
    for file in files {
        hasher.update(file.rel_path.as_bytes());
        hasher.update(b"\0");
        hasher.update(file.size.to_string().as_bytes());
        hasher.update(b"\0");
        hasher.update(file.mtime.unix_timestamp_nanos().to_string().as_bytes());
        hasher.update(b"\n");
    }
    format!("blake3:{}", hasher.finalize().to_hex())
}
