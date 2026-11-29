//! Restoring a trashed path, deleting one for good and the timed purge.

use std::path::{Path, PathBuf};

use bakalibrary_store::records::TrashItemRecord;
use bakalibrary_store::records::state::TrashState;
use serde_json::json;
use time::OffsetDateTime;

use crate::cleanup::trash as trash_fs;
use crate::cleanup::{CleanupError, item_payload, trash_state_name};
use crate::engine::Engine;
use crate::error::EngineError;
use crate::events::{Event, EventKind};

use super::payload;

impl Engine {
    /// Move one trashed path back to its original home.
    ///
    /// # Errors
    ///
    /// [`CleanupError::Disabled`], [`CleanupError::MissingTrash`],
    /// [`CleanupError::NotTrashed`], [`CleanupError::Occupied`], a missing
    /// source root, a rename failure, or a store failure.
    pub async fn restore_trash(
        &self,
        id: i64,
        actor: Option<&str>,
        now: OffsetDateTime,
    ) -> Result<TrashItemRecord, EngineError> {
        let _invalidate = self.previews.guard();
        CleanupError::require_enabled(&self.cleanup)?;
        let _worker = self.worker.lock().await;
        let item = self.trashed_item(id).await?;
        let root = self.store.sources.get(item.source_root_id).await?.ok_or(
            CleanupError::MissingRoot {
                id: item.source_root_id,
            },
        )?;
        let name = trash_fs::direct_child(&item.original_rel_path)?;
        trash_fs::restore(
            Path::new(&item.trash_path),
            &PathBuf::from(&root.path).join(name),
        )?;
        let restored = self.store.trash.set_state(id, TrashState::Restored).await?;
        self.events
            .publish(Event::new(
                EventKind::CleanupRestored,
                now,
                None,
                payload(item_payload(&restored), actor),
            ))
            .await?;
        Ok(restored)
    }

    /// Delete one trashed path for good.
    ///
    /// This is the per-item "delete now"; it does not wait for the purge date.
    /// The page asks for its own confirmation first.
    ///
    /// # Errors
    ///
    /// As [`Engine::restore_trash`], without [`CleanupError::Occupied`].
    pub async fn purge_trash_item(
        &self,
        id: i64,
        actor: Option<&str>,
        now: OffsetDateTime,
    ) -> Result<TrashItemRecord, EngineError> {
        let _invalidate = self.previews.guard();
        CleanupError::require_enabled(&self.cleanup)?;
        let _worker = self.worker.lock().await;
        let item = self.trashed_item(id).await?;
        trash_fs::remove(Path::new(&item.trash_path))?;
        let purged = self.store.trash.set_state(id, TrashState::Purged).await?;
        self.events
            .publish(Event::new(
                EventKind::CleanupPurged,
                now,
                None,
                payload(item_payload(&purged), actor),
            ))
            .await?;
        Ok(purged)
    }

    /// Remove every trashed path whose purge date has passed.
    ///
    /// The daemon calls this at startup and every hour. Cleanup being off
    /// makes it a no-op, so a read-only deployment never touches the trash.
    ///
    /// # Errors
    ///
    /// A store read or write, or a path that cannot be removed. Items already
    /// removed stay purged; the next run continues with the rest.
    pub async fn purge_trash(&self, now: OffsetDateTime) -> Result<usize, EngineError> {
        let _invalidate = self.previews.guard();
        if !self.cleanup.enabled {
            return Ok(0);
        }
        let due = self.store.trash.due(now).await?;
        if due.is_empty() {
            return Ok(0);
        }
        let _worker = self.worker.lock().await;
        let mut purged = Vec::with_capacity(due.len());
        for item in due {
            trash_fs::remove(Path::new(&item.trash_path))?;
            purged.push(
                self.store
                    .trash
                    .set_state(item.id, TrashState::Purged)
                    .await?,
            );
        }
        self.events
            .publish(Event::new(
                EventKind::CleanupPurged,
                now,
                None,
                json!({
                    "purged": purged.iter().map(item_payload).collect::<Vec<_>>(),
                }),
            ))
            .await?;
        Ok(purged.len())
    }

    /// One trash row that is still trashed.
    ///
    /// # Errors
    ///
    /// [`CleanupError::MissingTrash`] or [`CleanupError::NotTrashed`].
    async fn trashed_item(&self, id: i64) -> Result<TrashItemRecord, EngineError> {
        let item = self
            .store
            .trash
            .get(id)
            .await?
            .ok_or(CleanupError::MissingTrash { id })?;
        if item.state != TrashState::Trashed {
            return Err(CleanupError::NotTrashed {
                id,
                state: trash_state_name(item.state),
            }
            .into());
        }
        Ok(item)
    }
}
