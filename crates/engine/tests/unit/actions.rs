//! The engine actions the API calls: pin, override, preview and apply.

use std::collections::BTreeMap;
use std::sync::Arc;

use async_trait::async_trait;
use bakalibrary_engine::pipeline::CatalogError;
use bakalibrary_engine::{Catalog, Engine, PinFields, ProviderBudget};
use bakalibrary_matcher::candidate::Candidate;
use bakalibrary_schema::{EpisodeKey, MediaKind, ProviderKind, ProviderRef};
use bakalibrary_store::records::{OverridePayload, ReleaseState};

use crate::support::{NoArtwork, cache, matched, movie_payload, release, scratch, source_file};

/// A catalog that never answers; these actions need no provider.
struct NoCatalog;

#[async_trait]
impl Catalog for NoCatalog {
    async fn budgets(&self) -> Vec<ProviderBudget> {
        Vec::new()
    }

    async fn search_anilist(&self, _query: &str) -> Result<Vec<Candidate>, CatalogError> {
        Err(CatalogError::Missing("no provider in this test".to_owned()))
    }

    async fn anilist_media(
        &self,
        _id: i32,
    ) -> Result<Option<bakalibrary_providers::anilist::Media>, CatalogError> {
        Ok(None)
    }

    async fn search_tmdb(
        &self,
        _kind: MediaKind,
        _query: &str,
        _year: Option<i32>,
    ) -> Result<Vec<Candidate>, CatalogError> {
        Err(CatalogError::Missing("no provider in this test".to_owned()))
    }

    async fn warm(&self, _candidate: &Candidate) -> Result<(), CatalogError> {
        Ok(())
    }
}

fn engine(scratch: &crate::support::Scratch) -> Engine {
    Engine::new(
        scratch.store.clone(),
        Arc::new(NoCatalog),
        Arc::new(NoArtwork),
        crate::support::config(&scratch.output),
    )
}

#[tokio::test]
async fn a_pin_writes_the_rule_the_match_and_an_actor_event() {
    let scratch = scratch().await;
    release(&scratch.store, 10, "Tremors (1990)").await;
    scratch
        .store
        .releases
        .set_state(10, ReleaseState::Review)
        .await
        .expect("review");
    let engine = engine(&scratch);
    let result = engine
        .pin_release(
            10,
            ProviderRef::new(ProviderKind::TmdbMovie, 9362),
            PinFields {
                kind: Some(MediaKind::Movie),
                season: Some(1),
                offset: Some(3),
            },
            Some("alice"),
            bakalibrary_store::test_helpers::instant(5),
        )
        .await
        .expect("pin");
    assert_eq!(result.releases, 1);

    let rule = scratch
        .store
        .overrides
        .get("Tremors (1990)")
        .await
        .expect("rule")
        .expect("stored");
    assert_eq!(rule.payload["ref"], "tmdb-movie:9362");
    let row = scratch
        .store
        .matches
        .get(10)
        .await
        .expect("match")
        .expect("row");
    assert_eq!(
        row.method,
        bakalibrary_store::records::MatchMethod::Override
    );
    assert_eq!(row.season, Some(1));
    assert_eq!(row.episode_offset, 3);
    assert_eq!(
        scratch
            .store
            .releases
            .get(10)
            .await
            .expect("release")
            .expect("row")
            .state,
        ReleaseState::Matched
    );
    let events = scratch.store.events.recent(10).await.expect("events");
    assert_eq!(events[0].kind, "release.matched");
    assert_eq!(events[0].payload["actor"], "alice");
    assert_eq!(events[0].payload["ref"], "tmdb-movie:9362");
}

#[tokio::test]
async fn a_pin_keeps_the_file_and_sidecar_overrides() {
    let scratch = scratch().await;
    release(&scratch.store, 10, "Tremors (1990)").await;
    scratch
        .store
        .releases
        .set_state(10, ReleaseState::Review)
        .await
        .expect("review");
    let mut files = BTreeMap::new();
    files.insert("Tremors (1990)/film.mkv".to_owned(), EpisodeKey::new(2, 5));
    let mut sidecars = BTreeMap::new();
    sidecars.insert(
        "Tremors (1990)/film.rus.srt".to_owned(),
        "Tremors (1990)/film.mkv".to_owned(),
    );
    let existing = OverridePayload {
        files: files.clone(),
        sidecars: sidecars.clone(),
        prefer: true,
        keep: true,
        ..OverridePayload::default()
    };
    scratch
        .store
        .overrides
        .put(
            "Tremors (1990)",
            &existing,
            bakalibrary_store::test_helpers::instant(1),
        )
        .await
        .expect("existing override");

    engine(&scratch)
        .pin_release(
            10,
            ProviderRef::new(ProviderKind::TmdbMovie, 9362),
            PinFields {
                kind: Some(MediaKind::Movie),
                season: Some(2),
                offset: None,
            },
            None,
            bakalibrary_store::test_helpers::instant(5),
        )
        .await
        .expect("pin");

    let rule = scratch
        .store
        .overrides
        .get("Tremors (1990)")
        .await
        .expect("rule")
        .expect("stored");
    let payload = rule.decoded_payload().expect("payload");
    assert_eq!(payload.files, files, "the pin dropped the file keys");
    assert_eq!(
        payload.sidecars, sidecars,
        "the pin dropped the sidecar moves"
    );
    assert!(payload.prefer, "the pin dropped the prefer flag");
    assert!(payload.keep, "the pin dropped the keep flag");
    assert_eq!(payload.season, Some(2), "the pin did not write the season");
}

