//! The `EventRepo`: append-only activity rows, newest-first reads and pruning.

use bakalibrary_store::test_helpers;
use serde_json::json;

use crate::support::scratch;

#[tokio::test]
async fn append_assigns_an_increasing_id_and_keeps_the_payload() {
    let scratch = scratch().await;
    let first = scratch
        .store
        .events
        .append(
            test_helpers::instant(1),
            "release.scanned",
            None,
            &json!({"files": 3}),
        )
        .await
        .unwrap();
    let second = scratch
        .store
        .events
        .append(
            test_helpers::instant(2),
            "sync.applied",
            None,
            &json!({"written": 1}),
        )
        .await
        .unwrap();
    assert_eq!(first.id, 1);
    assert_eq!(second.id, 2);
    assert_eq!(first.kind, "release.scanned");
    assert_eq!(first.payload, json!({"files": 3}));
    assert_eq!(first.at, test_helpers::instant(1));
}

#[tokio::test]
async fn recent_returns_newest_first_and_honours_the_limit() {
    let scratch = scratch().await;
    for at in 1..=3 {
        scratch
            .store
            .events
            .append(
                test_helpers::instant(at),
                "release.scanned",
                None,
                &json!({}),
            )
            .await
            .unwrap();
    }
    let recent = scratch.store.events.recent(2).await.unwrap();
    let ids: Vec<i64> = recent.iter().map(|event| event.id).collect();
    assert_eq!(ids, vec![3, 2]);
}

#[tokio::test]
async fn for_release_filters_by_release() {
    let scratch = scratch().await;
    crate::fixtures::seed_root_and_release(&scratch.store, 10, "Anime/Show").await;
    scratch
        .store
        .events
        .append(
            test_helpers::instant(1),
            "release.matched",
            Some(10),
            &json!({}),
        )
        .await
        .unwrap();
    scratch
        .store
        .events
        .append(test_helpers::instant(2), "sync.applied", None, &json!({}))
        .await
        .unwrap();
    let events = scratch.store.events.for_release(10, 10).await.unwrap();
    assert_eq!(events.len(), 1);
    assert_eq!(events[0].release_id, Some(10));
}

#[tokio::test]
async fn prune_before_removes_only_old_rows() {
    let scratch = scratch().await;
    for at in [1, 5, 9] {
        scratch
            .store
            .events
            .append(
                test_helpers::instant(at),
                "release.scanned",
                None,
                &json!({}),
            )
            .await
            .unwrap();
    }
    let removed = scratch
        .store
        .events
        .prune_before(test_helpers::instant(5))
        .await
        .unwrap();
    assert_eq!(removed, 1, "the row at exactly the cutoff stays");
    let left = scratch.store.events.recent(10).await.unwrap();
    assert_eq!(left.len(), 2);
    assert!(
        left.iter()
            .all(|event| event.at >= test_helpers::instant(5))
    );
}

#[tokio::test]
async fn a_cursor_pages_back_through_the_filtered_events() {
    let scratch = scratch().await;
    for index in 1..=5 {
        let kind = if index % 2 == 0 {
            "sync.applied"
        } else {
            "release.scanned"
        };
        scratch
            .store
            .events
            .append(test_helpers::instant(index), kind, None, &json!({}))
            .await
            .unwrap();
    }

    let first = scratch
        .store
        .events
        .filtered(2, None, &["release.scanned"], None)
        .await
        .unwrap();
    assert_eq!(
        first.iter().map(|event| event.id).collect::<Vec<_>>(),
        vec![5, 3]
    );

    let next = scratch
        .store
        .events
        .filtered(2, None, &["release.scanned"], Some(3))
        .await
        .unwrap();
    assert_eq!(
        next.iter().map(|event| event.id).collect::<Vec<_>>(),
        vec![1]
    );
}
