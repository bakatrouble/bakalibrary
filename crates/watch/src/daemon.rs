//! The watcher daemon: watches, debounce, mapping and the rescan triggers.
//!
//! [`Daemon::run`] installs a recursive inotify watch per source root, runs
//! the startup rescan, then drains debounced events for the lifetime of the
//! process. Each event is mapped to a release and written to the engine's
//! dirty queue; the engine worker owns the settle window. A close-after-write
//! marks the release finished, so it is due at the next tick.
//!
//! A new folder is watched again and its release is marked dirty: files
//! written in the same instant as `mkdir` can arrive before the watch exists,
//! so the scan of the release, not the file event, is what discovers them. A
//! debouncer error, an overflow flag from the kernel and the periodic timer
//! all ask for a full rescan, which compares snapshots with the store instead
//! of trusting that no event was lost.

use std::path::Path;
use std::time::Duration;

use bakalibrary_engine::events::{Event, EventKind, Events};
use bakalibrary_engine::queue::{Queue, ReleaseKey};
use bakalibrary_store::Store;
use notify::event::EventKindMask;
use notify::{Config as NotifyConfig, RecommendedWatcher, RecursiveMode};
use notify_debouncer_full::{
    Config as DebounceConfig, DebounceEventResult, Debouncer, RecommendedCache, new_debouncer_opt,
};
use serde_json::json;
use time::OffsetDateTime;
use tokio::sync::mpsc;
use tracing::{debug, info, warn};

use crate::carry::carry_rename;
use crate::error::WatchError;
use crate::mapping::{Mapper, SourceRoot};
use crate::rescan::changed_releases;
use crate::router::{RescanReason, Router, Signal};

/// Timings for the watcher.
#[derive(Clone, Copy, Debug)]
pub struct Settings {
    /// The debouncer's quiet period. Events in one burst are delivered
    /// together after this long, and renames are paired within it.
    pub debounce: Duration,
    /// The safety-net full rescan interval; `None` turns the timer off.
    pub rescan_every: Option<Duration>,
}

impl Default for Settings {
    fn default() -> Self {
        Self {
            debounce: Duration::from_secs(2),
            rescan_every: Some(Duration::from_hours(6)),
        }
    }
}

/// The watcher the binary runs beside the engine worker.
pub struct Daemon {
    store: Store,
    queue: Queue,
    events: Events,
    router: Router,
    settings: Settings,
}

impl Daemon {
    /// Build a daemon over the store, the shared dirty queue and the event
    /// bus.
    ///
    /// The roots are made absolute so the event paths notify reports can be
    /// matched against them.
    ///
    /// # Errors
    ///
    /// A configured root cannot be made absolute.
    pub fn new(
        store: Store,
        queue: Queue,
        events: Events,
        roots: Vec<SourceRoot>,
        settings: Settings,
    ) -> Result<Self, WatchError> {
        let roots = roots
            .into_iter()
            .map(|root| {
                std::path::absolute(&root.path)
                    .map(|path| SourceRoot::new(root.id, path))
                    .map_err(|source| WatchError::Absolute {
                        path: root.path,
                        source,
                    })
            })
            .collect::<Result<Vec<_>, _>>()?;
        Ok(Self {
            store,
            queue,
            events,
            router: Router::new(Mapper::new(roots)),
            settings,
        })
    }

    /// Install the watches and process events until the task is cancelled.
    ///
    /// # Errors
    ///
    /// The debouncer cannot be created, or a source root cannot be watched.
    /// Errors while processing events are logged and do not stop the daemon;
    /// the next full rescan repairs the state.
    pub async fn run(mut self) -> Result<(), WatchError> {
        let (sender, mut receiver) = mpsc::unbounded_channel();
        let config = DebounceConfig::default()
            .with_timeout(self.settings.debounce)
            .with_notify_config(
                NotifyConfig::default()
                    .with_event_kinds(EventKindMask::CORE | EventKindMask::ACCESS_CLOSE),
            );
        let mut debouncer: Debouncer<RecommendedWatcher, RecommendedCache> =
            new_debouncer_opt(config, sender, RecommendedCache::new())?;
        for root in self.router.mapper().roots() {
            debouncer
                .watch(&root.path, RecursiveMode::Recursive)
                .map_err(|source| WatchError::Watch {
                    path: root.path.clone(),
                    source,
                })?;
        }
        self.rescan(RescanReason::Startup).await;
        let mut next = self
            .settings
            .rescan_every
            .map(|every| tokio::time::Instant::now() + every);
        loop {
            tokio::select! {
                result = receiver.recv() => {
                    let Some(result) = result else {
                        debug!("watcher channel closed");
                        return Ok(());
                    };
                    self.handle(result, &mut debouncer).await;
                }
                () = wait_for(next) => {
                    self.rescan(RescanReason::Periodic).await;
                    next = self
                        .settings
                        .rescan_every
                        .map(|every| tokio::time::Instant::now() + every);
                }
            }
        }
    }

    async fn handle(
        &mut self,
        result: DebounceEventResult,
        debouncer: &mut Debouncer<RecommendedWatcher, RecommendedCache>,
    ) {
        match result {
            Ok(batch) => self.handle_batch(batch, debouncer).await,
            Err(errors) => self.handle_errors(errors).await,
        }
    }