#[tokio::test]
async fn an_ignore_override_marks_the_release_ignored() {
    let scratch = scratch().await;
    release(&scratch.store, 10, "Anime/Show").await;
    let engine = engine(&scratch);
    let payload = OverridePayload {
        ignore: true,
        ..OverridePayload::default()
    };
    engine
        .write_override(
            10,
            payload,
            Some("bob"),
            bakalibrary_store::test_helpers::instant(5),
        )
        .await
        .expect("override");
    assert_eq!(
        scratch
            .store
            .releases
            .get(10)
            .await
            .expect("release")
            .expect("row")
            .state,
        ReleaseState::Ignored
    );
    let events = scratch.store.events.recent(10).await.expect("events");
    assert_eq!(events[0].kind, "override.written");
    assert_eq!(events[0].payload["actor"], "bob");
    assert_eq!(events[0].payload["payload"]["ignore"], true);
}

#[tokio::test]
async fn a_reference_override_links_and_a_plain_rule_pends() {
    let scratch = scratch().await;
    release(&scratch.store, 10, "Tremors (1990)").await;
    scratch
        .store
        .releases
        .set_state(10, ReleaseState::Review)
        .await
        .expect("review");
    let engine = engine(&scratch);
    let reference = OverridePayload {
        reference: Some(ProviderRef::new(ProviderKind::TmdbMovie, 9362)),
        kind: Some(MediaKind::Movie),
        ..OverridePayload::default()
    };
    engine
        .write_override(
            10,
            reference,
            None,
            bakalibrary_store::test_helpers::instant(5),
        )
        .await
        .expect("reference rule");
    assert_eq!(
        scratch
            .store
            .releases
            .get(10)
            .await
            .expect("release")
            .expect("row")
            .state,
        ReleaseState::Matched
    );

    let files = OverridePayload {
        files: [(
            "Tremors (1990)/Tremors.mkv".to_owned(),
            "s01e01".parse().expect("key"),
        )]
        .into_iter()
        .collect(),
        ..OverridePayload::default()
    };
    engine
        .write_override(10, files, None, bakalibrary_store::test_helpers::instant(6))
        .await
        .expect("file rule");
    assert_eq!(
        scratch
            .store
            .releases
            .get(10)
            .await
            .expect("release")
            .expect("row")
            .state,
        ReleaseState::Pending
    );
}

#[tokio::test]
async fn preview_and_apply_use_the_stored_library() {
    let scratch = scratch().await;
    source_file(&scratch.torrents, "Tremors (1990)/Tremors (1990).mkv");
    release(&scratch.store, 10, "Tremors (1990)").await;
    matched(&scratch.store, 10, "tmdb", "9362", MediaKind::Movie).await;
    cache(
        &scratch.store,
        "tmdb",
        "movie/9362",
        MediaKind::Movie,
        movie_payload(),
    )
    .await;
    let engine = engine(&scratch);
    let preview = engine.preview().await.expect("preview");
    assert_eq!(preview.linked.releases.len(), 1);
    assert!(
        preview.linked.skipped.is_empty(),
        "{:?}",
        preview.linked.skipped
    );
    assert!(
        preview
            .plan
            .operations()
            .iter()
            .any(|operation| operation.path.ends_with("Tremors (1990).mkv"))
    );
    assert!(
        scratch
            .store
            .manifest
            .list()
            .await
            .expect("manifest")
            .is_empty()
    );

    let report = engine
        .apply_now(Some("carol"), bakalibrary_store::test_helpers::instant(7))
        .await
        .expect("apply");
    assert!(report.written >= 3);
    assert!(
        !scratch
            .store
            .manifest
            .list()
            .await
            .expect("manifest")
            .is_empty()
    );
    let events = scratch.store.events.recent(50).await.expect("events");
    let applied = events
        .iter()
        .find(|event| event.kind == "sync.applied")
        .expect("sync event");
    assert_eq!(applied.payload["actor"], "carol");
}

