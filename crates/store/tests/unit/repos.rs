//! The `ReleaseRepo` and `MatchRepo`: state moves, decision writes and the
//! review queue view.

use bakalibrary_schema::MediaKind;
use bakalibrary_store::StoreError;
use bakalibrary_store::records::{MatchMethod, MatchRecord, ReleaseRecord, ReleaseState};
use bakalibrary_store::test_helpers;
use serde_json::json;

use crate::fixtures::source_root;
use crate::support::scratch;

fn release(id: i64, rel_path: &str, state: ReleaseState) -> ReleaseRecord {
    ReleaseRecord {
        id,
        root_id: 1,
        rel_path: rel_path.to_owned(),
        state,
        parsed: json!({"titles": [rel_path]}),
        last_scan_at: test_helpers::instant(1),
    }
}

fn matched(release_id: i64, method: MatchMethod, score: Option<f64>) -> MatchRecord {
    MatchRecord {
        release_id,
        provider: "anilist".to_owned(),
        provider_id: "154587".to_owned(),
        kind: MediaKind::Anime,
        season: Some(1),
        episode_offset: 0,
        score,
        method,
        candidates: json!([{"candidate": {"provider_id": "154587"}, "score": score}]),
        decided_at: test_helpers::instant(2),
    }
}

#[tokio::test]
async fn a_release_is_read_back_by_id() {
    let scratch = scratch().await;
    let seeded = release(10, "Anime/Frieren", ReleaseState::Pending);
    test_helpers::seed_source_root(&scratch.store, &source_root(1))
        .await
        .unwrap();
    test_helpers::seed_release(&scratch.store, &seeded)
        .await
        .unwrap();

    assert_eq!(scratch.store.releases.get(10).await.unwrap(), Some(seeded));
    assert_eq!(scratch.store.releases.get(11).await.unwrap(), None);
}

#[tokio::test]
async fn releases_are_listed_by_state_in_path_order() {
    let scratch = scratch().await;
    test_helpers::seed_source_root(&scratch.store, &source_root(1))
        .await
        .unwrap();
    for (id, path, state) in [
        (10, "Anime/Zeta", ReleaseState::Review),
        (11, "Anime/Alpha", ReleaseState::Review),
        (12, "Anime/Beta", ReleaseState::Matched),
    ] {
        test_helpers::seed_release(&scratch.store, &release(id, path, state))
            .await
            .unwrap();
    }

    let review = scratch
        .store
        .releases
        .list(ReleaseState::Review)
        .await
        .unwrap();
    let paths: Vec<&str> = review.iter().map(|item| item.rel_path.as_str()).collect();
    assert_eq!(paths, ["Anime/Alpha", "Anime/Zeta"]);
}

#[tokio::test]
async fn set_state_moves_one_release() {
    let scratch = scratch().await;
    test_helpers::seed_source_root(&scratch.store, &source_root(1))
        .await
        .unwrap();
    test_helpers::seed_release(
        &scratch.store,
        &release(10, "Anime/Frieren", ReleaseState::Pending),
    )
    .await
    .unwrap();

    scratch
        .store
        .releases
        .set_state(10, ReleaseState::Empty)
        .await
        .unwrap();
    assert_eq!(
        scratch.store.releases.get(10).await.unwrap().unwrap().state,
        ReleaseState::Empty
    );
}

#[tokio::test]
async fn set_state_on_a_missing_release_fails() {
    let scratch = scratch().await;
    let error = scratch
        .store
        .releases
        .set_state(99, ReleaseState::Review)
        .await
        .unwrap_err();
    assert!(
        matches!(error, StoreError::MissingRelease { id: 99 }),
        "got {error:?}"
    );
}

#[tokio::test]
async fn a_match_round_trips_with_its_candidates_and_method() {
    let scratch = scratch().await;
    matched_release(&scratch.store, 10).await;
    let record = matched(10, MatchMethod::Review, Some(0.72));

    scratch.store.matches.put(&record).await.unwrap();
    assert_eq!(scratch.store.matches.get(10).await.unwrap(), Some(record));
}

#[tokio::test]
async fn put_replaces_the_row_instead_of_adding_one() {
    let scratch = scratch().await;
    matched_release(&scratch.store, 10).await;
    scratch
        .store
        .matches
        .put(&matched(10, MatchMethod::Review, Some(0.72)))
        .await
        .unwrap();
    let accepted = matched(10, MatchMethod::Auto, Some(0.97));
    scratch.store.matches.put(&accepted).await.unwrap();

    assert_eq!(scratch.store.matches.get(10).await.unwrap(), Some(accepted));
    assert_eq!(
        test_helpers::count_rows(&scratch.store, "match")
            .await
            .unwrap(),
        1
    );
}

