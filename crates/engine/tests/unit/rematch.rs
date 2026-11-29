//! Clearing a stored match and matching the release again.

use bakalibrary_engine::EngineError;
use bakalibrary_schema::MediaKind;
use bakalibrary_store::records::{MatchMethod, MatchRecord, ReleaseState};
use serde_json::json;

use crate::catalog::Answer;
use crate::pipeline_helpers::{engine, key, update_kinds};
use crate::support::{scratch_with_hint, source_file};

/// The stored match of the release at `path`, from the store.
async fn stored(scratch: &crate::support::Scratch, path: &str) -> MatchRecord {
    let release = scratch.store.releases.find(1, path).await.unwrap().unwrap();
    scratch
        .store
        .matches
        .get(release.id)
        .await
        .unwrap()
        .unwrap()
}

#[tokio::test]
async fn a_rescan_keeps_a_wrong_match_and_a_rematch_replaces_it() {
    let scratch = scratch_with_hint("anime").await;
    source_file(
        &scratch.torrents,
        "Shingeki no Kyojin/Shingeki no Kyojin - 01.mkv",
    );
    let (engine, _) = engine(&scratch, Answer::Anime);
    engine
        .rescan(
            key("Shingeki no Kyojin"),
            bakalibrary_store::test_helpers::instant(1),
        )
        .await
        .unwrap();
    let release_id = scratch
        .store
        .releases
        .find(1, "Shingeki no Kyojin")
        .await
        .unwrap()
        .unwrap()
        .id;

    // An earlier run stored another entry; the release is still matched.
    scratch
        .store
        .matches
        .put(&MatchRecord {
            release_id,
            provider: "anilist".to_owned(),
            provider_id: "999".to_owned(),
            kind: MediaKind::Anime,
            season: Some(1),
            episode_offset: 0,
            score: Some(0.5),
            method: MatchMethod::Auto,
            candidates: json!([]),
            decided_at: bakalibrary_store::test_helpers::instant(2),
        })
        .await
        .unwrap();

    engine
        .rescan(
            key("Shingeki no Kyojin"),
            bakalibrary_store::test_helpers::instant(3),
        )
        .await
        .unwrap();
    assert_eq!(
        stored(&scratch, "Shingeki no Kyojin").await.provider_id,
        "999",
        "a plain rescan keeps a matched release's row"
    );

    let report = engine
        .rematch_releases(
            &[release_id],
            Some("alice"),
            bakalibrary_store::test_helpers::instant(4),
        )
        .await
        .unwrap();
    assert_eq!(report.releases[0].state, ReleaseState::Matched);
    assert_eq!(
        stored(&scratch, "Shingeki no Kyojin").await.provider_id,
        "16498"
    );

    let events = scratch.store.events.recent(20).await.unwrap();
    let rematch = events
        .iter()
        .find(|event| event.kind == "release.rematch")
        .expect("a rematch event");
    assert_eq!(rematch.payload["actor"], "alice");
    assert!(
        update_kinds(&scratch.store)
            .await
            .contains(&"release.rematch".to_owned())
    );
}

#[tokio::test]
async fn an_unknown_id_refuses_the_whole_rematch_and_changes_nothing() {
    let scratch = scratch_with_hint("anime").await;
    source_file(
        &scratch.torrents,
        "Shingeki no Kyojin/Shingeki no Kyojin - 01.mkv",
    );
    let (engine, _) = engine(&scratch, Answer::Anime);
    engine
        .rescan(
            key("Shingeki no Kyojin"),
            bakalibrary_store::test_helpers::instant(1),
        )
        .await
        .unwrap();
    let release_id = scratch
        .store
        .releases
        .find(1, "Shingeki no Kyojin")
        .await
        .unwrap()
        .unwrap()
        .id;

    let error = engine
        .rematch_releases(
            &[release_id, 9_999],
            None,
            bakalibrary_store::test_helpers::instant(2),
        )
        .await
        .expect_err("refused");
    assert!(matches!(error, EngineError::MissingRelease { id: 9_999 }));
    assert_eq!(
        stored(&scratch, "Shingeki no Kyojin").await.provider_id,
        "16498",
        "the known release keeps its match"
    );
}