#[tokio::test]
async fn an_imported_rule_set_is_merged_with_one_actor_event() {
    let scratch = scratch().await;
    release(&scratch.store, 10, "Anime/A").await;
    let engine = engine(&scratch);
    let imported = engine
        .import_overrides(
            vec![
                (
                    "Anime/A".to_owned(),
                    OverridePayload {
                        prefer: true,
                        ..OverridePayload::default()
                    },
                ),
                (
                    "Anime/B".to_owned(),
                    OverridePayload {
                        ignore: true,
                        ..OverridePayload::default()
                    },
                ),
            ],
            Some("dave"),
            bakalibrary_store::test_helpers::instant(9),
        )
        .await
        .expect("import");
    assert_eq!(imported, 2);
    assert!(
        scratch
            .store
            .overrides
            .get("Anime/A")
            .await
            .expect("rule")
            .is_some_and(|rule| rule.payload["prefer"] == true)
    );
    // An import leaves the release state to the next pipeline pass.
    assert_eq!(
        scratch
            .store
            .releases
            .get(10)
            .await
            .expect("release")
            .expect("row")
            .state,
        ReleaseState::Matched
    );
    let events = scratch.store.events.recent(10).await.expect("events");
    assert_eq!(events[0].kind, "override.written");
    assert_eq!(events[0].payload["imported"], 2);
    assert_eq!(events[0].payload["actor"], "dave");
}

#[tokio::test]
async fn a_prefer_override_switches_the_duplicate_without_a_rescan() {
    let scratch = scratch().await;
    source_file(&scratch.torrents, "Tremors (1990) BDRip/Tremors (1990).mkv");
    source_file(&scratch.torrents, "Tremors (1990) WEB/Tremors (1990).mkv");
    release(&scratch.store, 10, "Tremors (1990) BDRip").await;
    release(&scratch.store, 11, "Tremors (1990) WEB").await;
    matched(&scratch.store, 10, "tmdb", "9362", MediaKind::Movie).await;
    matched(&scratch.store, 11, "tmdb", "9362", MediaKind::Movie).await;
    cache(
        &scratch.store,
        "tmdb",
        "movie/9362",
        MediaKind::Movie,
        movie_payload(),
    )
    .await;
    let engine = engine(&scratch);

    engine
        .write_override(
            11,
            OverridePayload {
                prefer: true,
                ..OverridePayload::default()
            },
            Some("alice"),
            bakalibrary_store::test_helpers::instant(5),
        )
        .await
        .expect("prefer rule");

    // `prefer` steers the duplicate ranking, not the match, so the release
    // keeps the state that makes the linking stage consider it.
    assert_eq!(
        scratch
            .store
            .releases
            .get(11)
            .await
            .expect("release")
            .expect("row")
            .state,
        ReleaseState::Matched
    );

    let preview = engine.preview().await.expect("preview");
    let targets: Vec<&str> = preview
        .linked
        .releases
        .iter()
        .flat_map(|release| release.entries.iter())
        .filter_map(|entry| match &entry.content {
            bakalibrary_schema::DesiredContent::Symlink { target } => Some(target.as_str()),
            _ => None,
        })
        .collect();
    assert!(
        targets
            .iter()
            .any(|target| target.ends_with("Tremors (1990) WEB/Tremors (1990).mkv")),
        "{targets:?}"
    );
    assert!(
        !targets
            .iter()
            .any(|target| target.ends_with("Tremors (1990) BDRip/Tremors (1990).mkv")),
        "{targets:?}"
    );
    assert_eq!(preview.linked.duplicates.duplicate_count(), 1);
}

