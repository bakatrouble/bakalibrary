//! Listing the video-less paths and moving them to the trash.
//!
//! The list is only a proposal: every trash action re-checks its path. A
//! folder that gained a video, a torrent that is still writing, or a path that
//! stopped being a direct child of its root is refused, and the other rows
//! still go ahead (PLAN section 5.11).

use std::path::{Path, PathBuf};

use bakalibrary_scan::{IgnoreGlobs, ReleaseKind, ScanError, Scanner};
use bakalibrary_store::Store;
use bakalibrary_store::records::TrashItemRecord;
use bakalibrary_store::records::state::TrashState;
use serde_json::json;
use time::OffsetDateTime;

use crate::cleanup::list::{self, assess_folder};
use crate::cleanup::row::Assessment;
use crate::cleanup::trash as trash_fs;
use crate::cleanup::{
    CleanupError, CleanupList, CleanupRefusal, CleanupRow, TrashOutcome, TrashRequest,
    item_payload, refusal_payload,
};
use crate::engine::Engine;
use crate::error::EngineError;
use crate::events::{Event, EventKind};

use super::payload;

/// What one trash request did.
enum Step {
    /// The path moved into the trash.
    Trashed(TrashItemRecord),
    /// The path was refused with this reason.
    Refused(String),
}

/// One request after the fresh assessment.
enum Assessed {
    /// The path still qualifies.
    Row(CleanupRow),
    /// It no longer qualifies, with the reason.
    Refused(String),
}

impl Engine {
    /// The cleanup page's list.
    ///
    /// The list is built even when cleanup is disabled: it is useful on its
    /// own, and the page disables the actions.
    ///
    /// # Errors
    ///
    /// A source root cannot be scanned, a store read fails, or a stored
    /// override rule does not decode.
    pub async fn cleanup(&self, now: OffsetDateTime) -> Result<CleanupList, EngineError> {
        list::build(&self.store, &self.cleanup, now).await
    }

    /// Move the requested paths into the trash.
    ///
    /// Each request is assessed again against a fresh scan and the fingerprint
    /// the page showed. A refusal is reported per path and does not stop the
    /// others. The whole batch is one activity event with every path, size and
    /// refusal.
    ///
    /// # Errors
    ///
    /// [`CleanupError::Disabled`] when the configuration does not allow it, or
    /// a store failure (the rename is then rolled back).
    pub async fn trash(
        &self,
        requests: &[TrashRequest],
        actor: Option<&str>,
        now: OffsetDateTime,
    ) -> Result<TrashOutcome, EngineError> {
        let _invalidate = self.previews.guard();
        CleanupError::require_enabled(&self.cleanup)?;
        let _worker = self.worker.lock().await;
        let mut outcome = TrashOutcome {
            trashed: Vec::new(),
            refused: Vec::new(),
        };
        for request in requests {
            match self.trash_one(request, now).await? {
                Step::Trashed(item) => outcome.trashed.push(item),
                Step::Refused(reason) => outcome.refused.push(CleanupRefusal {
                    root_id: request.root_id,
                    rel_path: request.rel_path.clone(),
                    reason,
                }),
            }
        }
        if !outcome.trashed.is_empty() || !outcome.refused.is_empty() {
            self.events
                .publish(Event::new(
                    EventKind::CleanupTrashed,
                    now,
                    None,
                    payload(
                        json!({
                            "trashed": outcome.trashed.iter().map(item_payload).collect::<Vec<_>>(),
                            "refused": refusal_payload(&outcome.refused),
                        }),
                        actor,
                    ),
                ))
                .await?;
        }
        Ok(outcome)
    }

