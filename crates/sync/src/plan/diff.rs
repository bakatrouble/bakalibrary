//! The diff half of the plan: the desired map, the writes and the removals.

use std::collections::{BTreeMap, BTreeSet};
use std::fs;
use std::io::ErrorKind;
use std::path::Path;

use bakalibrary_store::records::{ManifestEntry, ManifestEntryKind};

use crate::entry::{ArtworkSource, Resolved, checked_path, resolve};
use crate::error::SyncError;

use super::{Action, Conflict, ConflictReason, Contribution, Operation, Plan};

impl Plan {
    pub(super) fn writes(
        &mut self,
        root: &Path,
        desired: &BTreeMap<String, (Option<i64>, Resolved)>,
        manifest: &BTreeMap<&str, &ManifestEntry>,
        planned: &BTreeSet<i64>,
    ) -> Result<(), SyncError> {
        for (path, (owner, entry)) in desired {
            let abs = root.join(checked_path(path).map_err(|()| SyncError::Root {
                path: root.to_path_buf(),
                reason: format!("{path:?} is not a usable relative path"),
            })?);
            match manifest.get(path.as_str()) {
                Some(row) => {
                    let unchanged =
                        row.entry_kind == entry.kind && row.target_or_hash == entry.target_or_hash;
                    if unchanged {
                        continue;
                    }
                    if row.release_id.is_some_and(|id| !planned.contains(&id)) {
                        self.conflicts.push(Conflict::new(
                            path,
                            ConflictReason::ForeignOwner {
                                owner: row.release_id,
                            },
                        ));
                        continue;
                    }
                    self.push_write(Action::Retarget, path, *owner, entry);
                }
                None => match metadata(&abs)? {
                    Some(meta) if entry.kind == ManifestEntryKind::Dir && meta.is_dir() => {
                        self.push_write(Action::Create, path, *owner, entry);
                    }
                    Some(_) => self
                        .conflicts
                        .push(Conflict::new(path, ConflictReason::ForeignFile)),
                    None => self.push_write(Action::Create, path, *owner, entry),
                },
            }
        }
        Ok(())
    }

    fn push_write(&mut self, action: Action, path: &str, owner: Option<i64>, entry: &Resolved) {
        self.operations.push(Operation {
            action,
            path: path.to_owned(),
            kind: entry.kind,
            owner,
            target_or_hash: entry.target_or_hash.clone(),
            content: Some(entry.content.clone()),
        });
    }

    pub(super) fn removals(
        &mut self,
        root: &Path,
        desired: &Desired,
        manifest: &BTreeMap<&str, &ManifestEntry>,
        planned: &BTreeSet<i64>,
    ) -> Result<(), SyncError> {
        let mut removes = Vec::new();
        for row in manifest.values() {
            if desired.entries.contains_key(row.path.as_str())
                || desired.blocked.contains(row.path.as_str())
            {
                continue;
            }
            if row.release_id.is_some_and(|id| !planned.contains(&id)) {
                continue;
            }
            let Ok(relative) = checked_path(&row.path) else {
                self.conflicts
                    .push(Conflict::new(&row.path, ConflictReason::UnsafePath));
                continue;
            };
            let abs = root.join(relative);
            match metadata(&abs)? {
                None => removes.push(row),
                Some(meta) if removal_matches(row, &abs, &meta) => removes.push(row),
                Some(_) => self
                    .conflicts
                    .push(Conflict::new(&row.path, ConflictReason::ChangedOnDisk)),
            }
        }
        removes.sort_by(|left, right| right.path.cmp(&left.path));
        for row in removes {
            self.operations.push(Operation {
                action: Action::Remove,
                path: row.path.clone(),
                kind: row.entry_kind,
                owner: row.release_id,
                target_or_hash: row.target_or_hash.clone(),
                content: None,
            });
        }
        Ok(())
    }
}

/// Whether the file on disk still looks like the row the manifest recorded.
fn removal_matches(row: &ManifestEntry, abs: &Path, meta: &fs::Metadata) -> bool {
    match row.entry_kind {
        ManifestEntryKind::Dir => meta.is_dir(),
        ManifestEntryKind::Symlink => {
            meta.file_type().is_symlink()
                && fs::read_link(abs)
                    .map(|target| target.to_string_lossy().into_owned())
                    .ok()
                    == row.target_or_hash
        }
        ManifestEntryKind::Nfo | ManifestEntryKind::Image => {
            meta.is_file()
                && fs::read(abs)
                    .map(|bytes| crate::entry::content_hash(&bytes))
                    .ok()
                    == row.target_or_hash
        }
    }
}

/// Merge every contribution by path. Identical duplicates collapse; different
/// content for one path is a conflict and neither copy is written.
pub(super) async fn desired_map(
    contributions: &[Contribution],
    artwork: &dyn ArtworkSource,
    conflicts: &mut Vec<Conflict>,
) -> Result<Desired, SyncError> {
    let mut desired: BTreeMap<String, (Option<i64>, Resolved)> = BTreeMap::new();
    let mut duplicates = BTreeSet::new();
    for contribution in contributions {
        for entry in &contribution.entries {
            if checked_path(&entry.path).is_err() {
                conflicts.push(Conflict::new(&entry.path, ConflictReason::UnsafePath));
                continue;
            }
            if let bakalibrary_schema::DesiredContent::Symlink { target } = &entry.content
                && !Path::new(target.as_str()).is_absolute()
            {
                conflicts.push(Conflict::new(&entry.path, ConflictReason::UnsafeTarget));
                continue;
            }
            let resolved = resolve(entry, artwork).await?;
            match desired.get(&entry.path) {
                None => {
                    desired.insert(entry.path.clone(), (contribution.release_id, resolved));
                }
                Some((owner, existing)) if *existing == resolved => {
                    if owner_rank(contribution.release_id) < owner_rank(*owner) {
                        desired.insert(entry.path.clone(), (contribution.release_id, resolved));
                    }
                }
                Some(_) => {
                    conflicts.push(Conflict::new(&entry.path, ConflictReason::DuplicatePath));
                    duplicates.insert(entry.path.clone());
                }
            }
        }
    }
    for path in &duplicates {
        desired.remove(path);
    }
    Ok(Desired {
        entries: desired,
        blocked: duplicates,
    })
}

/// The merged desired tree, plus the paths a conflict blocked.
pub(super) struct Desired {
    pub(super) entries: BTreeMap<String, (Option<i64>, Resolved)>,
    pub(super) blocked: BTreeSet<String>,
}

/// Global entries sort before release entries.
fn owner_rank(owner: Option<i64>) -> (bool, i64) {
    (owner.is_some(), owner.unwrap_or(i64::MIN))
}

pub(super) fn metadata(path: &Path) -> Result<Option<fs::Metadata>, SyncError> {
    match fs::symlink_metadata(path) {
        Ok(meta) => Ok(Some(meta)),
        Err(error) if error.kind() == ErrorKind::NotFound => Ok(None),
        Err(error) => Err(SyncError::io(path, error)),
    }
}
