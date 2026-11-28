//! The dirty-release queue and the settle window.
//!
//! The watcher marks a release dirty on every filesystem event it maps to it.
//! A worker takes a release only once it has been quiet for the configured
//! settle window (PLAN section 5.8), so a download that is still growing is
//! not scanned half-written. A new event during a run marks the release again
//! with a fresh timestamp; the run in flight finishes, and the next tick sees
//! it as dirty after another settle window.
//!
//! A close-after-write event is the kernel's completion signal: the file was
//! closed for the last time, so the release does not need another full settle
//! window. [`DirtyQueue::mark_finished`] records that and makes the release
//! due at the next tick; a later modify event clears the flag and restarts
//! the window, because the writer reopened the file.
//!
//! The queue is in memory only. It is rebuilt from scans after a restart: the
//! startup rescan marks every release whose snapshot changed, so nothing that
//! happened while the process was down is lost.

use std::collections::BTreeMap;
use std::sync::{Arc, Mutex, MutexGuard, PoisonError};

use serde::{Deserialize, Serialize};
use time::{Duration, OffsetDateTime};

/// The identity of one release in the queue: its source root and its path
/// relative to that root.
///
/// The pair is what the store keys a release by, so two roots may hold the
/// same folder name without colliding.
#[derive(Clone, Debug, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize)]
pub struct ReleaseKey {
    /// The store id of the source root.
    pub root_id: i64,
    /// The release path relative to that root.
    pub rel_path: String,
}

impl ReleaseKey {
    /// A key from its parts.
    #[must_use]
    pub fn new(root_id: i64, rel_path: impl Into<String>) -> Self {
        Self {
            root_id,
            rel_path: rel_path.into(),
        }
    }
}

/// One release waiting for the settle window to pass.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct DirtyRelease {
    /// Which release changed.
    pub key: ReleaseKey,
    /// The first event of this dirty period.
    pub first_seen: OffsetDateTime,
    /// The latest event, which starts the settle window again.
    pub last_event: OffsetDateTime,
    /// A close-after-write was seen after the latest event, so the release is
    /// complete and is due at the next tick instead of after the settle
    /// window.
    pub finished: bool,
}

/// The dirty releases, with the time each was last touched.
///
/// [`DirtyQueue`] is the plain data structure; [`Queue`] is the shared handle
/// the watcher and the worker use. Order is by [`ReleaseKey`], so a batch runs
/// in a stable order.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct DirtyQueue {
    entries: BTreeMap<ReleaseKey, DirtyRelease>,
}

impl DirtyQueue {
    /// An empty queue.
    #[must_use]
    pub fn new() -> Self {
        Self::default()
    }

    /// Mark a release dirty at `at`. An entry that is already dirty keeps its
    /// first sighting and takes the later timestamp, so every new event
    /// restarts the settle window. A close-after-write flag is cleared,
    /// because this event happened after it.
    pub fn mark(&mut self, key: ReleaseKey, at: OffsetDateTime) {
        self.entries
            .entry(key.clone())
            .and_modify(|dirty| {
                dirty.last_event = dirty.last_event.max(at);
                dirty.finished = false;
            })
            .or_insert(DirtyRelease {
                key,
                first_seen: at,
                last_event: at,
                finished: false,
            });
    }

    /// Mark a release dirty at `at` with a close-after-write, which means the
    /// release is complete: it is due at the next tick, without waiting for
    /// the settle window. A later [`Self::mark`] clears the flag and restarts
    /// the window.
    pub fn mark_finished(&mut self, key: ReleaseKey, at: OffsetDateTime) {
        self.entries
            .entry(key.clone())
            .and_modify(|dirty| {
                dirty.last_event = dirty.last_event.max(at);
                dirty.finished = true;
            })
            .or_insert(DirtyRelease {
                key,
                first_seen: at,
                last_event: at,
                finished: true,
            });
    }

    /// The releases that have been quiet for at least `settle` or that carry
    /// a close-after-write, in key order.
    ///
    /// The entries stay queued; [`Self::take_ready`] removes them. A negative
    /// age (a clock that stepped back) is never ready.
    #[must_use]
    pub fn ready(&self, now: OffsetDateTime, settle: Duration) -> Vec<ReleaseKey> {
        self.entries
            .values()
            .filter(|dirty| dirty.finished || now - dirty.last_event >= settle)
            .map(|dirty| dirty.key.clone())
            .collect()
    }

    /// Remove and return the releases that have been quiet for `settle`.
    pub fn take_ready(&mut self, now: OffsetDateTime, settle: Duration) -> Vec<ReleaseKey> {
        let ready = self.ready(now, settle);
        for key in &ready {
            self.entries.remove(key);
        }
        ready
    }

    /// One dirty release, when it is queued.
    #[must_use]
    pub fn get(&self, key: &ReleaseKey) -> Option<&DirtyRelease> {
        self.entries.get(key)
    }

    /// How many releases are dirty.
    #[must_use]
    pub fn len(&self) -> usize {
        self.entries.len()
    }

    /// Whether no release is dirty.
    #[must_use]
    pub fn is_empty(&self) -> bool {
        self.entries.is_empty()
    }

    /// Every queued release, in key order.
    pub fn iter(&self) -> impl Iterator<Item = &DirtyRelease> {
        self.entries.values()
    }
}

/// The shared dirty queue.
///
/// The watcher and the worker live on different tasks, so the map sits behind
/// a mutex. Every operation is short and non-async, so a plain mutex is enough
/// and no `.await` is held across the lock. A panic while holding it poisons
/// the mutex; the queue then recovers the data instead of failing the daemon,
/// because losing the dirty set is worse than a possibly inconsistent entry.
///
/// Cloning shares the same map, so the watcher can hold one handle and the
/// engine another.
#[derive(Debug, Default, Clone)]
pub struct Queue {
    inner: Arc<Mutex<DirtyQueue>>,
}

impl Queue {
    /// An empty shared queue.
    #[must_use]
    pub fn new() -> Self {
        Self::default()
    }

    /// Mark a release dirty.
    pub fn mark(&self, key: ReleaseKey, at: OffsetDateTime) {
        self.lock().mark(key, at);
    }

    /// Mark a release complete with a close-after-write.
    pub fn mark_finished(&self, key: ReleaseKey, at: OffsetDateTime) {
        self.lock().mark_finished(key, at);
    }

    /// The releases quiet for `settle` or completed with a close-after-write,
    /// without removing them.
    #[must_use]
    pub fn ready(&self, now: OffsetDateTime, settle: Duration) -> Vec<ReleaseKey> {
        self.lock().ready(now, settle)
    }

    /// Take the releases quiet for `settle`.
    #[must_use]
    pub fn take_ready(&self, now: OffsetDateTime, settle: Duration) -> Vec<ReleaseKey> {
        self.lock().take_ready(now, settle)
    }

    /// How many releases are dirty.
    #[must_use]
    pub fn len(&self) -> usize {
        self.lock().len()
    }

    /// Whether no release is dirty.
    #[must_use]
    pub fn is_empty(&self) -> bool {
        self.lock().is_empty()
    }

    fn lock(&self) -> MutexGuard<'_, DirtyQueue> {
        self.inner.lock().unwrap_or_else(PoisonError::into_inner)
    }
}
