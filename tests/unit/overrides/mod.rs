//! The override commands: the review queue, pinning and the TOML copy.

mod file;

use std::collections::BTreeMap;

use bakalibrary::overrides::{OverridesError, ReviewReport, pin};
use bakalibrary_schema::{EpisodeKey, MediaKind, ProviderRef};
use bakalibrary_store::records::{
    MatchMethod, MatchRecord, OverridePayload, ReleaseRecord, ReleaseState, SourceRootRecord,
};
use bakalibrary_store::test_helpers;
use serde_json::json;

use crate::support::{StoreScratch, scratch as scratch_dir, store};

fn at(offset_secs: i64) -> time::OffsetDateTime {
    test_helpers::instant(offset_secs)
}

fn source(id: i64, path: &str) -> SourceRootRecord {
    SourceRootRecord {
        id,
        path: path.to_owned(),
        kind_hint: "auto".to_owned(),
    }
}

fn release(id: i64, root_id: i64, rel_path: &str, state: ReleaseState) -> ReleaseRecord {
    ReleaseRecord {
        id,
        root_id,
        rel_path: rel_path.to_owned(),
        state,
        parsed: json!({}),
        last_scan_at: at(1),
    }
}

async fn seed(scratch: &StoreScratch, roots: &[(i64, &str)], releases: &[ReleaseRecord]) {
    for (id, path) in roots {
        test_helpers::seed_source_root(&scratch.store, &source(*id, path))
            .await
            .unwrap();
    }
    for release in releases {
        test_helpers::seed_release(&scratch.store, release)
            .await
            .unwrap();
    }
}

fn suggestion(release_id: i64, score: Option<f64>) -> MatchRecord {
    MatchRecord {
        release_id,
        provider: "anilist".to_owned(),
        provider_id: "154587".to_owned(),
        kind: MediaKind::Anime,
        season: Some(1),
        episode_offset: 0,
        score,
        method: MatchMethod::Review,
        candidates: json!([]),
        decided_at: at(2),
    }
}

fn full_payload() -> OverridePayload {
    OverridePayload {
        reference: Some("anilist:154587".parse().expect("a provider ref")),
        kind: Some(MediaKind::Anime),
        season: Some(2),
        offset: Some(-1),
        files: BTreeMap::from([(
            "Anime/Frieren/Frieren - 01.mkv".to_owned(),
            EpisodeKey::new(2, 1),
        )]),
        sidecars: BTreeMap::from([(
            "Anime/Frieren/RUS Subs/Frieren - 01.ass".to_owned(),
            "Anime/Frieren/Frieren - 01.mkv".to_owned(),
        )]),
        ignore: false,
        prefer: true,
        keep: true,
    }
}

#[tokio::test]
async fn review_renders_the_queue_with_and_without_a_suggestion() {
    let scratch = store().await;
    seed(
        &scratch,
        &[(1, "/anime")],
        &[
            release(10, 1, "Anime/Alpha", ReleaseState::Review),
            release(11, 1, "Anime/Zeta", ReleaseState::Review),
            release(12, 1, "Anime/Matched", ReleaseState::Matched),
        ],
    )
    .await;
    test_helpers::seed_match(&scratch.store, &suggestion(11, Some(0.723)))
        .await
        .unwrap();

    let text = ReviewReport::load(&scratch.store).await.unwrap().render();

    assert_eq!(
        text,
        "release \"Anime/Alpha\"\n\
         \x20 no candidates\n\
         release \"Anime/Zeta\"\n\
         \x20 suggestion anilist:154587 kind=anime season=1 score=0.7230\n\
         review queue: 2 releases\n"
    );
}

#[tokio::test]
async fn review_of_an_empty_queue_says_so() {
    let scratch = store().await;
    let text = ReviewReport::load(&scratch.store).await.unwrap().render();
    assert_eq!(text, "review queue: 0 releases\n");
}

