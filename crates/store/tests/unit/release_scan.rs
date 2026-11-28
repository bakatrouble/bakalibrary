//! `ReleaseRepo::ensure`, `record_scan` and the path lookups the queue uses.

use bakalibrary_store::records::ReleaseState;
use bakalibrary_store::test_helpers;
use serde_json::json;

use crate::fixtures::source_root;
use crate::support::scratch;

#[tokio::test]
async fn ensure_creates_a_pending_release_once() {
    let scratch = scratch().await;
    test_helpers::seed_source_root(&scratch.store, &source_root(1))
        .await
        .unwrap();
    let first = scratch
        .store
        .releases
        .ensure(1, "Anime/Show", test_helpers::instant(1))
        .await
        .unwrap();
    assert_eq!(first.state, ReleaseState::Pending);
    assert_eq!(first.rel_path, "Anime/Show");
    let second = scratch
        .store
        .releases
        .ensure(1, "Anime/Show", test_helpers::instant(2))
        .await
        .unwrap();
    assert_eq!(second.id, first.id);
    assert_eq!(second.last_scan_at, first.last_scan_at);
}

#[tokio::test]
async fn find_is_scoped_to_the_root_and_path() {
    let scratch = scratch().await;
    test_helpers::seed_source_root(&scratch.store, &source_root(1))
        .await
        .unwrap();
    let release = scratch
        .store
        .releases
        .ensure(1, "Anime/Show", test_helpers::instant(1))
        .await
        .unwrap();
    assert_eq!(
        scratch.store.releases.find(1, "Anime/Show").await.unwrap(),
        Some(release.clone())
    );
    assert_eq!(
        scratch.store.releases.find(1, "Anime/Other").await.unwrap(),
        None
    );
    assert_eq!(
        scratch.store.releases.find(2, "Anime/Show").await.unwrap(),
        None
    );
}

#[tokio::test]
async fn record_scan_stores_the_parse_and_time_without_moving_the_state() {
    let scratch = scratch().await;
    test_helpers::seed_source_root(&scratch.store, &source_root(1))
        .await
        .unwrap();
    let release = scratch
        .store
        .releases
        .ensure(1, "Anime/Show", test_helpers::instant(1))
        .await
        .unwrap();
    scratch
        .store
        .releases
        .record_scan(release.id, &json!({"season": 2}), test_helpers::instant(9))
        .await
        .unwrap();
    let stored = scratch
        .store
        .releases
        .get(release.id)
        .await
        .unwrap()
        .unwrap();
    assert_eq!(stored.parsed, json!({"season": 2}));
    assert_eq!(stored.last_scan_at, test_helpers::instant(9));
    assert_eq!(stored.state, ReleaseState::Pending);
    assert_eq!(scratch.store.releases.list_all().await.unwrap().len(), 1);
}

#[tokio::test]
async fn record_scan_reports_a_missing_release() {
    let scratch = scratch().await;
    let error = scratch
        .store
        .releases
        .record_scan(99, &json!({}), test_helpers::instant(1))
        .await
        .unwrap_err();
    assert!(matches!(
        error,
        bakalibrary_store::StoreError::MissingRelease { id: 99 }
    ));
}
