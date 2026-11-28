//! Write one plan to the output tree.
//!
//! A symlink is written under a temporary name in the target's folder and
//! renamed into place, and an NFO or image is written through
//! `tempfile::NamedTempFile::persist`, so Jellyfin never sees a half-written
//! file. Every write is followed by its manifest row, so a crash mid-batch
//! leaves a manifest that still describes the files that exist. A path that
//! changed on disk after the plan was made is skipped, not overwritten.

use std::fs;
use std::io::{ErrorKind, Write};
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicU64, Ordering};

use bakalibrary_store::records::ManifestEntry;
use bakalibrary_store::records::ManifestEntryKind;
use bakalibrary_store::repos::ManifestRepo;

use crate::entry::{Content, content_hash};
use crate::error::SyncError;
use crate::plan::{Action, Conflict, ConflictReason, Operation, Plan};

/// What one apply run did.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Applied {
    /// Writes that landed.
    pub written: usize,
    /// Paths that were deleted.
    pub removed: usize,
    /// Paths left alone after the plan was made.
    pub conflicts: Vec<Conflict>,
}

impl Applied {
    /// True when nothing was written or removed and nothing was skipped.
    #[must_use]
    pub fn is_noop(&self) -> bool {
        self.written == 0 && self.removed == 0 && self.conflicts.is_empty()
    }
}

/// Apply every operation, writing the manifest as it goes.
///
/// # Errors
///
/// The output root cannot be created, a filesystem operation fails, or a
/// manifest row cannot be written.
pub async fn apply(
    plan: &Plan,
    root: &Path,
    manifest: &ManifestRepo,
) -> Result<Applied, SyncError> {
    if !root.is_absolute() {
        return Err(SyncError::Root {
            path: root.to_path_buf(),
            reason: "must be an absolute path".to_owned(),
        });
    }
    fs::create_dir_all(root).map_err(|error| SyncError::io(root, error))?;

    let mut applied = Applied::default();
    for operation in plan.operations() {
        let outcome = match operation.action {
            Action::Create | Action::Retarget => write(operation, root, manifest).await?,
            Action::Remove => remove(operation, root, manifest).await?,
        };
        match outcome {
            Outcome::Done if operation.action == Action::Remove => applied.removed += 1,
            Outcome::Done => applied.written += 1,
            Outcome::Skipped(conflict) => applied.conflicts.push(conflict),
        }
    }
    tracing::info!(
        written = applied.written,
        removed = applied.removed,
        conflicts = applied.conflicts.len(),
        "reconciled the output tree"
    );
    Ok(applied)
}

enum Outcome {
    Done,
    Skipped(Conflict),
}

enum Prepared {
    Ready(PathBuf),
    Skipped(Conflict),
}

async fn write(
    operation: &Operation,
    root: &Path,
    manifest: &ManifestRepo,
) -> Result<Outcome, SyncError> {
    let Some(content) = &operation.content else {
        return Ok(Outcome::Skipped(Conflict {
            path: operation.path.clone(),
            reason: ConflictReason::ChangedOnDisk,
        }));
    };
    let abs = match prepare(operation, root)? {
        Prepared::Ready(abs) => abs,
        Prepared::Skipped(conflict) => return Ok(Outcome::Skipped(conflict)),
    };
    if operation.kind != ManifestEntryKind::Dir
        && manifest.get(&operation.path).await?.is_none()
        && metadata(&abs)?.is_some()
    {
        return Ok(Outcome::Skipped(Conflict {
            path: operation.path.clone(),
            reason: ConflictReason::ForeignFile,
        }));
    }
    match content {
        Content::Directory => {
            fs::create_dir_all(&abs).map_err(|error| SyncError::io(&abs, error))?;
        }
        Content::Symlink(target) => write_link(target, &abs)?,
        Content::Bytes(bytes) => write_file(bytes, &abs)?,
    }
    manifest.put(&row(operation)).await?;
    Ok(Outcome::Done)
}

async fn remove(
    operation: &Operation,
    root: &Path,
    manifest: &ManifestRepo,
) -> Result<Outcome, SyncError> {
    let abs = absolute(root, &operation.path)?;
    let Some(meta) = metadata(&abs)? else {
        drop_row(manifest, &operation.path).await?;
        return Ok(Outcome::Done);
    };
    if !matches_removal(operation, &abs, &meta) {
        return Ok(Outcome::Skipped(Conflict {
            path: operation.path.clone(),
            reason: ConflictReason::ChangedOnDisk,
        }));
    }
    match operation.kind {
        ManifestEntryKind::Dir => match fs::remove_dir(&abs) {
            Ok(()) => {}
            Err(error) if error.kind() == ErrorKind::DirectoryNotEmpty => {
                return Ok(Outcome::Skipped(Conflict {
                    path: operation.path.clone(),
                    reason: ConflictReason::NotEmpty,
                }));
            }
            Err(error) => return Err(SyncError::io(&abs, error)),
        },
        ManifestEntryKind::Symlink | ManifestEntryKind::Nfo | ManifestEntryKind::Image => {
            fs::remove_file(&abs).map_err(|error| SyncError::io(&abs, error))?;
        }
    }
    drop_row(manifest, &operation.path).await?;
    Ok(Outcome::Done)
}