#[tokio::test]
async fn pin_writes_the_override_the_match_and_the_state() {
    let scratch = store().await;
    seed(
        &scratch,
        &[(1, "/anime")],
        &[release(10, 1, "Anime/Frieren", ReleaseState::Review)],
    )
    .await;

    let outcome = pin(&scratch.store, "Anime/Frieren", "anilist:154587", at(30))
        .await
        .unwrap();

    assert_eq!(
        outcome.reference,
        "anilist:154587".parse::<ProviderRef>().unwrap()
    );
    assert_eq!(outcome.releases, 1);
    assert_eq!(outcome.render(), "pinned to anilist:154587 (1 release)\n");
    let override_record = scratch
        .store
        .overrides
        .get("Anime/Frieren")
        .await
        .unwrap()
        .expect("the rule");
    assert_eq!(
        override_record.decoded_payload().unwrap(),
        OverridePayload {
            reference: Some("anilist:154587".parse().unwrap()),
            kind: Some(MediaKind::Anime),
            ..OverridePayload::default()
        }
    );
    let matched = scratch.store.matches.get(10).await.unwrap().unwrap();
    assert_eq!(matched.method, MatchMethod::Override);
    assert_eq!(matched.provider, "anilist");
    assert_eq!(matched.provider_id, "154587");
    assert_eq!(matched.score, None, "a manual pin has no score");
    assert_eq!(
        scratch.store.releases.get(10).await.unwrap().unwrap().state,
        ReleaseState::Matched
    );
}

#[tokio::test]
async fn pin_covers_every_release_with_the_same_path() {
    let scratch = store().await;
    seed(
        &scratch,
        &[(1, "/anime"), (2, "/anime-copy")],
        &[
            release(10, 1, "Frieren", ReleaseState::Review),
            release(11, 2, "Frieren", ReleaseState::Review),
        ],
    )
    .await;

    let outcome = pin(&scratch.store, "Frieren", "tmdb-tv:209867", at(30))
        .await
        .unwrap();

    assert_eq!(outcome.releases, 2);
    assert_eq!(outcome.render(), "pinned to tmdb-tv:209867 (2 releases)\n");
    for id in [10, 11] {
        let matched = scratch.store.matches.get(id).await.unwrap().unwrap();
        assert_eq!(matched.method, MatchMethod::Override);
        assert_eq!(matched.provider, "tmdb");
        assert_eq!(matched.kind, MediaKind::Show);
        assert_eq!(
            scratch.store.releases.get(id).await.unwrap().unwrap().state,
            ReleaseState::Matched
        );
    }
}

#[tokio::test]
async fn pin_rejects_an_unknown_release_and_a_bad_ref() {
    let scratch = store().await;
    let error = pin(&scratch.store, "Anime/Nope", "anilist:1", at(30))
        .await
        .unwrap_err();
    assert!(
        matches!(error, OverridesError::UnknownRelease { .. }),
        "{error:?}"
    );

    let error = pin(&scratch.store, "Anime/Nope", "anilist", at(30))
        .await
        .unwrap_err();
    assert!(matches!(error, OverridesError::ProviderRef(_)), "{error:?}");
}

/// `run` is the synchronous entry point, so the test owns the runtime that
/// seeds and then reads the database around it.
#[test]
fn run_pins_through_the_configured_state_folder() {
    use bakalibrary::cli::{Cli, Command};

    let folder = scratch_dir();
    let state = folder.path.join("state");
    let config_path = folder.path.join("config.toml");
    std::fs::write(
        &config_path,
        format!("state_dir = {:?}\n", state.to_string_lossy()),
    )
    .unwrap();
    let runtime = tokio::runtime::Runtime::new().unwrap();
    runtime.block_on(async {
        let store = test_helpers::connect_db_file(&state.join("bakalibrary.db"))
            .await
            .unwrap();
        test_helpers::seed_source_root(&store, &source(1, "/anime"))
            .await
            .unwrap();
        test_helpers::seed_release(
            &store,
            &release(10, 1, "Anime/Frieren", ReleaseState::Review),
        )
        .await
        .unwrap();
    });

    bakalibrary::run(&Cli {
        config: Some(config_path),
        command: Some(Command::Pin {
            release: "Anime/Frieren".to_owned(),
            reference: "anilist:154587".to_owned(),
        }),
    })
    .unwrap();

    runtime.block_on(async {
        let store = test_helpers::connect_db_file(&state.join("bakalibrary.db"))
            .await
            .unwrap();
        assert_eq!(
            store.releases.get(10).await.unwrap().unwrap().state,
            ReleaseState::Matched
        );
        assert!(
            store
                .overrides
                .get("Anime/Frieren")
                .await
                .unwrap()
                .is_some()
        );
    });
}