#[tokio::test]
async fn a_merged_prefer_override_keeps_the_release_matched() {
    let scratch = scratch().await;
    release(&scratch.store, 10, "Anime/A").await;
    let mut files = BTreeMap::new();
    files.insert("Anime/A/A - 01.mkv".to_owned(), EpisodeKey::new(1, 2));
    scratch
        .store
        .overrides
        .put(
            "Anime/A",
            &OverridePayload {
                files: files.clone(),
                ..OverridePayload::default()
            },
            bakalibrary_store::test_helpers::instant(1),
        )
        .await
        .expect("stored rule");
    let engine = engine(&scratch);

    // The switch-in sends the rule it read, with prefer added: the file key
    // is unchanged, so this is still a preference write.
    engine
        .write_override(
            10,
            OverridePayload {
                files: files.clone(),
                prefer: true,
                ..OverridePayload::default()
            },
            Some("alice"),
            bakalibrary_store::test_helpers::instant(5),
        )
        .await
        .expect("prefer write");
    assert_eq!(
        scratch
            .store
            .releases
            .get(10)
            .await
            .expect("release")
            .expect("row")
            .state,
        ReleaseState::Matched
    );

    // Changing the key does need the pipeline, so the release recomputes.
    let mut changed = files;
    changed.insert("Anime/A/A - 02.mkv".to_owned(), EpisodeKey::new(1, 3));
    engine
        .write_override(
            10,
            OverridePayload {
                files: changed,
                prefer: true,
                ..OverridePayload::default()
            },
            None,
            bakalibrary_store::test_helpers::instant(6),
        )
        .await
        .expect("file write");
    assert_eq!(
        scratch
            .store
            .releases
            .get(10)
            .await
            .expect("release")
            .expect("row")
            .state,
        ReleaseState::Pending
    );
}

#[tokio::test]
async fn clearing_a_prefer_only_rule_removes_it_and_leaves_the_state() {
    let scratch = scratch().await;
    source_file(&scratch.torrents, "Tremors (1990) BDRip/Tremors (1990).mkv");
    source_file(&scratch.torrents, "Tremors (1990) WEB/Tremors (1990).mkv");
    release(&scratch.store, 10, "Tremors (1990) BDRip").await;
    release(&scratch.store, 11, "Tremors (1990) WEB").await;
    matched(&scratch.store, 10, "tmdb", "9362", MediaKind::Movie).await;
    matched(&scratch.store, 11, "tmdb", "9362", MediaKind::Movie).await;
    cache(
        &scratch.store,
        "tmdb",
        "movie/9362",
        MediaKind::Movie,
        movie_payload(),
    )
    .await;
    let engine = engine(&scratch);
    engine
        .write_override(
            11,
            OverridePayload {
                prefer: true,
                ..OverridePayload::default()
            },
            Some("alice"),
            bakalibrary_store::test_helpers::instant(5),
        )
        .await
        .expect("prefer rule");

    let removed = engine
        .clear_override(
            11,
            Some("alice"),
            bakalibrary_store::test_helpers::instant(6),
        )
        .await
        .expect("clear");
    assert!(removed);
    assert!(
        scratch
            .store
            .overrides
            .resolve("Tremors (1990) WEB")
            .await
            .expect("resolve")
            .is_none()
    );
    // Removing a preference-only rule steers the duplicate ranking, not the
    // match, so the release keeps the state the linking stage reads.
    assert_eq!(
        scratch
            .store
            .releases
            .get(11)
            .await
            .expect("release")
            .expect("row")
            .state,
        ReleaseState::Matched
    );

    // The source order decides again, with neither release preferred: BDRip.
    let preview = engine.preview().await.expect("preview");
    let targets: Vec<&str> = preview
        .linked
        .releases
        .iter()
        .flat_map(|release| release.entries.iter())
        .filter_map(|entry| match &entry.content {
            bakalibrary_schema::DesiredContent::Symlink { target } => Some(target.as_str()),
            _ => None,
        })
        .collect();
    assert!(
        targets
            .iter()
            .any(|target| target.ends_with("Tremors (1990) BDRip/Tremors (1990).mkv")),
        "{targets:?}"
    );

    // Nothing is left to remove the second time.
    let removed_again = engine
        .clear_override(
            11,
            Some("alice"),
            bakalibrary_store::test_helpers::instant(7),
        )
        .await
        .expect("clear again");
    assert!(!removed_again);
}

#[tokio::test]
async fn clearing_a_pinned_rule_returns_the_release_to_pending() {
    let scratch = scratch().await;
    release(&scratch.store, 10, "Anime/A").await;
    let engine = engine(&scratch);
    engine
        .write_override(
            10,
            OverridePayload {
                reference: Some(ProviderRef::new(ProviderKind::Anilist, 16498)),
                ..OverridePayload::default()
            },
            Some("alice"),
            bakalibrary_store::test_helpers::instant(1),
        )
        .await
        .expect("pin rule");
    assert_eq!(
        scratch
            .store
            .releases
            .get(10)
            .await
            .expect("release")
            .expect("row")
            .state,
        ReleaseState::Matched
    );

    let removed = engine
        .clear_override(
            10,
            Some("alice"),
            bakalibrary_store::test_helpers::instant(2),
        )
        .await
        .expect("clear");
    assert!(removed);
    assert_eq!(
        scratch
            .store
            .releases
            .get(10)
            .await
            .expect("release")
            .expect("row")
            .state,
        ReleaseState::Pending
    );
}
