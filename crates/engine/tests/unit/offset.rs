//! An override's episode offset reaches the layout's episode map.

use bakalibrary_engine::link::{LinkOptions, link_library};
use bakalibrary_schema::MediaKind;
use bakalibrary_store::records::{MatchMethod, MatchRecord};
use bakalibrary_store::test_helpers;
use serde_json::json;

use crate::support::{TMDB, cache, release, scratch, season_payload, show_payload, source_file};

fn options() -> LinkOptions<'static> {
    LinkOptions {
        naming: bakalibrary_layout::Naming::default(),
        release_rank: ["bdrip", "web-dl", "webrip", "hdtv", "dvdrip"]
            .map(str::to_owned)
            .to_vec(),
        default_sub_langs: ["rus", "eng"].map(str::to_owned).to_vec(),
        fonts_only_referenced: false,
        crosswalk: None,
    }
}

#[tokio::test]
async fn a_positive_offset_shifts_every_parsed_episode() {
    let scratch = scratch().await;
    for episode in ["01", "02"] {
        source_file(
            &scratch.torrents,
            &format!("Westworld.S01/Westworld.S01E{episode}.mkv"),
        );
    }
    release(&scratch.store, 10, "Westworld.S01").await;
    test_helpers::seed_match(
        &scratch.store,
        &MatchRecord {
            release_id: 10,
            provider: TMDB.to_owned(),
            provider_id: "1396".to_owned(),
            kind: MediaKind::Show,
            season: None,
            episode_offset: 12,
            score: Some(1.0),
            method: MatchMethod::Auto,
            candidates: json!([]),
            decided_at: test_helpers::instant(1),
        },
    )
    .await
    .unwrap();
    cache(
        &scratch.store,
        TMDB,
        "tv/1396",
        MediaKind::Show,
        show_payload(),
    )
    .await;
    cache(
        &scratch.store,
        TMDB,
        "tv/1396/season/1",
        MediaKind::Show,
        season_payload(),
    )
    .await;

    let linked = link_library(&scratch.store, &options()).await.unwrap();
    assert!(linked.skipped.is_empty(), "{:?}", linked.skipped);
    let paths: Vec<&str> = linked.releases[0]
        .entries
        .iter()
        .map(|entry| entry.path.as_str())
        .collect();
    assert!(
        paths
            .iter()
            .any(|path| path.ends_with("Westworld S01E13.mkv")),
        "{paths:?}"
    );
    assert!(
        paths
            .iter()
            .any(|path| path.ends_with("Westworld S01E14.mkv")),
        "{paths:?}"
    );
}

#[tokio::test]
async fn an_offset_that_would_go_below_one_drops_the_episode() {
    let scratch = scratch().await;
    source_file(&scratch.torrents, "Westworld.S01/Westworld.S01E01.mkv");
    release(&scratch.store, 10, "Westworld.S01").await;
    test_helpers::seed_match(
        &scratch.store,
        &MatchRecord {
            release_id: 10,
            provider: TMDB.to_owned(),
            provider_id: "1396".to_owned(),
            kind: MediaKind::Show,
            season: None,
            episode_offset: -5,
            score: Some(1.0),
            method: MatchMethod::Auto,
            candidates: json!([]),
            decided_at: test_helpers::instant(1),
        },
    )
    .await
    .unwrap();
    cache(
        &scratch.store,
        TMDB,
        "tv/1396",
        MediaKind::Show,
        show_payload(),
    )
    .await;
    cache(
        &scratch.store,
        TMDB,
        "tv/1396/season/1",
        MediaKind::Show,
        season_payload(),
    )
    .await;

    let linked = link_library(&scratch.store, &options()).await.unwrap();
    assert!(linked.releases[0].entries.iter().all(|entry| {
        !std::path::Path::new(&entry.path)
            .extension()
            .is_some_and(|extension| extension.eq_ignore_ascii_case("mkv"))
    }));
    // The release still plans its show documents, so the row is not an error.
    assert!(linked.skipped.is_empty(), "{:?}", linked.skipped);
}
