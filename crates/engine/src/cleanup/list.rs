//! Building the cleanup list from a fresh scan of every source root.

use std::path::{Path, PathBuf};

use bakalibrary_scan::{IgnoreGlobs, ReleaseKind, Scanner};
use bakalibrary_store::Store;
use time::OffsetDateTime;

use super::row::{Assessment, Blocker};
use super::{CleanupList, CleanupRow, CleanupSettings};
use crate::error::EngineError;

/// Build the list for `settings` at `now`.
///
/// One scan per root feeds both the folder rows and the loose files, so the
/// list and the conditions the page shows come from the same read. A root
/// that cannot be read fails the whole list: the page would otherwise hide a
/// mount that went away.
pub(crate) async fn build(
    store: &Store,
    settings: &CleanupSettings,
    now: OffsetDateTime,
) -> Result<CleanupList, EngineError> {
    let matcher = IgnoreGlobs::default().matcher()?;
    let assessment = Assessment {
        settings,
        matcher: &matcher,
        now,
    };
    let mut rows = Vec::new();
    for root in store.sources.list().await? {
        let root_path = PathBuf::from(&root.path);
        let scanner = Scanner::new(&root_path);
        let scan = scanner.scan()?;
        for release in &scan.releases {
            if release.kind != ReleaseKind::Directory {
                continue;
            }
            let keep = keep(store, &release.rel_path).await?;
            let Some(modified) = modified(&root_path.join(&release.rel_path)) else {
                continue;
            };
            if let Ok(row) = assessment.folder(root.id, &root_path, release, modified, keep) {
                rows.push(row);
            }
        }
        for file in &scan.loose {
            if let Ok(row) = assessment.loose(root.id, &root_path, file) {
                rows.push(row);
            }
        }
    }
    rows.sort_by(|left, right| {
        left.root
            .cmp(&right.root)
            .then_with(|| left.rel_path.cmp(&right.rel_path))
    });
    Ok(CleanupList {
        enabled: settings.enabled,
        min_age: settings.min_age,
        rows,
    })
}

/// The mtime of one folder, or `None` when it vanished after the scan.
fn modified(path: &Path) -> Option<OffsetDateTime> {
    let metadata = std::fs::symlink_metadata(path).ok()?;
    let modified = metadata.modified().ok()?;
    Some(OffsetDateTime::from(modified))
}

/// Whether the effective override keeps this release out of the list.
pub(crate) async fn keep(store: &Store, rel_path: &str) -> Result<bool, EngineError> {
    let Some(record) = store.overrides.resolve(rel_path).await? else {
        return Ok(false);
    };
    record
        .decoded_payload()
        .map(|payload| payload.keep)
        .map_err(|error| EngineError::Override {
            release: rel_path.to_owned(),
            reason: error.to_string(),
        })
}

/// The row assessment one action reuses, with the newest folder mtime.
pub(crate) fn assess_folder(
    assessment: &Assessment<'_>,
    root_id: i64,
    root: &Path,
    release: &bakalibrary_scan::Release,
    keep: bool,
) -> Result<CleanupRow, Blocker> {
    let modified = modified(&root.join(&release.rel_path)).ok_or(Blocker::Missing)?;
    assessment.folder(root_id, root, release, modified, keep)
}
