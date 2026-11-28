//! The engine's decision paths: review, ignore, pin and provider failure.

use bakalibrary_engine::EventKind;
use bakalibrary_store::records::{MatchMethod, OverridePayload, ReleaseState};
use serde_json::json;

use crate::catalog::Answer;
use crate::pipeline_helpers::{engine, key, update_kinds, walk_for_mkv};
use crate::support::{scratch, source_file};

#[tokio::test]
async fn a_low_score_goes_to_review_without_linking() {
    let scratch = scratch().await;
    source_file(&scratch.torrents, "Tremors (1990)/Tremors (1990).mkv");
    let (engine, _) = engine(&scratch, Answer::LowScore);
    let report = engine
        .rescan(
            key("Tremors (1990)"),
            bakalibrary_store::test_helpers::instant(1),
        )
        .await
        .unwrap();
    assert_eq!(report.releases[0].state, ReleaseState::Review);
    let release = scratch
        .store
        .releases
        .find(1, "Tremors (1990)")
        .await
        .unwrap()
        .unwrap();
    let row = scratch
        .store
        .matches
        .get(release.id)
        .await
        .unwrap()
        .unwrap();
    assert_eq!(row.method, MatchMethod::Review);
    assert!(walk_for_mkv(&scratch.output).is_empty());
    assert!(
        update_kinds(&scratch.store)
            .await
            .iter()
            .any(|kind| kind == EventKind::ReleaseReview.as_str())
    );
}

#[tokio::test]
async fn a_search_without_hits_is_a_review_without_a_row() {
    let scratch = scratch().await;
    source_file(&scratch.torrents, "Tremors (1990)/Tremors (1990).mkv");
    let (engine, _) = engine(&scratch, Answer::None);
    let report = engine
        .rescan(
            key("Tremors (1990)"),
            bakalibrary_store::test_helpers::instant(1),
        )
        .await
        .unwrap();
    assert_eq!(report.releases[0].state, ReleaseState::Review);
    let release = scratch
        .store
        .releases
        .find(1, "Tremors (1990)")
        .await
        .unwrap()
        .unwrap();
    assert_eq!(scratch.store.matches.get(release.id).await.unwrap(), None);
}

#[tokio::test]
async fn an_ignore_override_keeps_the_release_out_of_the_library() {
    let scratch = scratch().await;
    source_file(&scratch.torrents, "Tremors (1990)/Tremors (1990).mkv");
    scratch
        .store
        .overrides
        .put(
            "Tremors (1990)",
            &OverridePayload {
                ignore: true,
                ..OverridePayload::default()
            },
            bakalibrary_store::test_helpers::instant(1),
        )
        .await
        .unwrap();
    let (engine, catalog) = engine(&scratch, Answer::Movie);
    let report = engine
        .rescan(
            key("Tremors (1990)"),
            bakalibrary_store::test_helpers::instant(2),
        )
        .await
        .unwrap();
    assert_eq!(report.releases[0].state, ReleaseState::Ignored);
    assert!(catalog.searches().is_empty(), "nothing is searched");
    assert!(walk_for_mkv(&scratch.output).is_empty());
}

#[tokio::test]
async fn an_ignore_override_keeps_output_a_release_linked_before() {
    let scratch = scratch().await;
    source_file(&scratch.torrents, "Tremors (1990)/Tremors (1990).mkv");
    let (engine, _) = engine(&scratch, Answer::Movie);
    let key = key("Tremors (1990)");
    engine
        .rescan(key.clone(), bakalibrary_store::test_helpers::instant(1))
        .await
        .unwrap();
    let link = scratch
        .output
        .join("Movies/Tremors (1990) [tmdbid-9362]/Tremors (1990).mkv");
    assert!(link.is_symlink());

    scratch
        .store
        .overrides
        .put(
            "Tremors (1990)",
            &OverridePayload {
                ignore: true,
                ..OverridePayload::default()
            },
            bakalibrary_store::test_helpers::instant(2),
        )
        .await
        .unwrap();
    engine
        .rescan(key, bakalibrary_store::test_helpers::instant(3))
        .await
        .unwrap();
    assert!(link.is_symlink(), "an unplanned release keeps its rows");
}

#[tokio::test]
async fn a_review_keeps_output_a_release_linked_before() {
    let scratch = scratch().await;
    source_file(&scratch.torrents, "Tremors (1990)/Tremors (1990).mkv");
    let (engine, _) = engine(&scratch, Answer::Movie);
    let key = key("Tremors (1990)");
    engine
        .rescan(key.clone(), bakalibrary_store::test_helpers::instant(1))
        .await
        .unwrap();
    let release = scratch
        .store
        .releases
        .find(1, "Tremors (1990)")
        .await
        .unwrap()
        .unwrap();
    scratch.store.matches.clear(release.id).await.unwrap();
    scratch
        .store
        .releases
        .set_state(release.id, ReleaseState::Review)
        .await
        .unwrap();

    engine
        .rescan(key, bakalibrary_store::test_helpers::instant(2))
        .await
        .unwrap();
    let link = scratch
        .output
        .join("Movies/Tremors (1990) [tmdbid-9362]/Tremors (1990).mkv");
    assert!(
        link.is_symlink(),
        "a review keeps its rows until a person decides"
    );
}

#[tokio::test]
async fn a_pinned_override_matches_without_a_search() {
    let scratch = scratch().await;
    source_file(&scratch.torrents, "Tremors (1990)/Tremors (1990).mkv");
    scratch
        .store
        .overrides
        .put(
            "Tremors (1990)",
            &OverridePayload {
                reference: Some("tmdb-movie:9362".parse().unwrap()),
                ..OverridePayload::default()
            },
            bakalibrary_store::test_helpers::instant(1),
        )
        .await
        .unwrap();
    let (engine, catalog) = engine(&scratch, Answer::None);
    let report = engine
        .rescan(
            key("Tremors (1990)"),
            bakalibrary_store::test_helpers::instant(2),
        )
        .await
        .unwrap();
    assert_eq!(report.releases[0].state, ReleaseState::Matched);
    assert!(catalog.searches().is_empty(), "the pin skips the search");
    let link = scratch
        .output
        .join("Movies/Tremors (1990) [tmdbid-9362]/Tremors (1990).mkv");
    assert!(
        link.is_symlink(),
        "the pin was linked at {}",
        link.display()
    );
}

#[tokio::test]
async fn a_provider_failure_is_reported_and_the_batch_continues() {
    let scratch = scratch().await;
    source_file(&scratch.torrents, "Tremors (1990)/Tremors (1990).mkv");
    let (engine, _) = engine(&scratch, Answer::Failing);
    engine.mark_dirty(
        key("Tremors (1990)"),
        bakalibrary_store::test_helpers::instant(1),
    );
    let report = engine
        .run_due(bakalibrary_store::test_helpers::instant(100))
        .await
        .unwrap();
    assert!(report.releases.is_empty());
    assert_eq!(report.failures.len(), 1);
    assert!(report.failures[0].reason.contains("the provider is down"));
    assert!(report.sync.is_none());
    let release = scratch
        .store
        .releases
        .find(1, "Tremors (1990)")
        .await
        .unwrap()
        .unwrap();
    assert_eq!(release.state, ReleaseState::Pending);
    let events = scratch.store.events.recent(10).await.unwrap();
    let failed = events
        .iter()
        .find(|event| event.kind == EventKind::ReleaseFailed.as_str())
        .expect("a release.failed event");
    assert_eq!(failed.payload["rel_path"], json!("Tremors (1990)"));
}
