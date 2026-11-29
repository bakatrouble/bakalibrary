//! The engine pipeline end to end: scan, parse, match, layout, sync, events.

use bakalibrary_engine::EventKind;
use bakalibrary_store::records::{MatchMethod, ReleaseState};
use time::Duration;

use crate::catalog::Answer;
use crate::pipeline_helpers::{engine, key, update_kinds, walk_for_mkv};
use crate::support::{scratch, scratch_with_hint, source_file};

#[tokio::test]
async fn a_dirty_film_is_matched_linked_and_stored() {
    let scratch = scratch().await;
    let source = source_file(&scratch.torrents, "Tremors (1990)/Tremors (1990).mkv");
    let (engine, catalog) = engine(&scratch, Answer::Movie);
    engine.mark_dirty(
        key("Tremors (1990)"),
        bakalibrary_store::test_helpers::instant(1),
    );

    let report = engine
        .run_due(bakalibrary_store::test_helpers::instant(100))
        .await
        .unwrap();

    assert!(report.failures.is_empty(), "{:?}", report.failures);
    assert_eq!(report.releases.len(), 1);
    assert_eq!(report.releases[0].state, ReleaseState::Matched);
    assert_eq!(report.releases[0].files, 1);
    let sync = report.sync.expect("the library was reconciled");
    assert!(sync.written > 0, "the symlink and NFO were written");
    assert!(engine.queue().is_empty());

    let release = scratch
        .store
        .releases
        .find(1, "Tremors (1990)")
        .await
        .unwrap()
        .unwrap();
    assert_eq!(release.state, ReleaseState::Matched);
    let matched = scratch
        .store
        .matches
        .get(release.id)
        .await
        .unwrap()
        .unwrap();
    assert_eq!(matched.provider, "tmdb");
    assert_eq!(matched.provider_id, "9362");
    assert_eq!(matched.method, MatchMethod::Auto);
    assert!(matched.score.unwrap_or_default() >= 0.85);
    assert_eq!(scratch.store.files.list(release.id).await.unwrap().len(), 1);

    let link = scratch
        .output
        .join("Movies/Tremors (1990) [tmdbid-9362]/Tremors (1990).mkv");
    assert!(
        link.is_symlink(),
        "expected a symlink at {}",
        link.display()
    );
    assert_eq!(std::fs::read_link(&link).unwrap(), source);

    let kinds = update_kinds(&scratch.store).await;
    for expected in [
        "release.scanned",
        "release.matched",
        "release.linked",
        "sync.applied",
    ] {
        assert!(
            kinds.iter().any(|kind| kind == expected),
            "missing {expected} in {kinds:?}"
        );
    }
    assert_eq!(catalog.searches(), vec!["Tremors".to_owned()]);
}

#[tokio::test]
async fn a_rescan_of_a_matched_release_does_not_search_again() {
    let scratch = scratch().await;
    source_file(&scratch.torrents, "Tremors (1990)/Tremors (1990).mkv");
    let (engine, catalog) = engine(&scratch, Answer::Movie);
    let key = key("Tremors (1990)");
    engine
        .rescan(key.clone(), bakalibrary_store::test_helpers::instant(1))
        .await
        .unwrap();
    let searched = catalog.searches().len();

    let report = engine
        .rescan(key, bakalibrary_store::test_helpers::instant(2))
        .await
        .unwrap();
    assert_eq!(report.releases[0].state, ReleaseState::Matched);
    assert_eq!(catalog.searches().len(), searched, "no new search");
    let release = scratch
        .store
        .releases
        .find(1, "Tremors (1990)")
        .await
        .unwrap()
        .unwrap();
    assert_eq!(release.state, ReleaseState::Matched);
}

#[tokio::test]
async fn a_series_links_every_episode() {
    let scratch = scratch().await;
    for episode in ["01", "02"] {
        source_file(
            &scratch.torrents,
            &format!("Westworld.S01/Westworld.S01E{episode}.mkv"),
        );
    }
    let (engine, _) = engine(&scratch, Answer::Show);
    let report = engine
        .rescan(
            key("Westworld.S01"),
            bakalibrary_store::test_helpers::instant(1),
        )
        .await
        .unwrap();
    assert_eq!(report.releases[0].state, ReleaseState::Matched);
    assert_eq!(report.releases[0].videos, 2);
    let season = scratch
        .output
        .join("Shows/Westworld (2016) [tmdbid-1396]/Season 01");
    assert!(season.join("Westworld S01E01.mkv").is_symlink());
    assert!(season.join("Westworld S01E02.mkv").is_symlink());
}

