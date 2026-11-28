//! Episode mapping against the recorded AniList chain.
//!
//! The entries are what AniList returned for Kaguya-sama S1/S2 and its OVA,
//! and for Wolf's Rain and its OVA, so the relation shapes are the provider's
//! own.

use bakalibrary_matcher::episode::EpisodeOrigin;
use bakalibrary_matcher::season::SeasonResolver;

use crate::episode::{anilist, keys, mapped, tmdb};
use crate::season_support::crosswalk;

#[tokio::test]
async fn the_recorded_kaguya_chain_maps_season_two() {
    let source = crate::season_support::recorded();
    let data = crosswalk(&[
        (101_921, 83_121, Some(1)),
        (112_641, 83_121, Some(2)),
        (125_368, 83_121, Some(0)),
    ]);
    let season = SeasonResolver::new(&source)
        .resolve(101_921, Some(2), Some(&data))
        .await
        .expect("the source answers")
        .expect("the entry exists");
    let map = mapped(
        "Anime/[VCB-Studio] Kaguya-sama wa Kokurasetai S2",
        &[
            "[VCB-Studio] Kaguya-sama wa Kokurasetai S2 - 01.mkv",
            "[VCB-Studio] Kaguya-sama wa Kokurasetai S2 - 12.mkv",
        ],
        &season,
        &data,
    );
    assert_eq!(map.show, tmdb(83_121));
    assert_eq!(
        keys(&map),
        vec![
            "s02e01 [VCB-Studio] Kaguya-sama wa Kokurasetai S2 - 01.mkv",
            "s02e12 [VCB-Studio] Kaguya-sama wa Kokurasetai S2 - 12.mkv",
        ]
    );
}

#[tokio::test]
async fn the_recorded_wolf_rain_ova_takes_the_overflow() {
    let source = crate::season_support::recorded();
    // The OVA has no crosswalk entry, so it is its own AniList show.
    let data = crosswalk(&[(202, 34_801, Some(1))]);
    let season = SeasonResolver::new(&source)
        .resolve(202, None, Some(&data))
        .await
        .expect("the source answers")
        .expect("the entry exists");
    let map = mapped(
        "Anime/Wolf's Rain",
        &[
            "Wolf's Rain - 01.mkv",
            "Wolf's Rain - 27.mkv",
            "Wolf's Rain - 30.mkv",
        ],
        &season,
        &data,
    );
    assert_eq!(map.show, tmdb(34_801));
    // The OVA's own show sorts first; the TV show's episode 1 and the OVA's
    // episode 1 share a key but not a show, so neither is superseded.
    assert_eq!(
        keys(&map),
        vec![
            "s01e01 Wolf's Rain - 27.mkv",
            "s01e04 Wolf's Rain - 30.mkv",
            "s01e01 Wolf's Rain - 01.mkv",
        ]
    );
    assert!(
        map.episodes[..2]
            .iter()
            .all(|episode| episode.show == anilist(1_023)),
        "the OVA entry is its own show"
    );
    assert_eq!(map.episodes[2].show, tmdb(34_801));
    assert_eq!(
        map.episodes[1].origin,
        EpisodeOrigin::Relation { entry: 1_023 }
    );
}
