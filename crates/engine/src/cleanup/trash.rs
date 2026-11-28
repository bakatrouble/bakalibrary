//! Moving a path into the trash, restoring it and removing it for good.
//!
//! The trash folder is a plain sibling of the source roots on the same mount,
//! not the freedesktop trash: the service runs in a container under a service
//! uid, so that user's desktop trash would never show it (PLAN section 5.11).
//! Every move is one `rename`; nothing here follows a symlink.

use std::ffi::OsStr;
use std::path::{Component, Path, PathBuf};

use time::OffsetDateTime;

use super::CleanupError;

/// The one path component a cleanup request may name.
///
/// A release is a direct child of its source root, so anything with a folder
/// separator, an absolute root or a `..` is not a cleanup path.
pub(crate) fn direct_child(rel_path: &str) -> Result<&OsStr, CleanupError> {
    let path = Path::new(rel_path);
    let mut components = path.components();
    match (components.next(), components.next()) {
        (Some(Component::Normal(name)), None) => Ok(name),
        _ => Err(CleanupError::InvalidPath {
            rel_path: rel_path.to_owned(),
        }),
    }
}

/// Rename `source` into `trash` under a unique name and return that path.
///
/// The name is a timestamp and a hash of the source path, so a manual look in
/// the trash folder is ordered by time and two restores followed by two
/// trashes do not collide. The trash folder is created when missing.
///
/// # Errors
///
/// The trash cannot be created, the name cannot be found, or the rename fails
/// (a different mount, a permission problem).
pub fn move_to_trash(
    source: &Path,
    trash: &Path,
    now: OffsetDateTime,
) -> Result<PathBuf, CleanupError> {
    std::fs::create_dir_all(trash).map_err(|source_error| CleanupError::Io {
        path: trash.to_path_buf(),
        source: source_error,
    })?;
    let destination = unique_trash_path(source, trash, now)?;
    std::fs::rename(source, &destination).map_err(|source_error| CleanupError::Io {
        path: source.to_path_buf(),
        source: source_error,
    })?;
    Ok(destination)
}

/// Rename a trashed path back to its original home.
///
/// # Errors
///
/// [`CleanupError::Occupied`] when something exists at the original path, the
/// root is missing and is not recreated, or the rename fails.
pub fn restore(trash_path: &Path, original: &Path) -> Result<(), CleanupError> {
    match std::fs::symlink_metadata(original) {
        Ok(_) => {
            return Err(CleanupError::Occupied {
                path: original.to_path_buf(),
            });
        }
        Err(error) if error.kind() == std::io::ErrorKind::NotFound => {}
        Err(source) => {
            return Err(CleanupError::Io {
                path: original.to_path_buf(),
                source,
            });
        }
    }
    let Some(parent) = original.parent() else {
        return Err(CleanupError::InvalidPath {
            rel_path: original.display().to_string(),
        });
    };
    let root = std::fs::metadata(parent).map_err(|source| CleanupError::Io {
        path: parent.to_path_buf(),
        source,
    })?;
    if !root.is_dir() {
        return Err(CleanupError::Io {
            path: parent.to_path_buf(),
            source: std::io::Error::from(std::io::ErrorKind::NotADirectory),
        });
    }
    std::fs::rename(trash_path, original).map_err(|source| CleanupError::Io {
        path: trash_path.to_path_buf(),
        source,
    })
}

/// Remove a trashed path for good.
///
/// `remove_dir_all` does not follow symlinks out of the folder, which is what
/// the plan requires. A path that is already gone is not an error: a repeated
/// purge stays idempotent.
///
/// # Errors
///
/// The path exists but cannot be removed.
pub fn remove(trash_path: &Path) -> Result<(), CleanupError> {
    match std::fs::symlink_metadata(trash_path) {
        Ok(metadata) if metadata.is_dir() => {
            std::fs::remove_dir_all(trash_path).map_err(|source| CleanupError::Io {
                path: trash_path.to_path_buf(),
                source,
            })
        }
        Ok(_) => std::fs::remove_file(trash_path).map_err(|source| CleanupError::Io {
            path: trash_path.to_path_buf(),
            source,
        }),
        Err(error) if error.kind() == std::io::ErrorKind::NotFound => Ok(()),
        Err(source) => Err(CleanupError::Io {
            path: trash_path.to_path_buf(),
            source,
        }),
    }
}

/// A free path inside the trash for `source`.
fn unique_trash_path(
    source: &Path,
    trash: &Path,
    now: OffsetDateTime,
) -> Result<PathBuf, CleanupError> {
    let digest = blake3::hash(source.as_os_str().as_encoded_bytes());
    let stamp = now.unix_timestamp();
    let short = &digest.to_hex()[..12];
    let base = format!("{stamp}-{short}");
    let mut candidate = trash.join(&base);
    let mut attempt = 0_u32;
    while std::fs::symlink_metadata(&candidate).is_ok() {
        attempt += 1;
        if attempt > 1_000 {
            return Err(CleanupError::Io {
                path: candidate,
                source: std::io::Error::from(std::io::ErrorKind::AlreadyExists),
            });
        }
        candidate = trash.join(format!("{base}-{attempt}"));
    }
    Ok(candidate)
}
