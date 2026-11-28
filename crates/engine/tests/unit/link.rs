//! Linking matched releases into desired entries, and applying them.

use std::collections::BTreeSet;

use bakalibrary_engine::link::{LinkOptions, link_library};
use bakalibrary_schema::{DesiredContent, DesiredEntry, MediaKind};
use bakalibrary_store::records::ReleaseState;
use bakalibrary_sync::{Contribution, Plan, apply};
use serde_json::json;

use crate::support::{
    ANILIST, NoArtwork, TMDB, anilist_payload, cache, matched, matched_in_season, movie_payload,
    release, scratch, season_payload, show_payload, source_file,
};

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

fn find<'a>(entries: &'a [DesiredEntry], suffix: &str) -> &'a DesiredEntry {
    entries
        .iter()
        .find(|entry| entry.path.ends_with(suffix))
        .unwrap_or_else(|| panic!("no entry ending in {suffix}: {:?}", paths(entries)))
}

fn paths(entries: &[DesiredEntry]) -> Vec<&str> {
    entries.iter().map(|entry| entry.path.as_str()).collect()
}

#[tokio::test]
async fn a_matched_film_links_its_file_and_nfo() {
    let scratch = scratch().await;
    let source = source_file(&scratch.torrents, "Tremors (1990)/Tremors (1990).mkv");
    release(&scratch.store, 10, "Tremors (1990)").await;
    matched(&scratch.store, 10, TMDB, "9362", MediaKind::Movie).await;
    cache(
        &scratch.store,
        TMDB,
        "movie/9362",
        MediaKind::Movie,
        movie_payload(),
    )
    .await;

    let linked = link_library(&scratch.store, &options()).await.unwrap();
    assert_eq!(linked.releases.len(), 1);
    assert!(linked.skipped.is_empty(), "{:?}", linked.skipped);
    let entries = &linked.releases[0].entries;
    let folder = "Movies/Tremors (1990) [tmdbid-9362]";

    match &find(entries, "Tremors (1990).mkv").content {
        DesiredContent::Symlink { target } => {
            assert_eq!(target, &source.display().to_string());
        }
        other => panic!("expected a symlink, got {other:?}"),
    }
    assert_eq!(
        find(entries, "movie.nfo").path,
        format!("{folder}/movie.nfo")
    );
    assert!(entries.contains(&DesiredEntry::directory("Movies")));
    assert!(linked.global.contains(&DesiredEntry::directory(".fonts")));
    assert_eq!(linked.duplicate_count, 0);
}

#[tokio::test]
async fn a_matched_show_links_its_episodes_and_season_documents() {
    let scratch = scratch().await;
    for episode in ["01", "02"] {
        source_file(
            &scratch.torrents,
            &format!("Westworld.S01/Westworld.S01E{episode}.mkv"),
        );
    }
    release(&scratch.store, 10, "Westworld.S01").await;
    matched(&scratch.store, 10, TMDB, "1396", MediaKind::Show).await;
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
    let entries = &linked.releases[0].entries;
    let folder = "Shows/Westworld (2016) [tmdbid-1396]";
    assert_eq!(
        find(entries, "Westworld S01E01.mkv").path,
        format!("{folder}/Season 01/Westworld S01E01.mkv")
    );
    assert_eq!(
        find(entries, "Westworld S01E02.mkv").path,
        format!("{folder}/Season 01/Westworld S01E02.mkv")
    );
    assert!(matches!(
        &find(entries, "Westworld S01E01.nfo").content,
        DesiredContent::Nfo { .. }
    ));
    assert_eq!(
        find(entries, "season.nfo").path,
        format!("{folder}/Season 01/season.nfo")
    );
    assert_eq!(
        find(entries, "tvshow.nfo").path,
        format!("{folder}/tvshow.nfo")
    );
}

#[tokio::test]
async fn the_matched_season_is_used_when_the_name_has_none() {
    let scratch = scratch().await;
    source_file(&scratch.torrents, "Westworld/Westworld - 01.mkv");
    release(&scratch.store, 10, "Westworld").await;
    matched_in_season(&scratch.store, 10, TMDB, "1396", MediaKind::Show, Some(1)).await;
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
    assert_eq!(
        find(&linked.releases[0].entries, "Westworld S01E01.mkv").path,
        "Shows/Westworld (2016) [tmdbid-1396]/Season 01/Westworld S01E01.mkv"
    );
}

#[tokio::test]
async fn an_anime_entry_links_its_episode() {
    let scratch = scratch().await;
    source_file(
        &scratch.torrents,
        "[Group] Shingeki no Kyojin/[Group] Shingeki no Kyojin - 01.mkv",
    );
    release(&scratch.store, 10, "[Group] Shingeki no Kyojin").await;
    matched(&scratch.store, 10, ANILIST, "16498", MediaKind::Anime).await;
    cache(
        &scratch.store,
        ANILIST,
        "16498",
        MediaKind::Anime,
        anilist_payload(),
    )
    .await;

    let linked = link_library(&scratch.store, &options()).await.unwrap();
    assert!(linked.skipped.is_empty(), "{:?}", linked.skipped);
    let entries = &linked.releases[0].entries;
    assert_eq!(
        find(entries, "Shingeki no Kyojin S01E01.mkv").path,
        "Anime (bakalibrary)/Shingeki no Kyojin (2013) [anilistid-16498]/Season 01/Shingeki no Kyojin S01E01.mkv"
    );
}

