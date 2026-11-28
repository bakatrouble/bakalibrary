//! The per-release pipeline and the library reconcile it feeds.
//!
//! One dirty release goes through scan, parse, sidecar association and match;
//! then the whole library is relinked and the desired tree reconciled, because
//! duplicate ranking and shared `tvshow.nfo` files make the sync unit the
//! library, not one release (PLAN sections 5.7 and 9.3). The stages are the
//! workspace crates' pure functions; this module owns the order, the store
//! writes between them and the events.

pub mod catalog;
mod r#match;
mod release;
mod scan;
pub(crate) mod sync;

use std::path::PathBuf;
use std::sync::Arc;

use bakalibrary_layout::Naming;
use bakalibrary_matcher::Thresholds;
use bakalibrary_providers::crosswalk::Crosswalk;
use bakalibrary_store::records::ReleaseState;
use bakalibrary_sync::ArtworkSource;

use crate::error::EngineError;
use crate::events::Events;
use crate::queue::ReleaseKey;

pub use catalog::{Catalog, CatalogError, ProviderBudget, ProviderCatalog};
pub use sync::{Preview, SyncReport};

/// The settings one pipeline run reads.
///
/// The binary fills this from the config and the state folder; the engine
/// itself reads no configuration and no environment.
#[derive(Clone, Debug)]
pub struct PipelineConfig {
    /// The absolute output root the sync stage writes into.
    pub output: PathBuf,
    /// How long a release must be left alone before its dirty mark is due.
    pub settle: time::Duration,
    /// The matcher's acceptance thresholds.
    pub thresholds: Thresholds,
    /// Title choices from `[naming]`.
    pub naming: Naming,
    /// Source preference for duplicate ranking, best first.
    pub release_rank: Vec<String>,
    /// Preferred subtitle languages for sidecar `default` flags.
    pub default_sub_langs: Vec<String>,
    /// Link only the font families a `.ass`/`.ssa` file references.
    pub fonts_only_referenced: bool,
    /// The anime-lists crosswalk, when the state folder has a copy.
    pub crosswalk: Option<Crosswalk>,
}

/// What one release's pipeline pass did.
#[derive(Clone, Debug)]
pub struct ReleaseReport {
    /// The store id of the release.
    pub release_id: i64,
    /// Which release ran.
    pub key: ReleaseKey,
    /// The state after the pass.
    pub state: ReleaseState,
    /// How many file rows the scan stored.
    pub files: usize,
    /// How many main videos the release holds.
    pub videos: usize,
}

/// One release that could not be processed.
#[derive(Clone, Debug)]
pub struct ReleaseFailure {
    /// Which release failed.
    pub key: ReleaseKey,
    /// The stage error, as the activity payload records it.
    pub reason: String,
}

/// What one queue drain did.
#[derive(Clone, Debug, Default)]
pub struct RunReport {
    /// The releases whose pipeline pass completed.
    pub releases: Vec<ReleaseReport>,
    /// The releases that failed, with their reason.
    pub failures: Vec<ReleaseFailure>,
    /// The reconcile after the passes, when at least one release completed.
    pub sync: Option<SyncReport>,
}

/// The borrowed state one pipeline pass needs.
pub(crate) struct Pipeline<'a> {
    pub(crate) store: &'a bakalibrary_store::Store,
    pub(crate) events: &'a Events,
    pub(crate) catalog: &'a dyn Catalog,
    pub(crate) artwork: &'a dyn ArtworkSource,
    pub(crate) config: &'a PipelineConfig,
}

impl<'a> Pipeline<'a> {
    pub(crate) const fn new(
        store: &'a bakalibrary_store::Store,
        events: &'a Events,
        catalog: &'a dyn Catalog,
        artwork: &'a dyn ArtworkSource,
        config: &'a PipelineConfig,
    ) -> Self {
        Self {
            store,
            events,
            catalog,
            artwork,
            config,
        }
    }

    /// Process one release, then reconcile the whole library.
    pub(crate) async fn run(
        &self,
        keys: &[ReleaseKey],
        now: time::OffsetDateTime,
    ) -> Result<RunReport, EngineError> {
        let mut report = RunReport::default();
        for key in keys {
            match release::process(self, key, now).await {
                Ok(processed) => report.releases.push(processed),
                Err(error) => {
                    let reason = error.to_string();
                    self.failed(key, now, &reason).await?;
                    report.failures.push(ReleaseFailure {
                        key: key.clone(),
                        reason,
                    });
                }
            }
        }
        if !report.releases.is_empty() {
            report.sync = Some(sync::reconcile(self, now, None).await?);
        }
        Ok(report)
    }

    /// Record a release failure; a write failure here is reported, because the
    /// activity log is the only place the daemon can explain a failed run.
    async fn failed(
        &self,
        key: &ReleaseKey,
        at: time::OffsetDateTime,
        reason: &str,
    ) -> Result<(), EngineError> {
        let release_id = self
            .store
            .releases
            .find(key.root_id, &key.rel_path)
            .await?
            .map(|release| release.id);
        let payload = serde_json::json!({
            "root_id": key.root_id,
            "rel_path": key.rel_path,
            "error": reason,
        });
        self.events
            .publish(crate::events::Event::new(
                crate::events::EventKind::ReleaseFailed,
                at,
                release_id,
                payload,
            ))
            .await?;
        Ok(())
    }
}

/// The shared provider and output handles the engine clones into each pass.
pub(crate) type SharedCatalog = Arc<dyn Catalog>;
/// The shared artwork source.
pub(crate) type SharedArtwork = Arc<dyn ArtworkSource>;
