//! The engine handle: the dirty queue, the event bus and one serialised
//! pipeline worker.
//!
//! The watcher marks releases dirty through [`Engine::queue`]; a worker calls
//! [`Engine::run_due`] after its settle tick. The engine processes one batch at
//! a time: a second call waits for the first, because two passes writing the
//! same release or the same manifest would race.

use std::fmt;
use std::sync::Arc;

use bakalibrary_store::Store;
use time::OffsetDateTime;

use crate::cleanup::CleanupSettings;
use crate::error::EngineError;
use crate::events::{DEFAULT_CAPACITY, Events};
use crate::pipeline::{Catalog, Pipeline, PipelineConfig, RunReport, SharedArtwork, SharedCatalog};
use crate::queue::{Queue, ReleaseKey};

/// The pipeline handle the binary holds.
pub struct Engine {
    pub(crate) store: Store,
    pub(crate) queue: Queue,
    pub(crate) events: Events,
    pub(crate) catalog: SharedCatalog,
    pub(crate) artwork: SharedArtwork,
    pub(crate) config: Arc<PipelineConfig>,
    pub(crate) cleanup: CleanupSettings,
    pub(crate) worker: tokio::sync::Mutex<()>,
    pub(crate) previews: crate::preview_cache::PreviewCache,
}

impl fmt::Debug for Engine {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        formatter
            .debug_struct("Engine")
            .field("queue", &self.queue)
            .field("events", &self.events)
            .field("config", &self.config.output)
            .finish_non_exhaustive()
    }
}

impl Engine {
    /// Build the engine over a store, the provider catalog and the artwork
    /// source.
    #[must_use]
    pub fn new(
        store: Store,
        catalog: SharedCatalog,
        artwork: SharedArtwork,
        config: PipelineConfig,
    ) -> Self {
        Self {
            events: Events::new(store.clone(), DEFAULT_CAPACITY),
            store,
            queue: Queue::new(),
            catalog,
            artwork,
            config: Arc::new(config),
            cleanup: CleanupSettings::disabled(),
            worker: tokio::sync::Mutex::new(()),
            previews: crate::preview_cache::PreviewCache::default(),
        }
    }

    /// Use these cleanup settings instead of the disabled default.
    ///
    /// The binary probes the trash folder at startup and hands the result
    /// here; tests that do not exercise cleanup keep the default.
    #[must_use]
    pub fn with_cleanup(mut self, cleanup: CleanupSettings) -> Self {
        self.cleanup = cleanup;
        self
    }

    /// The dirty queue the watcher feeds.
    #[must_use]
    pub const fn queue(&self) -> &Queue {
        &self.queue
    }

    /// The event bus the API subscribes to.
    #[must_use]
    pub const fn events(&self) -> &Events {
        &self.events
    }

    /// The provider catalog, for a manual search from the web UI.
    #[must_use]
    pub fn catalog(&self) -> &dyn Catalog {
        self.catalog.as_ref()
    }

    /// The settings this engine runs with.
    #[must_use]
    pub fn config(&self) -> &PipelineConfig {
        &self.config
    }

    /// Mark one release dirty at `at`.
    pub fn mark_dirty(&self, key: ReleaseKey, at: OffsetDateTime) {
        self.queue.mark(key, at);
    }

    /// Drain every release that has been quiet for the settle window, run the
    /// pipeline over them, and reconcile the library once.
    ///
    /// # Errors
    ///
    /// A stage that fails for the whole batch: a store read, the linking
    /// stage, or the reconcile. A release that fails on its own is reported in
    /// [`RunReport::failures`] and as a `release.failed` event.
    pub async fn run_due(&self, now: OffsetDateTime) -> Result<RunReport, EngineError> {
        let keys = self.queue.take_ready(now, self.config.settle);
        self.run_keys(&keys, now).await
    }

    /// Run these releases now, regardless of the settle window.
    ///
    /// The API uses this for an explicit rescan; the queue's own entries for
    /// the same keys are left alone, so a rescan does not cancel a pending
    /// filesystem event.
    ///
    /// # Errors
    ///
    /// As [`Engine::run_due`].
    pub async fn run_keys(
        &self,
        keys: &[ReleaseKey],
        now: OffsetDateTime,
    ) -> Result<RunReport, EngineError> {
        let _invalidate = self.previews.guard();
        if keys.is_empty() {
            return Ok(RunReport::default());
        }
        let _worker = self.worker.lock().await;
        let pipeline = Pipeline::new(
            &self.store,
            &self.events,
            self.catalog.as_ref(),
            self.artwork.as_ref(),
            &self.config,
        );
        pipeline.run(keys, now).await
    }

    /// Rescan one release now.
    ///
    /// # Errors
    ///
    /// As [`Engine::run_due`].
    pub async fn rescan(
        &self,
        key: ReleaseKey,
        now: OffsetDateTime,
    ) -> Result<RunReport, EngineError> {
        self.run_keys(std::slice::from_ref(&key), now).await
    }
}