    /// One request: validate, re-assess, compare the fingerprint and rename.
    async fn trash_one(
        &self,
        request: &TrashRequest,
        now: OffsetDateTime,
    ) -> Result<Step, EngineError> {
        let Some(root) = self.store.sources.get(request.root_id).await? else {
            return Ok(Step::Refused(format!(
                "source root {} is not registered",
                request.root_id
            )));
        };
        let Ok(name) = trash_fs::direct_child(&request.rel_path) else {
            return Ok(Step::Refused(
                "the path is not a direct child of a source root".to_owned(),
            ));
        };
        let root_path = PathBuf::from(&root.path);
        let absolute = root_path.join(name);
        let metadata = match std::fs::symlink_metadata(&absolute) {
            Ok(metadata) => metadata,
            Err(error) if error.kind() == std::io::ErrorKind::NotFound => {
                return Ok(Step::Refused("the path no longer exists".to_owned()));
            }
            Err(source) => {
                return Err(CleanupError::Io {
                    path: absolute,
                    source,
                }
                .into());
            }
        };
        if metadata.file_type().is_symlink() {
            return Ok(Step::Refused("the path is a symlink".to_owned()));
        }
        let matcher = IgnoreGlobs::default().matcher()?;
        let assessment = Assessment {
            settings: &self.cleanup,
            matcher: &matcher,
            now,
        };
        let scanner = Scanner::new(&root_path);
        let assessed = if metadata.is_dir() {
            folder_row(
                &self.store,
                &assessment,
                &scanner,
                root.id,
                &root_path,
                request,
            )
            .await?
        } else if metadata.is_file() {
            loose_row(&assessment, &scanner, root.id, &root_path, request)?
        } else {
            return Ok(Step::Refused(
                "the path is neither a file nor a folder".to_owned(),
            ));
        };
        let row = match assessed {
            Assessed::Row(row) => row,
            Assessed::Refused(reason) => return Ok(Step::Refused(reason)),
        };
        if row.fingerprint != request.fingerprint {
            return Ok(Step::Refused(
                "the path changed since the list was built".to_owned(),
            ));
        }
        let trash_path = match trash_fs::move_to_trash(&absolute, &self.cleanup.trash_dir, now) {
            Ok(path) => path,
            Err(error) => return Ok(Step::Refused(format!("the move failed: {error}"))),
        };
        let record = TrashItemRecord {
            id: 0,
            source_root_id: root.id,
            original_rel_path: request.rel_path.clone(),
            trash_path: trash_path.display().to_string(),
            size: i64::try_from(row.size).unwrap_or(i64::MAX),
            file_count: i64::try_from(row.file_count).unwrap_or(i64::MAX),
            reason: row.reason,
            trashed_at: now,
            purge_after: now + self.cleanup.purge_after,
            state: TrashState::Trashed,
        };
        match self.store.trash.insert(&record).await {
            Ok(stored) => Ok(Step::Trashed(stored)),
            Err(error) => {
                // The row is what makes a restore possible; without it the
                // folder goes back where it was.
                let _ = trash_fs::restore(&trash_path, &absolute);
                Err(error.into())
            }
        }
    }
}

/// Re-assess one folder request.
async fn folder_row(
    store: &Store,
    assessment: &Assessment<'_>,
    scanner: &Scanner,
    root_id: i64,
    root: &Path,
    request: &TrashRequest,
) -> Result<Assessed, EngineError> {
    let release = match scanner.scan_release(Path::new(&request.rel_path)) {
        Ok(release) => release,
        Err(ScanError::NotARelease(_)) => {
            return Ok(Assessed::Refused(
                "the folder is no longer a release under its root".to_owned(),
            ));
        }
        Err(error) => return Err(error.into()),
    };
    if release.kind != ReleaseKind::Directory {
        return Ok(Assessed::Refused(
            "the path is no longer a release folder".to_owned(),
        ));
    }
    let keep = list::keep(store, &release.rel_path).await?;
    Ok(
        match assess_folder(assessment, root_id, root, &release, keep) {
            Ok(row) => Assessed::Row(row),
            Err(blocker) => Assessed::Refused(blocker.reason().to_owned()),
        },
    )
}

/// Re-assess one loose file request.
fn loose_row(
    assessment: &Assessment<'_>,
    scanner: &Scanner,
    root_id: i64,
    root: &Path,
    request: &TrashRequest,
) -> Result<Assessed, EngineError> {
    let scan = scanner.scan()?;
    let Some(file) = scan
        .loose
        .iter()
        .find(|file| file.rel_path == request.rel_path)
    else {
        return Ok(Assessed::Refused(
            "the file now belongs to a release".to_owned(),
        ));
    };
    let row = match assessment.loose(root_id, root, file) {
        Ok(row) => row,
        Err(blocker) => return Ok(Assessed::Refused(blocker.reason().to_owned())),
    };
    if !row.selectable {
        return Ok(Assessed::Refused(
            "only a loose subtitle, audio or font file can be moved".to_owned(),
        ));
    }
    Ok(Assessed::Row(row))
}
