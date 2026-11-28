//! A full rescan: compare every release's stored snapshots with the tree.
//!
//! The startup, overflow, error and periodic paths all use this. It walks each
//! root once, compares the file set (path, size, mtime and inode) with the
//! stored rows, and returns the releases whose tree changed. It does not scan
//! a single release, and it does not clear a release whose folder is gone
//! while the whole root is missing: a dismounted source must not empty the
//! library.

use std::collections::{BTreeMap, BTreeSet};

use bakalibrary_engine::queue::ReleaseKey;
use bakalibrary_scan::{ScanError, ScannedFile, Scanner};
use bakalibrary_store::Store;
use bakalibrary_store::records::{FileRecord, ReleaseRecord};
use tracing::warn;

use crate::error::WatchError;
use crate::mapping::SourceRoot;

/// The releases under `root` whose tree no longer matches the store.
///
/// A root that is not a readable directory is skipped with a warning: the
/// stored releases are kept, so a mount that is briefly absent does not empty
/// the library. Any other scan failure is returned.
///
/// # Errors
///
/// The root could not be walked for a reason other than being absent, or a
/// store read failed.
pub async fn changed_releases(
    store: &Store,
    root: &SourceRoot,
) -> Result<Vec<ReleaseKey>, WatchError> {
    let scan = match Scanner::new(&root.path).scan() {
        Ok(scan) => scan,
        Err(ScanError::NotADirectory(path)) => {
            warn!(root = %path.display(), "source root is missing; keeping its releases");
            return Ok(Vec::new());
        }
        Err(source) => {
            return Err(WatchError::Scan {
                path: root.path.clone(),
                source,
            });
        }
    };
    let rows = store.releases.list_for_root(root.id).await?;
    let stored: BTreeMap<&str, &ReleaseRecord> = rows
        .iter()
        .map(|release| (release.rel_path.as_str(), release))
        .collect();
    let mut changed = Vec::new();
    let mut seen = BTreeSet::new();
    for release in &scan.releases {
        seen.insert(release.rel_path.as_str());
        match stored.get(release.rel_path.as_str()) {
            Some(row) => {
                let files = store.files.list(row.id).await?;
                if files_changed(&files, &release.files) {
                    changed.push(ReleaseKey::new(root.id, release.rel_path.clone()));
                }
            }
            None => changed.push(ReleaseKey::new(root.id, release.rel_path.clone())),
        }
    }
    for row in stored.values() {
        if !seen.contains(row.rel_path.as_str()) {
            changed.push(ReleaseKey::new(root.id, row.rel_path.clone()));
        }
    }
    Ok(changed)
}

/// True when the stored rows and the scan differ in membership or snapshot.
#[must_use]
pub fn files_changed(stored: &[FileRecord], scanned: &[ScannedFile]) -> bool {
    if stored.len() != scanned.len() {
        return true;
    }
    stored.iter().zip(scanned).any(|(row, file)| {
        row.rel_path != file.rel_path
            || u64::try_from(row.size).ok() != Some(file.snapshot.size)
            || u64::try_from(row.inode).ok() != Some(file.snapshot.inode)
            || row.mtime != file.snapshot.mtime
    })
}
