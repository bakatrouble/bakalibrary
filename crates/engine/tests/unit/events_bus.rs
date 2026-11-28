//! The event bus: write to the activity log, then broadcast.

use bakalibrary_engine::{Event, EventKind, Events};
use bakalibrary_store::records::EventRecord;
use bakalibrary_store::test_helpers;
use serde_json::json;

use crate::support::{release, scratch};

#[tokio::test]
async fn publish_stores_the_row_and_broadcasts_it_with_the_stored_id() {
    let scratch = scratch().await;
    release(&scratch.store, 7, "Anime/Show").await;
    let events = Events::new(scratch.store.clone(), 8);
    let mut receiver = events.subscribe();
    let published = events
        .publish(Event::new(
            EventKind::ReleaseMatched,
            test_helpers::instant(3),
            Some(7),
            json!({"provider": "tmdb"}),
        ))
        .await
        .unwrap();
    assert_eq!(published.id, 1);
    let broadcast = receiver.recv().await.unwrap();
    assert_eq!(broadcast, published);
    assert_eq!(broadcast.kind.as_str(), "release.matched");
    let stored = scratch.store.events.recent(5).await.unwrap();
    assert_eq!(stored.len(), 1);
    assert_eq!(stored[0].id, 1);
    assert_eq!(stored[0].kind, "release.matched");
    assert_eq!(stored[0].release_id, Some(7));
}

#[tokio::test]
async fn publish_without_a_subscriber_still_writes_the_history() {
    let scratch = scratch().await;
    let events = Events::new(scratch.store.clone(), 1);
    events
        .publish(Event::new(
            EventKind::SyncApplied,
            test_helpers::instant(1),
            None,
            json!({"written": 2}),
        ))
        .await
        .unwrap();
    let recent = events.recent(10).await.unwrap();
    assert_eq!(recent.len(), 1);
    assert_eq!(recent[0].kind, "sync.applied");
}

#[test]
fn every_kind_round_trips_through_its_text_form() {
    let kinds = [
        EventKind::ReleaseScanned,
        EventKind::ReleaseMatched,
        EventKind::ReleaseReview,
        EventKind::ReleaseIgnored,
        EventKind::ReleaseEmpty,
        EventKind::ReleaseSkipped,
        EventKind::ReleaseLinked,
        EventKind::ReleaseFailed,
        EventKind::SyncApplied,
        EventKind::WatchRescan,
    ];
    for kind in kinds {
        assert_eq!(EventKind::parse(kind.as_str()), Some(kind));
        assert_eq!(serde_json::to_value(kind).unwrap(), json!(kind.as_str()));
    }
    assert_eq!(EventKind::parse("other.thing"), None);
}

#[test]
fn a_stored_row_becomes_an_event_only_for_a_known_kind() {
    let record = EventRecord {
        id: 4,
        at: test_helpers::instant(1),
        kind: "release.review".to_owned(),
        release_id: Some(2),
        payload: json!({"candidates": 3}),
    };
    let event = Event::from_record(&record).unwrap();
    assert_eq!(event.id, 4);
    assert_eq!(event.kind, EventKind::ReleaseReview);
    assert_eq!(event.release_id, Some(2));
    let unknown = EventRecord {
        kind: "future.kind".to_owned(),
        ..record
    };
    assert!(Event::from_record(&unknown).is_none());
}
