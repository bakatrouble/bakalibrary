//! An override's `prefer` picks its release when several claim one slot.

use bakalibrary_engine::link::{LinkOptions, link_library};
use bakalibrary_schema::{DesiredContent, MediaKind};
use bakalibrary_store::records::OverridePayload;
use bakalibrary_store::test_helpers;

use crate::support::{TMDB, cache, matched, movie_payload, release, scratch, source_file};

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
async fn prefer_switches_the_duplicate_winner() {
    let scratch = scratch().await;
    let better = source_file(&scratch.torrents, "Tremors (1990) BDRip/Tremors (1990).mkv");
    let preferred = source_file(&scratch.torrents, "Tremors (1990) WEB/Tremors (1990).mkv");
    release(&scratch.store, 10, "Tremors (1990) BDRip").await;
    release(&scratch.store, 11, "Tremors (1990) WEB").await;
    matched(&scratch.store, 10, TMDB, "9362", MediaKind::Movie).await;
    matched(&scratch.store, 11, TMDB, "9362", MediaKind::Movie).await;
    cache(
        &scratch.store,
        TMDB,
        "movie/9362",
        MediaKind::Movie,
        movie_payload(),
    )
    .await;
    scratch
        .store
        .overrides
        .put(
            "Tremors (1990) WEB",
            &OverridePayload {
                prefer: true,
                ..OverridePayload::default()
            },
            test_helpers::instant(1),
        )
        .await
        .unwrap();

    let linked = link_library(&scratch.store, &options()).await.unwrap();
    assert!(linked.skipped.is_empty(), "{:?}", linked.skipped);
    let linked_targets: Vec<&str> = linked
        .releases
        .iter()
        .flat_map(|release| release.entries.iter())
        .filter_map(|entry| match &entry.content {
            DesiredContent::Symlink { target } => Some(target.as_str()),
            _ => None,
        })
        .collect();
    assert!(
        linked_targets.contains(&preferred.display().to_string().as_str()),
        "the preferred release links: {linked_targets:?}"
    );
    assert!(
        !linked_targets.contains(&better.display().to_string().as_str()),
        "the better-ranked release loses: {linked_targets:?}"
    );
}
