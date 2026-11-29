//! Domain events: the activity log the Activity page reads and the SSE stream
//! forwards.
//!
//! Every event is written to `event` first and then broadcast, so a live
//! subscriber and a page reload see the same history, and a slow subscriber
//! only loses broadcasts (the store still has them). The kind vocabulary is
//! engine-owned; the store keeps the string verbatim.

use std::fmt;

use bakalibrary_store::Store;
use bakalibrary_store::StoreError;
use bakalibrary_store::records::EventRecord;
use serde::{Deserialize, Serialize};
use serde_json::Value as Json;
use time::OffsetDateTime;
use tokio::sync::broadcast;

/// What happened, as the Activity page groups it.
///
/// The text form is dotted (`release.matched`) because it reads as a filter in
/// the URL and in the Activity page's kind dropdown.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub enum EventKind {
    /// A release was rescanned; the payload has the file and video counts.
    #[serde(rename = "release.scanned")]
    ReleaseScanned,
    /// A release was matched and is linked by the layout stage.
    #[serde(rename = "release.matched")]
    ReleaseMatched,
    /// A release needs a person; the payload has the scored candidates.
    #[serde(rename = "release.review")]
    ReleaseReview,
    /// An override ignores the release.
    #[serde(rename = "release.ignored")]
    ReleaseIgnored,
    /// The release has no main video, so it links nothing.
    #[serde(rename = "release.empty")]
    ReleaseEmpty,
    /// A release was matched but could not be planned, with the reason.
    #[serde(rename = "release.skipped")]
    ReleaseSkipped,
    /// A release contributed entries to the library.
    #[serde(rename = "release.linked")]
    ReleaseLinked,
    /// A release failed in one pipeline stage, with the stage and the error.
    #[serde(rename = "release.failed")]
    ReleaseFailed,
    /// The reconcile wrote or removed paths.
    #[serde(rename = "sync.applied")]
    SyncApplied,
    /// A watcher asked for a full rescan (an overflow or a timer).
    #[serde(rename = "watch.rescan")]
    WatchRescan,
    /// A person asked for one release to be scanned again.
    #[serde(rename = "release.rescan")]
    ReleaseRescan,
    /// A person cleared a release's stored match to match it again.
    #[serde(rename = "release.rematch")]
    ReleaseRematch,
    /// A person wrote an override rule (the web UI's actions).
    #[serde(rename = "override.written")]
    OverrideWritten,
    /// Paths moved from a source root into the cleanup trash.
    #[serde(rename = "cleanup.trashed")]
    CleanupTrashed,
    /// A trashed path was moved back to its source root.
    #[serde(rename = "cleanup.restored")]
    CleanupRestored,
    /// A trashed path was deleted for good, by an action or the purge.
    #[serde(rename = "cleanup.purged")]
    CleanupPurged,
}

impl EventKind {
    /// The stored and broadcast text form.
    #[must_use]
    pub const fn as_str(self) -> &'static str {
        match self {
            Self::ReleaseScanned => "release.scanned",
            Self::ReleaseMatched => "release.matched",
            Self::ReleaseReview => "release.review",
            Self::ReleaseIgnored => "release.ignored",
            Self::ReleaseEmpty => "release.empty",
            Self::ReleaseSkipped => "release.skipped",
            Self::ReleaseLinked => "release.linked",
            Self::ReleaseFailed => "release.failed",
            Self::SyncApplied => "sync.applied",
            Self::WatchRescan => "watch.rescan",
            Self::ReleaseRescan => "release.rescan",
            Self::ReleaseRematch => "release.rematch",
            Self::OverrideWritten => "override.written",
            Self::CleanupTrashed => "cleanup.trashed",
            Self::CleanupRestored => "cleanup.restored",
            Self::CleanupPurged => "cleanup.purged",
        }
    }

    /// Parse a stored kind. Unknown kinds are `None`, so a row written by a
    /// newer build is skipped rather than mislabelled.
    #[must_use]
    pub fn parse(value: &str) -> Option<Self> {
        Some(match value {
            "release.scanned" => Self::ReleaseScanned,
            "release.matched" => Self::ReleaseMatched,
            "release.review" => Self::ReleaseReview,
            "release.ignored" => Self::ReleaseIgnored,
            "release.empty" => Self::ReleaseEmpty,
            "release.skipped" => Self::ReleaseSkipped,
            "release.linked" => Self::ReleaseLinked,
            "release.failed" => Self::ReleaseFailed,
            "sync.applied" => Self::SyncApplied,
            "watch.rescan" => Self::WatchRescan,
            "release.rescan" => Self::ReleaseRescan,
            "release.rematch" => Self::ReleaseRematch,
            "override.written" => Self::OverrideWritten,
            "cleanup.trashed" => Self::CleanupTrashed,
            "cleanup.restored" => Self::CleanupRestored,
            "cleanup.purged" => Self::CleanupPurged,
            _ => return None,
        })
    }
}