#[tokio::test]
async fn duplicate_releases_link_only_the_better_source() {
    let scratch = scratch().await;
    for (name, tag) in [
        ("Tremors (1990) BDRip", "BDRip"),
        ("Tremors (1990) WEB-DL", "WEB-DL"),
    ] {
        source_file(&scratch.torrents, &format!("{name}/Tremors ({tag}).mkv"));
    }
    release(&scratch.store, 10, "Tremors (1990) BDRip").await;
    release(&scratch.store, 11, "Tremors (1990) WEB-DL").await;
    for id in [10, 11] {
        matched(&scratch.store, id, TMDB, "9362", MediaKind::Movie).await;
    }
    cache(
        &scratch.store,
        TMDB,
        "movie/9362",
        MediaKind::Movie,
        movie_payload(),
    )
    .await;

    let linked = link_library(&scratch.store, &options()).await.unwrap();
    assert_eq!(linked.duplicate_count, 1);
    let bdrip = linked
        .releases
        .iter()
        .find(|release| release.rel_path.ends_with("BDRip"))
        .unwrap();
    let web = linked
        .releases
        .iter()
        .find(|release| release.rel_path.ends_with("WEB-DL"))
        .unwrap();
    assert!(!bdrip.entries.is_empty(), "the BDRip wins");
    assert!(web.entries.is_empty(), "the WEB-DL is a duplicate");
}

#[tokio::test]
async fn a_release_without_cached_metadata_is_skipped() {
    let scratch = scratch().await;
    source_file(&scratch.torrents, "Tremors (1990)/Tremors (1990).mkv");
    release(&scratch.store, 10, "Tremors (1990)").await;
    matched(&scratch.store, 10, TMDB, "9362", MediaKind::Movie).await;

    let linked = link_library(&scratch.store, &options()).await.unwrap();
    assert!(linked.releases.is_empty());
    assert_eq!(linked.skipped.len(), 1);
    assert!(
        linked.skipped[0].reason.contains("not cached"),
        "{}",
        linked.skipped[0].reason
    );
}

#[tokio::test]
async fn a_release_whose_folder_vanished_is_skipped() {
    let scratch = scratch().await;
    release(&scratch.store, 10, "Gone (2020)").await;

    let linked = link_library(&scratch.store, &options()).await.unwrap();
    assert_eq!(linked.skipped.len(), 1);
    assert!(
        linked.skipped[0].reason.contains("not a release"),
        "{}",
        linked.skipped[0].reason
    );
}

#[tokio::test]
async fn an_empty_release_is_planned_with_no_entries() {
    let scratch = scratch().await;
    bakalibrary_store::test_helpers::seed_release(
        &scratch.store,
        &bakalibrary_store::records::ReleaseRecord {
            id: 11,
            root_id: 1,
            rel_path: "Tremors (1990)".to_owned(),
            state: ReleaseState::Empty,
            parsed: json!({}),
            last_scan_at: bakalibrary_store::test_helpers::instant(0),
        },
    )
    .await
    .unwrap();

    let linked = link_library(&scratch.store, &options()).await.unwrap();
    assert_eq!(linked.releases.len(), 1);
    assert_eq!(linked.releases[0].release_id, 11);
    assert!(linked.releases[0].entries.is_empty());
}

#[tokio::test]
async fn only_matched_releases_are_linked() {
    let scratch = scratch().await;
    source_file(&scratch.torrents, "Tremors (1990)/Tremors (1990).mkv");
    bakalibrary_store::test_helpers::seed_release(
        &scratch.store,
        &bakalibrary_store::records::ReleaseRecord {
            id: 10,
            root_id: 1,
            rel_path: "Tremors (1990)".to_owned(),
            state: ReleaseState::Review,
            parsed: json!({}),
            last_scan_at: bakalibrary_store::test_helpers::instant(0),
        },
    )
    .await
    .unwrap();

    let linked = link_library(&scratch.store, &options()).await.unwrap();
    assert!(linked.releases.is_empty());
    assert!(linked.skipped.is_empty());
}

#[tokio::test]
async fn the_desired_tree_applies_to_disk() {
    let scratch = scratch().await;
    let source = source_file(&scratch.torrents, "Tremors (1990)/Tremors (1990).mkv");
    release(&scratch.store, 10, "Tremors (1990)").await;
    matched(&scratch.store, 10, TMDB, "9362", MediaKind::Movie).await;
    cache(
        &scratch.store,
        TMDB,
        "movie/9362",
        MediaKind::Movie,
        movie_payload(),
    )
    .await;
    let linked = link_library(&scratch.store, &options()).await.unwrap();
    let contributions: Vec<Contribution> = linked
        .releases
        .iter()
        .map(|release| Contribution::release(release.release_id, release.entries.clone()))
        .chain(std::iter::once(Contribution::global(linked.global.clone())))
        .collect();
    let planned: BTreeSet<i64> = linked
        .releases
        .iter()
        .map(|release| release.release_id)
        .collect();
    let output = scratch.torrents.join("library");
    let plan = Plan::build(
        &output,
        &contributions,
        &scratch.store.manifest.list().await.unwrap(),
        &planned,
        &NoArtwork,
    )
    .await
    .unwrap();
    let applied = apply(&plan, &output, &scratch.store.manifest)
        .await
        .unwrap();

    assert!(applied.conflicts.is_empty(), "{:?}", applied.conflicts);
    let link = output.join("Movies/Tremors (1990) [tmdbid-9362]/Tremors (1990).mkv");
    assert_eq!(std::fs::read_link(&link).unwrap(), source);
    assert!(output.join(".fonts").is_dir());

    let second = Plan::build(
        &output,
        &contributions,
        &scratch.store.manifest.list().await.unwrap(),
        &planned,
        &NoArtwork,
    )
    .await
    .unwrap();
    assert!(second.is_empty(), "{}", second.render());
}
