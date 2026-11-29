//! Clear a release's stored match and match it again.
//!
//! A matched release keeps its match on every pass (see the release stage), so
//! a wrong match survives rescans. Clearing the row and setting the release to
//! `pending` hands it back to the matcher. An override still wins: a pinned
//! reference is written again on the same pass.

use bakalibrary_store::records::ReleaseState;
use time::OffsetDateTime;

use super::payload;
use crate::engine::Engine;
use crate::error::EngineError;
use crate::events::{Event, EventKind};
use crate::pipeline::RunReport;
use crate::queue::ReleaseKey;

impl Engine {
    /// Clear the stored match of each release and run the pipeline on them.
    ///
    /// Every id is checked before anything is cleared, so an unknown id changes
    /// nothing. Repeated ids run once.
    ///
    /// # Errors
    ///
    /// [`EngineError::MissingRelease`] for an unknown id, or any pipeline error
    /// a batch would report.
    pub async fn rematch_releases(
        &self,
        release_ids: &[i64],
        actor: Option<&str>,
        now: OffsetDateTime,
    ) -> Result<RunReport, EngineError> {
        let _invalidate = self.previews.guard();
        let mut ids: Vec<i64> = release_ids.to_vec();
        ids.sort_unstable();
        ids.dedup();
        let mut keys = Vec::with_capacity(ids.len());
        for &id in &ids {
            let release = self
                .store
                .releases
                .get(id)
                .await?
                .ok_or(EngineError::MissingRelease { id })?;
            keys.push((id, ReleaseKey::new(release.root_id, release.rel_path)));
        }
        for (id, key) in &keys {
            self.store.matches.clear(*id).await?;
            self.store
                .releases
                .set_state(*id, ReleaseState::Pending)
                .await?;
            self.events
                .publish(Event::new(
                    EventKind::ReleaseRematch,
                    now,
                    Some(*id),
                    payload(json_path(key), actor),
                ))
                .await?;
        }
        let keys: Vec<ReleaseKey> = keys.into_iter().map(|(_, key)| key).collect();
        self.run_keys(&keys, now).await
    }
}

/// The event payload naming the release's path.
fn json_path(key: &ReleaseKey) -> serde_json::Value {
    serde_json::json!({"rel_path": key.rel_path})
}
