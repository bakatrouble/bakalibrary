//! Carrying a release across a folder rename.
//!
//! The debouncer pairs `MOVED_FROM` and `MOVED_TO`, so the watcher knows the
//! old and the new path of one folder. The release row keeps its id when it
//! moves, so its match, state and manifest rows follow without a search. The
//! stored files are checked against the moved tree by inode and size first: a
//! folder that was replaced rather than renamed is a different release and
//! must be matched again.

use std::fs;
use std::path::Path;

use bakalibrary_engine::queue::ReleaseKey;
use bakalibrary_store::Store;
use bakalibrary_store::records::FileRecord;
use tracing::debug;

use crate::error::WatchError;
use crate::mapping::SourceRoot;

/// Move the release at `from` to `to` when the moved tree is the same files.
///
/// Returns whether the row moved. `false` means the caller marks both paths
/// dirty: either there is no stored release at `from`, the path is in another
/// root, or a stored file no longer matches the new tree by inode and size.
///
/// # Errors
///
/// A store read or write failed.
pub async fn carry_rename(
    store: &Store,
    roots: &[SourceRoot],
    from: &ReleaseKey,
    to: &ReleaseKey,
) -> Result<bool, WatchError> {
    if from.root_id != to.root_id || from == to {
        return Ok(false);
    }
    let Some(root) = roots.iter().find(|root| root.id == from.root_id) else {
        return Ok(false);
    };
    let Some(release) = store.releases.find(from.root_id, &from.rel_path).await? else {
        return Ok(false);
    };
    let files = store.files.list(release.id).await?;
    if !same_files(&root.path, &files, &from.rel_path, &to.rel_path) {
        debug!(
            from = %from.rel_path,
            to = %to.rel_path,
            "renamed folder does not hold the stored files; not carrying the release"
        );
        return Ok(false);
    }
    Ok(store
        .releases
        .move_to(from.root_id, &from.rel_path, &to.rel_path)
        .await?
        .is_some())
}

/// True when every stored file that belongs to the folder is present under the
/// new path with the same inode and size.
fn same_files(root: &Path, files: &[FileRecord], from: &str, to: &str) -> bool {
    files.iter().all(|file| {
        let Some(rekeyed) = rekey(&file.rel_path, from, to) else {
            // A loose release's sidecars keep their own root-level names; the
            // next scan replaces those rows.
            return true;
        };
        let Ok(metadata) = fs::symlink_metadata(root.join(&rekeyed)) else {
            return false;
        };
        u64::try_from(file.inode).ok() == Some(inode(&metadata))
            && u64::try_from(file.size).ok() == Some(metadata.len())
    })
}

#[cfg(unix)]
fn inode(metadata: &fs::Metadata) -> u64 {
    use std::os::unix::fs::MetadataExt as _;

    metadata.ino()
}

#[cfg(not(unix))]
const fn inode(_metadata: &fs::Metadata) -> u64 {
    // Without an inode the size check still rejects a replaced file; the
    // platform cannot do better here.
    0
}

/// A file path inside the release at `from`, rewritten under `to`.
fn rekey(rel_path: &str, from: &str, to: &str) -> Option<String> {
    if rel_path == from {
        return Some(to.to_owned());
    }
    let rest = rel_path.strip_prefix(from)?.strip_prefix('/')?;
    Some(format!("{to}/{rest}"))
}