impl fmt::Display for EventKind {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        formatter.write_str(self.as_str())
    }
}

/// One event: what happened, when, to which release.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Event {
    /// The store row id; zero until [`Events::publish`] has written it.
    pub id: i64,
    /// When the event happened.
    pub at: OffsetDateTime,
    /// What happened.
    pub kind: EventKind,
    /// The release the event is about, when there is one.
    pub release_id: Option<i64>,
    /// The details the Activity page shows.
    pub payload: Json,
}

impl Event {
    /// An event that has not been stored yet.
    #[must_use]
    pub fn new(
        kind: EventKind,
        at: OffsetDateTime,
        release_id: Option<i64>,
        payload: Json,
    ) -> Self {
        Self {
            id: 0,
            at,
            kind,
            release_id,
            payload,
        }
    }

    /// The event a stored row holds, when its kind is one this build knows.
    #[must_use]
    pub fn from_record(record: &EventRecord) -> Option<Self> {
        Some(Self {
            id: record.id,
            at: record.at,
            kind: EventKind::parse(&record.kind)?,
            release_id: record.release_id,
            payload: record.payload.clone(),
        })
    }
}

/// The event writer and broadcast source.
///
/// Cloning is cheap: the store handle and the broadcast sender are shared. The
/// channel keeps [`DEFAULT_CAPACITY`] events for subscribers that lag; a
/// subscriber that falls further behind sees a `Lagged` error and can reload
/// the history from the store.
#[derive(Clone)]
pub struct Events {
    store: Store,
    sender: broadcast::Sender<Event>,
}

/// How many broadcasts a lagging subscriber may miss before it has to reload.
pub const DEFAULT_CAPACITY: usize = 256;

impl fmt::Debug for Events {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        formatter
            .debug_struct("Events")
            .field("subscribers", &self.sender.receiver_count())
            .finish_non_exhaustive()
    }
}

impl Events {
    /// Build the writer over a store, with a broadcast buffer of `capacity`
    /// events (at least one).
    #[must_use]
    pub fn new(store: Store, capacity: usize) -> Self {
        let (sender, _) = broadcast::channel(capacity.max(1));
        Self { store, sender }
    }

    /// Listen to every event published from now on.
    #[must_use]
    pub fn subscribe(&self) -> broadcast::Receiver<Event> {
        self.sender.subscribe()
    }

    /// Write one event and broadcast the stored row.
    ///
    /// The store write happens before the broadcast, so a subscriber that
    /// reacts by reading the history always sees its own event already there.
    ///
    /// # Errors
    ///
    /// The event could not be written to the store.
    pub async fn publish(&self, event: Event) -> Result<Event, StoreError> {
        let record = self
            .store
            .events
            .append(
                event.at,
                event.kind.as_str(),
                event.release_id,
                &event.payload,
            )
            .await?;
        let stored = Event {
            id: record.id,
            ..event
        };
        // No subscriber is not an error: the row above is the history.
        let _ = self.sender.send(stored.clone());
        Ok(stored)
    }

    /// The newest `limit` stored events, newest first.
    ///
    /// # Errors
    ///
    /// The history could not be read.
    pub async fn recent(&self, limit: u64) -> Result<Vec<EventRecord>, StoreError> {
        self.store.events.recent(limit).await
    }
}