#[tokio::test]
async fn apply_writes_the_match_and_the_state_together() {
    let scratch = scratch().await;
    matched_release(&scratch.store, 10).await;
    let record = matched(10, MatchMethod::Auto, Some(0.97));

    scratch
        .store
        .matches
        .apply(&record, ReleaseState::Matched)
        .await
        .unwrap();

    assert_eq!(scratch.store.matches.get(10).await.unwrap(), Some(record));
    assert_eq!(
        scratch.store.releases.get(10).await.unwrap().unwrap().state,
        ReleaseState::Matched
    );
}

#[tokio::test]
async fn apply_rejects_a_missing_release_and_writes_nothing() {
    let scratch = scratch().await;
    test_helpers::seed_source_root(&scratch.store, &source_root(1))
        .await
        .unwrap();

    let error = scratch
        .store
        .matches
        .apply(
            &matched(99, MatchMethod::Auto, Some(0.97)),
            ReleaseState::Matched,
        )
        .await
        .unwrap_err();

    assert!(
        matches!(error, StoreError::MissingRelease { id: 99 }),
        "got {error:?}"
    );
    assert_eq!(
        test_helpers::count_rows(&scratch.store, "match")
            .await
            .unwrap(),
        0,
        "the failed apply is rolled back"
    );
}

#[tokio::test]
async fn clear_removes_a_stale_row() {
    let scratch = scratch().await;
    matched_release(&scratch.store, 10).await;
    scratch
        .store
        .matches
        .put(&matched(10, MatchMethod::Auto, Some(0.97)))
        .await
        .unwrap();

    scratch.store.matches.clear(10).await.unwrap();
    assert_eq!(scratch.store.matches.get(10).await.unwrap(), None);
    assert_eq!(
        test_helpers::count_rows(&scratch.store, "match")
            .await
            .unwrap(),
        0
    );
}

#[tokio::test]
async fn the_review_queue_holds_review_releases_with_or_without_a_suggestion() {
    let scratch = scratch().await;
    test_helpers::seed_source_root(&scratch.store, &source_root(1))
        .await
        .unwrap();
    test_helpers::seed_release(
        &scratch.store,
        &release(10, "Anime/Zeta", ReleaseState::Review),
    )
    .await
    .unwrap();
    test_helpers::seed_release(
        &scratch.store,
        &release(11, "Anime/Alpha", ReleaseState::Review),
    )
    .await
    .unwrap();
    test_helpers::seed_release(
        &scratch.store,
        &release(12, "Anime/Beta", ReleaseState::Matched),
    )
    .await
    .unwrap();
    let suggestion = matched(10, MatchMethod::Review, Some(0.72));
    test_helpers::seed_match(&scratch.store, &suggestion)
        .await
        .unwrap();
    test_helpers::seed_match(&scratch.store, &matched(12, MatchMethod::Auto, Some(0.97)))
        .await
        .unwrap();

    let queue = scratch.store.matches.review_queue().await.unwrap();
    assert_eq!(queue.len(), 2, "the matched release is not in the queue");
    assert_eq!(queue[0].release.rel_path, "Anime/Alpha");
    assert_eq!(queue[0].suggestion, None, "the search found nothing");
    assert_eq!(queue[1].release.rel_path, "Anime/Zeta");
    assert_eq!(queue[1].suggestion, Some(suggestion));
}

#[tokio::test]
async fn a_review_without_a_candidate_clears_a_stale_row() {
    let scratch = scratch().await;
    matched_release(&scratch.store, 10).await;
    scratch
        .store
        .matches
        .apply(
            &matched(10, MatchMethod::Auto, Some(0.97)),
            ReleaseState::Matched,
        )
        .await
        .unwrap();

    scratch
        .store
        .matches
        .review_without_candidate(10)
        .await
        .unwrap();

    assert_eq!(scratch.store.matches.get(10).await.unwrap(), None);
    assert_eq!(
        scratch.store.releases.get(10).await.unwrap().unwrap().state,
        ReleaseState::Review
    );
    assert_eq!(
        test_helpers::count_rows(&scratch.store, "match")
            .await
            .unwrap(),
        0
    );
}

#[tokio::test]
async fn a_review_without_a_candidate_on_a_missing_release_fails() {
    let scratch = scratch().await;
    let error = scratch
        .store
        .matches
        .review_without_candidate(99)
        .await
        .unwrap_err();
    assert!(
        matches!(error, StoreError::MissingRelease { id: 99 }),
        "got {error:?}"
    );
}

/// Seed a source root and a pending release so a match can reference it.
async fn matched_release(store: &bakalibrary_store::Store, id: i64) {
    test_helpers::seed_source_root(store, &source_root(1))
        .await
        .unwrap();
    test_helpers::seed_release(store, &release(id, "Anime/Frieren", ReleaseState::Pending))
        .await
        .unwrap();
}