#[tokio::test]
async fn an_anime_release_uses_anilist_and_links_its_episode() {
    let scratch = scratch_with_hint("anime").await;
    source_file(
        &scratch.torrents,
        "Shingeki no Kyojin/Shingeki no Kyojin - 01.mkv",
    );
    let (engine, catalog) = engine(&scratch, Answer::Anime);
    let report = engine
        .rescan(
            key("Shingeki no Kyojin"),
            bakalibrary_store::test_helpers::instant(1),
        )
        .await
        .unwrap();
    assert_eq!(report.releases[0].state, ReleaseState::Matched);
    assert_eq!(catalog.searches(), vec!["Shingeki no Kyojin".to_owned()]);
    let release = scratch
        .store
        .releases
        .find(1, "Shingeki no Kyojin")
        .await
        .unwrap()
        .unwrap();
    let matched = scratch
        .store
        .matches
        .get(release.id)
        .await
        .unwrap()
        .unwrap();
    assert_eq!(matched.provider, "anilist");
    let link = walk_for_mkv(&scratch.output);
    assert_eq!(link.len(), 1, "one episode was linked: {link:?}");
}

#[tokio::test]
async fn a_release_without_a_video_is_empty() {
    let scratch = scratch().await;
    source_file(&scratch.torrents, "Show/Show.rus.srt");
    let (engine, _) = engine(&scratch, Answer::Movie);
    let report = engine
        .rescan(key("Show"), bakalibrary_store::test_helpers::instant(1))
        .await
        .unwrap();
    assert_eq!(report.releases[0].state, ReleaseState::Empty);
    assert!(
        update_kinds(&scratch.store)
            .await
            .iter()
            .any(|kind| kind == EventKind::ReleaseEmpty.as_str())
    );
}

#[tokio::test]
async fn the_settle_window_holds_a_fresh_release_back() {
    let scratch = scratch().await;
    source_file(&scratch.torrents, "Tremors (1990)/Tremors (1990).mkv");
    let (engine, _) = engine(&scratch, Answer::Movie);
    let marked = bakalibrary_store::test_helpers::instant(1);
    engine.mark_dirty(key("Tremors (1990)"), marked);
    let report = engine
        .run_due(marked + Duration::seconds(59))
        .await
        .unwrap();
    assert!(report.releases.is_empty());
    assert_eq!(engine.queue().len(), 1);
    let report = engine
        .run_due(marked + Duration::seconds(60))
        .await
        .unwrap();
    assert_eq!(report.releases.len(), 1);
}

#[tokio::test]
async fn a_film_tmdb_misses_is_matched_through_trakt() {
    let scratch = scratch().await;
    source_file(&scratch.torrents, "Tremors (1990)/Tremors (1990).mkv");
    let (engine, catalog) = engine(&scratch, Answer::TraktMovie);
    engine.mark_dirty(
        key("Tremors (1990)"),
        bakalibrary_store::test_helpers::instant(1),
    );

    let report = engine
        .run_due(bakalibrary_store::test_helpers::instant(100))
        .await
        .unwrap();

    assert!(report.failures.is_empty(), "{:?}", report.failures);
    assert_eq!(report.releases[0].state, ReleaseState::Matched);
    assert!(
        catalog
            .searches()
            .iter()
            .any(|query| query.starts_with("trakt:")),
        "the fallback searched Trakt: {:?}",
        catalog.searches()
    );
    let release = scratch
        .store
        .releases
        .find(1, "Tremors (1990)")
        .await
        .unwrap()
        .unwrap();
    let matched = scratch
        .store
        .matches
        .get(release.id)
        .await
        .unwrap()
        .unwrap();
    assert_eq!(matched.provider, "tmdb");
    assert_eq!(matched.provider_id, "9362");
}