    async fn handle_batch(
        &mut self,
        batch: Vec<notify_debouncer_full::DebouncedEvent>,
        debouncer: &mut Debouncer<RecommendedWatcher, RecommendedCache>,
    ) {
        for debounced in batch {
            self.dispatch(&debounced.event, debouncer).await;
        }
    }

    async fn dispatch(
        &mut self,
        event: &notify::Event,
        debouncer: &mut Debouncer<RecommendedWatcher, RecommendedCache>,
    ) {
        match self.router.signals(event) {
            Ok(signals) => {
                for signal in signals {
                    self.apply(signal, debouncer).await;
                }
            }
            Err(error) => warn!(%error, "cannot map a filesystem event"),
        }
    }

    async fn handle_errors(&mut self, errors: Vec<notify::Error>) {
        for error in errors {
            warn!(%error, "filesystem watcher error");
        }
        self.rescan(RescanReason::Error).await;
    }

    async fn apply(
        &mut self,
        signal: Signal,
        debouncer: &mut Debouncer<RecommendedWatcher, RecommendedCache>,
    ) {
        match signal {
            Signal::Dirty { key, finished } => self.mark(key, finished),
            Signal::Renamed { from, to, carry } => self.renamed(from, to, carry).await,
            Signal::NewDirectory { path, key } => {
                relearn(&path, debouncer);
                self.mark(key, false);
            }
            Signal::Rescan(reason) => self.rescan(reason).await,
        }
    }

    fn mark(&self, key: ReleaseKey, finished: bool) {
        let now = OffsetDateTime::now_utc();
        if finished {
            self.queue.mark_finished(key, now);
        } else {
            self.queue.mark(key, now);
        }
    }

    /// A renamed release keeps its row when the moved tree holds the stored
    /// files; otherwise both the old and the new path are queued, so the old
    /// one empties and the new one is matched.
    async fn renamed(&mut self, from: ReleaseKey, to: ReleaseKey, carry: bool) {
        let now = OffsetDateTime::now_utc();
        let carried = carry && self.carry(&from, &to).await;
        if !carried && from != to {
            self.queue.mark(from, now);
        }
        self.queue.mark(to, now);
    }

    /// Carry a release across a folder rename, logging a failed store write.
    async fn carry(&self, from: &ReleaseKey, to: &ReleaseKey) -> bool {
        match carry_rename(&self.store, self.router.mapper().roots(), from, to).await {
            Ok(carried) => carried,
            Err(error) => {
                warn!(%error, from = %from.rel_path, to = %to.rel_path, "cannot carry a renamed release");
                false
            }
        }
    }

    /// Compare every root with the store and mark the changed releases dirty.
    async fn rescan(&self, reason: RescanReason) {
        let now = OffsetDateTime::now_utc();
        let changed = self.changed().await;
        for key in &changed {
            self.queue.mark(key.clone(), now);
        }
        let event = rescan_event(
            reason,
            changed.len(),
            self.router.mapper().roots().len(),
            now,
        );
        self.publish(event, reason, changed.len()).await;
    }

    async fn changed(&self) -> Vec<ReleaseKey> {
        let mut changed = Vec::new();
        for root in self.router.mapper().roots() {
            match changed_releases(&self.store, root).await {
                Ok(keys) => changed.extend(keys),
                Err(error) => warn!(%error, root = %root.path.display(), "full rescan failed"),
            }
        }
        changed.sort();
        changed.dedup();
        changed
    }

    async fn publish(&self, event: Event, reason: RescanReason, changed: usize) {
        self.write_event(event).await;
        info!(reason = reason.as_str(), changed, "full rescan finished");
    }

    async fn write_event(&self, event: Event) {
        if let Err(error) = self.events.publish(event).await {
            warn!(%error, "cannot write the rescan event");
        }
    }
}

/// Re-add the watch on a new folder; a backend that already watches it only
/// reports an error we can ignore, because the release rescan is what finds
/// files written before the watch existed.
fn relearn(path: &Path, debouncer: &mut Debouncer<RecommendedWatcher, RecommendedCache>) {
    if let Err(error) = debouncer.watch(path, RecursiveMode::Recursive) {
        debug!(path = %path.display(), %error, "new folder was already covered");
    }
}

/// The `watch.rescan` payload.
fn rescan_event(reason: RescanReason, changed: usize, roots: usize, at: OffsetDateTime) -> Event {
    let mut payload = serde_json::Map::new();
    payload.insert("reason".to_owned(), json!(reason.as_str()));
    payload.insert("changed".to_owned(), json!(changed));
    payload.insert("roots".to_owned(), json!(roots));
    Event::new(
        EventKind::WatchRescan,
        at,
        None,
        serde_json::Value::Object(payload),
    )
}

/// Wait until the next periodic rescan, or forever when the timer is off.
async fn wait_for(next: Option<tokio::time::Instant>) {
    match next {
        Some(at) => tokio::time::sleep_until(at).await,
        None => std::future::pending().await,
    }
}
