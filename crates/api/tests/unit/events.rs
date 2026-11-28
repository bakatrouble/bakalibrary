//! The activity history and the SSE contract.

use axum::http::header;
use bakalibrary_engine::{Event, EventKind};
use serde_json::json;
use tower::ServiceExt as _;

use crate::support::{body_json, get, release, scratch, send};
use bakalibrary_store::records::ReleaseState;

#[tokio::test]
async fn published_events_reach_the_history_and_the_sse_frame() {
    let scratch = scratch().await;
    release(&scratch.store, 10, "Anime/Show", ReleaseState::Matched).await;
    let stored = scratch
        .engine
        .events()
        .publish(Event::new(
            EventKind::OverrideWritten,
            time::OffsetDateTime::now_utc(),
            Some(10),
            json!({"actor": "erin", "key": "Anime/Show"}),
        ))
        .await
        .expect("event stored");
    assert!(stored.id > 0);

    let (status, _, body) = send(scratch.router, get("/api/activity?limit=10")).await;
    assert_eq!(status, 200);
    let events = body_json(&body);
    assert_eq!(events[0]["kind"], "override.written");
    assert_eq!(events[0]["payload"]["actor"], "erin");

    let (id, kind, data) = bakalibrary_api::routes::events::frame_data(&stored);
    assert_eq!(id, stored.id.to_string());
    assert_eq!(kind, "override.written");
    let view: serde_json::Value = serde_json::from_str(&data).expect("frame JSON");
    assert_eq!(view["payload"]["actor"], "erin");
}

#[tokio::test]
async fn the_activity_route_filters_by_kind_and_release() {
    let scratch = scratch().await;
    release(&scratch.store, 10, "Anime/A", ReleaseState::Matched).await;
    release(&scratch.store, 11, "Anime/B", ReleaseState::Matched).await;
    for (kind, release_id) in [
        (EventKind::ReleaseScanned, Some(10)),
        (EventKind::ReleaseScanned, Some(11)),
        (EventKind::SyncApplied, None),
    ] {
        scratch
            .engine
            .events()
            .publish(Event::new(
                kind,
                time::OffsetDateTime::now_utc(),
                release_id,
                json!({}),
            ))
            .await
            .expect("event");
    }
    let (_, _, body) = send(scratch.router.clone(), get("/api/activity?release_id=10")).await;
    assert_eq!(body_json(&body).as_array().expect("events").len(), 1);

    let (_, _, body) = send(
        scratch.router,
        get("/api/activity?kind=sync.applied,release.scanned"),
    )
    .await;
    assert_eq!(body_json(&body).as_array().expect("events").len(), 3);
}

#[tokio::test]
async fn the_activity_kind_filter_applies_before_the_limit() {
    let scratch = scratch().await;
    scratch
        .engine
        .events()
        .publish(Event::new(
            EventKind::ReleaseMatched,
            time::OffsetDateTime::now_utc(),
            None,
            json!({}),
        ))
        .await
        .expect("old matching event");
    for _ in 0..5 {
        scratch
            .engine
            .events()
            .publish(Event::new(
                EventKind::ReleaseScanned,
                time::OffsetDateTime::now_utc(),
                None,
                json!({}),
            ))
            .await
            .expect("newer event");
    }
    let (status, _, body) = send(
        scratch.router,
        get("/api/activity?limit=3&kind=release.matched"),
    )
    .await;
    assert_eq!(status, 200);
    let events = body_json(&body);
    assert_eq!(events.as_array().expect("events").len(), 1);
    assert_eq!(events[0]["kind"], "release.matched");
}

#[tokio::test]
async fn the_events_route_is_a_text_event_stream() {
    let scratch = scratch().await;
    let response = scratch
        .router
        .oneshot(get("/api/events"))
        .await
        .expect("router answers");
    assert_eq!(response.status(), 200);
    let content_type = response
        .headers()
        .get(header::CONTENT_TYPE)
        .expect("content type")
        .to_str()
        .expect("ascii");
    assert!(
        content_type.starts_with("text/event-stream"),
        "{content_type}"
    );
}