/// Make every parent a real folder, and for a directory also the path itself.
///
/// A symlink in the ancestor chain is refused: writing through it would land
/// outside the tree the manifest describes.
fn prepare(operation: &Operation, root: &Path) -> Result<Prepared, SyncError> {
    let relative = crate::entry::checked_path(&operation.path).map_err(|()| SyncError::Root {
        path: root.to_path_buf(),
        reason: format!("{:?} is not a usable relative path", operation.path),
    })?;
    let include_self = operation.kind == ManifestEntryKind::Dir;
    let mut current = root.to_path_buf();
    let components: Vec<PathBuf> = relative
        .components()
        .map(|component| PathBuf::from(component.as_os_str()))
        .collect();
    let count = components.len();
    for (index, component) in components.into_iter().enumerate() {
        current.push(component);
        if index + 1 == count && !include_self {
            break;
        }
        match metadata(&current)? {
            None => fs::create_dir(&current).map_err(|error| SyncError::io(&current, error))?,
            Some(meta) if meta.is_dir() => {}
            Some(_) => {
                return Ok(Prepared::Skipped(Conflict {
                    path: operation.path.clone(),
                    reason: ConflictReason::ForeignFile,
                }));
            }
        }
    }
    Ok(Prepared::Ready(root.join(relative)))
}

fn matches_removal(operation: &Operation, abs: &Path, meta: &fs::Metadata) -> bool {
    match operation.kind {
        ManifestEntryKind::Dir => meta.is_dir(),
        ManifestEntryKind::Symlink => {
            meta.file_type().is_symlink()
                && fs::read_link(abs)
                    .map(|target| target.to_string_lossy().into_owned())
                    .ok()
                    == operation.target_or_hash
        }
        ManifestEntryKind::Nfo | ManifestEntryKind::Image => {
            meta.is_file()
                && fs::read(abs).map(|bytes| content_hash(&bytes)).ok() == operation.target_or_hash
        }
    }
}

fn write_link(target: &str, abs: &Path) -> Result<(), SyncError> {
    let parent = parent_of(abs);
    let temporary = temporary_name(parent)?;
    std::os::unix::fs::symlink(target, &temporary)
        .map_err(|error| SyncError::io(&temporary, error))?;
    match fs::rename(&temporary, abs) {
        Ok(()) => Ok(()),
        Err(error) => {
            let _ = fs::remove_file(&temporary);
            Err(SyncError::io(abs, error))
        }
    }
}

fn write_file(bytes: &[u8], abs: &Path) -> Result<(), SyncError> {
    let parent = parent_of(abs);
    let mut temporary =
        tempfile::NamedTempFile::new_in(parent).map_err(|error| SyncError::io(parent, error))?;
    temporary
        .write_all(bytes)
        .map_err(|error| SyncError::io(temporary.path(), error))?;
    temporary
        .as_file_mut()
        .sync_all()
        .map_err(|error| SyncError::io(temporary.path(), error))?;
    temporary
        .persist(abs)
        .map_err(|error| SyncError::io(abs, error.error))?;
    Ok(())
}

fn row(operation: &Operation) -> ManifestEntry {
    ManifestEntry {
        path: operation.path.clone(),
        entry_kind: operation.kind,
        target_or_hash: operation.target_or_hash.clone(),
        release_id: operation.owner,
    }
}

async fn drop_row(manifest: &ManifestRepo, path: &str) -> Result<(), SyncError> {
    manifest.delete(&[path.to_owned()]).await?;
    Ok(())
}

fn absolute(root: &Path, path: &str) -> Result<PathBuf, SyncError> {
    crate::entry::checked_path(path)
        .map(|relative| root.join(relative))
        .map_err(|()| SyncError::Root {
            path: root.to_path_buf(),
            reason: format!("{path:?} is not a usable relative path"),
        })
}

fn metadata(path: &Path) -> Result<Option<fs::Metadata>, SyncError> {
    match fs::symlink_metadata(path) {
        Ok(meta) => Ok(Some(meta)),
        Err(error) if error.kind() == ErrorKind::NotFound => Ok(None),
        Err(error) => Err(SyncError::io(path, error)),
    }
}

fn parent_of(path: &Path) -> &Path {
    path.parent().unwrap_or(path)
}

/// An unused temporary name in `parent`.
fn temporary_name(parent: &Path) -> Result<PathBuf, SyncError> {
    static COUNTER: AtomicU64 = AtomicU64::new(0);
    for _ in 0..32 {
        let value = COUNTER.fetch_add(1, Ordering::Relaxed);
        let candidate = parent.join(format!(".bakalibrary-link-{}-{value}", std::process::id()));
        match fs::symlink_metadata(&candidate) {
            Err(error) if error.kind() == ErrorKind::NotFound => return Ok(candidate),
            Ok(_) => {}
            Err(error) => return Err(SyncError::io(&candidate, error)),
        }
    }
    Err(SyncError::io(
        parent,
        std::io::Error::new(
            ErrorKind::AlreadyExists,
            "cannot find a free temporary symlink name",
        ),
    ))
}
