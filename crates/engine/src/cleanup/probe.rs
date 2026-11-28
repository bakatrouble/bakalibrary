//! The startup probe that proves the trash is reachable by `rename`.
//!
//! A matching `st_dev` is not enough: inside a container, two bind mounts of
//! the same filesystem still refuse a rename with `EXDEV`. The only reliable
//! check is to rename a scratch folder from the source root into the trash and
//! back, which this module does for every root before the daemon enables
//! cleanup (PLAN section 5.11).

use std::path::Path;

use super::CleanupError;

/// The probe folder's name at the source root. The leading dot keeps the
/// scanner's `**/.*` ignore away from it.
fn probe_name() -> String {
    format!(".bakalibrary-probe-{}", std::process::id())
}

/// Rename a scratch folder from `root` into `trash` and back.
///
/// The trash folder is created when missing, so a configured path that does
/// not exist yet is fine. Any failure leaves cleanup off: the caller logs it
/// and disables the actions rather than finding out per item later.
///
/// # Errors
///
/// The trash cannot be created, a scratch folder cannot be made at the root,
/// or either rename fails (a different mount or a different bind mount).
pub fn probe(root: &Path, trash: &Path) -> Result<(), CleanupError> {
    std::fs::create_dir_all(trash).map_err(|source| CleanupError::Io {
        path: trash.to_path_buf(),
        source,
    })?;
    let name = probe_name();
    let source_path = root.join(&name);
    let destination = trash.join(&name);
    remove_scratch(&source_path)?;
    remove_scratch(&destination)?;
    std::fs::create_dir(&source_path).map_err(|source| CleanupError::Io {
        path: source_path.clone(),
        source,
    })?;
    if let Err(source) = std::fs::rename(&source_path, &destination) {
        let _ = std::fs::remove_dir(&source_path);
        return Err(CleanupError::Probe {
            root: root.to_path_buf(),
            trash: trash.to_path_buf(),
            source,
        });
    }
    if let Err(source) = std::fs::rename(&destination, &source_path) {
        return Err(CleanupError::Probe {
            root: root.to_path_buf(),
            trash: trash.to_path_buf(),
            source,
        });
    }
    remove_scratch(&source_path)?;
    Ok(())
}

/// Remove a leftover probe folder or file, if one is there.
fn remove_scratch(path: &Path) -> Result<(), CleanupError> {
    match std::fs::symlink_metadata(path) {
        Ok(metadata) if metadata.is_dir() => {
            std::fs::remove_dir_all(path).map_err(|source| CleanupError::Io {
                path: path.to_path_buf(),
                source,
            })
        }
        Ok(_) => std::fs::remove_file(path).map_err(|source| CleanupError::Io {
            path: path.to_path_buf(),
            source,
        }),
        Err(error) if error.kind() == std::io::ErrorKind::NotFound => Ok(()),
        Err(source) => Err(CleanupError::Io {
            path: path.to_path_buf(),
            source,
        }),
    }
}
