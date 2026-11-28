//! Episode mapping: seasons, specials, overflow, absolute numbering, versions.

use bakalibrary_matcher::episode::{EpisodeMap, EpisodeOrigin, map_episodes};
use bakalibrary_matcher::season::{ResolvedSeason, SeasonGroup};
use bakalibrary_parse::parse_release;
use bakalibrary_providers::crosswalk::Crosswalk;
use bakalibrary_schema::{EpisodeKey, ProviderKind, ProviderRef};

use crate::season_support::{Source, crosswalk, entry, media, releasing, tv, tv_with_sequel};

/// A resolved season around one entry, with the group the test wants.
fn season(
    node: serde_json::Value,
    show: ProviderRef,
    season: u32,
    base: u32,
    capacity: u32,
    prequel: u32,
) -> ResolvedSeason {
    ResolvedSeason {
        media: media(node),
        position: 1,
        group: SeasonGroup {
            show,
            season,
            base: Some(base),
            capacity: Some(capacity),
        },
        prequel_episodes: Some(prequel),
        hint_unmet: false,
    }
}

pub(crate) fn tmdb(id: i64) -> ProviderRef {
    ProviderRef::new(ProviderKind::TmdbTv, id)
}

pub(crate) fn anilist(id: i64) -> ProviderRef {
    ProviderRef::new(ProviderKind::Anilist, id)
}

pub(crate) fn mapped(
    release: &str,
    videos: &[&str],
    season: &ResolvedSeason,
    data: &Crosswalk,
) -> EpisodeMap {
    let parsed = parse_release(release, videos);
    map_episodes(&parsed, season, Some(data)).expect("an episodic entry has a map")
}

pub(crate) fn keys(map: &EpisodeMap) -> Vec<String> {
    map.episodes
        .iter()
        .filter(|episode| !episode.superseded)
        .map(|episode| format!("{} {}", episode.key, episode.rel_path))
        .collect()
}

#[tokio::test]
async fn a_crosswalk_group_uses_the_tmdb_season() {
    let data = crosswalk(&[(100, 900, Some(2))]);
    let season = season(tv(100, Some(12)), tmdb(900), 2, 0, 12, 12);
    let map = mapped(
        "Anime/Show S02",
        &["Show S02 - 01.mkv", "Show S02 - 12.mkv"],
        &season,
        &data,
    );
    assert_eq!(map.show, tmdb(900));
    assert_eq!(
        keys(&map),
        vec!["s02e01 Show S02 - 01.mkv", "s02e12 Show S02 - 12.mkv"]
    );
}

#[tokio::test]
async fn a_split_cour_part_starts_after_the_first_part() {
    let data = crosswalk(&[]);
    let part_one = season(tv(200, Some(13)), tmdb(900), 2, 0, 25, 12);
    let part_two = season(tv(201, Some(12)), tmdb(900), 2, 13, 25, 12);
    let first = mapped(
        "Anime/Show S2 Part 1",
        &["Show S2 Part 1 - 01.mkv", "Show S2 Part 1 - 13.mkv"],
        &part_one,
        &data,
    );
    let second = mapped(
        "Anime/Show S2 Part 2",
        &["Show S2 Part 2 - 01.mkv", "Show S2 Part 2 - 12.mkv"],
        &part_two,
        &data,
    );
    assert_eq!(
        keys(&first),
        vec![
            "s02e01 Show S2 Part 1 - 01.mkv",
            "s02e13 Show S2 Part 1 - 13.mkv"
        ]
    );
    assert_eq!(
        keys(&second),
        vec![
            "s02e14 Show S2 Part 2 - 01.mkv",
            "s02e25 Show S2 Part 2 - 12.mkv"
        ]
    );
}

#[tokio::test]
async fn a_number_relative_to_the_whole_season_is_kept() {
    let data = crosswalk(&[]);
    let part_two = season(tv(201, Some(12)), tmdb(900), 2, 13, 25, 12);
    let map = mapped(
        "Anime/Show S2 Part 2",
        &["Show S2 Part 2 - 18.mkv"],
        &part_two,
        &data,
    );
    assert_eq!(keys(&map), vec!["s02e18 Show S2 Part 2 - 18.mkv"]);
}

#[tokio::test]
async fn absolute_numbering_is_shifted_into_the_season() {
    let data = crosswalk(&[]);
    let second = season(tv(200, Some(12)), tmdb(900), 2, 0, 12, 24);
    let map = mapped("Anime/Show", &["Show - 25.mkv"], &second, &data);
    assert_eq!(keys(&map), vec!["s02e01 Show - 25.mkv"]);
}

#[tokio::test]
async fn a_special_folder_episode_goes_to_season_zero() {
    let data = crosswalk(&[(100, 900, Some(1))]);
    let season = season(tv(100, Some(12)), tmdb(900), 1, 0, 12, 0);
    let map = mapped(
        "Anime/Show",
        &["Show - 01.mkv", "Special/Show - 13.mkv"],
        &season,
        &data,
    );
    assert_eq!(
        keys(&map),
        vec!["s00e01 Special/Show - 13.mkv", "s01e01 Show - 01.mkv"]
    );
    let special = map
        .episodes
        .iter()
        .find(|episode| episode.key.is_special())
        .expect("the special maps");
    assert_eq!(special.origin, EpisodeOrigin::Special);
}

#[tokio::test]
async fn episode_zero_half_numbers_and_sp_go_to_season_zero_in_order() {
    let data = crosswalk(&[(100, 900, Some(1))]);
    let season = season(tv(100, Some(12)), tmdb(900), 1, 0, 12, 0);
    let map = mapped(
        "Anime/Show",
        &[
            "Show - 00.mkv",
            "Show - SP1.mkv",
            "Show - 48.5.mkv",
            "Show - 01.mkv",
        ],
        &season,
        &data,
    );
    // The specials keep their parsed numbers as the order: 0, then SP1, then
    // 48.5, and the regular episode stays in season 1.
    assert_eq!(
        keys(&map),
        vec![
            "s00e01 Show - 00.mkv",
            "s00e02 Show - SP1.mkv",
            "s00e03 Show - 48.5.mkv",
            "s01e01 Show - 01.mkv",
        ]
    );
}

#[tokio::test]
async fn an_overflow_episode_follows_the_ova_relation() {
    let data = crosswalk(&[(100, 900, Some(1)), (9, 900, Some(0))]);
    let season = season(
        entry(
            100,
            "TV",
            Some(26),
            &[("SIDE_STORY", 9, "OVA", Some(4), Some(2018))],
        ),
        tmdb(900),
        1,
        0,
        26,
        0,
    );
    let map = mapped(
        "Anime/Wolf's Rain",
        &["Wolf's Rain - 27.mkv", "Wolf's Rain - 30.mkv"],
        &season,
        &data,
    );
    assert_eq!(
        keys(&map),
        vec!["s00e01 Wolf's Rain - 27.mkv", "s00e04 Wolf's Rain - 30.mkv"]
    );
    assert_eq!(map.episodes[0].origin, EpisodeOrigin::Relation { entry: 9 });
}

#[tokio::test]
async fn an_overflow_follows_a_related_entry_of_another_show() {
    let data = crosswalk(&[(100, 900, Some(1)), (9, 901, Some(0))]);
    let season = season(
        entry(
            100,
            "TV",
            Some(12),
            &[("SIDE_STORY", 9, "OVA", Some(4), Some(2018))],
        ),
        tmdb(900),
        1,
        0,
        12,
        0,
    );
    let map = mapped(
        "Anime/Show",
        &["Show - 13.mkv", "Show - 14.mkv"],
        &season,
        &data,
    );
    assert_eq!(map.show, tmdb(900));
    assert_eq!(
        keys(&map),
        vec!["s00e01 Show - 13.mkv", "s00e02 Show - 14.mkv"]
    );
    assert!(
        map.episodes.iter().all(|episode| episode.show == tmdb(901)),
        "the related entry is its own show"
    );
    assert_eq!(map.episodes[0].origin, EpisodeOrigin::Relation { entry: 9 });
}

#[tokio::test]
async fn an_overflow_without_a_relation_goes_to_season_zero_in_order() {
    let data = crosswalk(&[(100, 900, Some(1))]);
    let season = season(tv(100, Some(12)), tmdb(900), 1, 0, 12, 0);
    let map = mapped(
        "Anime/Show",
        &["Show - 13.mkv", "Show - 14.mkv"],
        &season,
        &data,
    );
    assert_eq!(
        keys(&map),
        vec!["s00e01 Show - 13.mkv", "s00e02 Show - 14.mkv"]
    );
    assert!(
        map.episodes
            .iter()
            .all(|episode| episode.origin == EpisodeOrigin::Special)
    );
}

#[tokio::test]
async fn a_higher_version_wins_and_the_other_is_superseded() {
    let data = crosswalk(&[(100, 900, Some(1))]);
    let season = season(tv(100, Some(12)), tmdb(900), 1, 0, 12, 0);
    let map = mapped(
        "Anime/Show",
        &["Show - 05.mkv", "Show - 05v2.mkv"],
        &season,
        &data,
    );
    let winner: Vec<_> = map
        .episodes
        .iter()
        .filter(|episode| !episode.superseded)
        .collect();
    assert_eq!(winner.len(), 1);
    assert_eq!(winner[0].rel_path, "Show - 05v2.mkv");
    assert_eq!(winner[0].version, Some(2));
    assert_eq!(winner[0].key, EpisodeKey::new(1, 5));
    let loser = map
        .episodes
        .iter()
        .find(|episode| episode.superseded)
        .expect("the first version is kept");
    assert_eq!(loser.rel_path, "Show - 05.mkv");
    assert_eq!(loser.key, EpisodeKey::new(1, 5));
}

#[tokio::test]
async fn a_creditless_opening_is_not_an_episode() {
    let data = crosswalk(&[(100, 900, Some(1))]);
    let season = season(tv(100, Some(12)), tmdb(900), 1, 0, 12, 0);
    let map = mapped(
        "Anime/Show",
        &["Show - 01.mkv", "NC/Show - Creditless Opening.mkv"],
        &season,
        &data,
    );
    assert_eq!(keys(&map), vec!["s01e01 Show - 01.mkv"]);
}

#[tokio::test]
async fn a_special_number_skips_a_regular_episode_in_season_zero() {
    // A crosswalk that puts the entry itself into TMDB's specials season: the
    // regular episode and the explicit special must not share a number.
    let data = crosswalk(&[]);
    let specials = season(tv(100, Some(24)), tmdb(900), 0, 0, 24, 0);
    let map = mapped(
        "Anime/Show",
        &["Show - 01.mkv", "Show - SP1.mkv"],
        &specials,
        &data,
    );
    assert_eq!(
        keys(&map),
        vec!["s00e01 Show - 01.mkv", "s00e02 Show - SP1.mkv"]
    );
}

#[tokio::test]
async fn an_entry_without_a_crosswalk_is_its_own_show() {
    let data = crosswalk(&[]);
    let season = season(tv(77, Some(12)), anilist(77), 1, 0, 12, 0);
    let map = mapped("Anime/Show", &["Show - 01.mkv"], &season, &data);
    assert_eq!(map.show, anilist(77));
    assert_eq!(keys(&map), vec!["s01e01 Show - 01.mkv"]);
}

#[test]
fn an_airing_entry_keeps_a_new_episode_in_its_season() {
    let data = crosswalk(&[]);
    let airing = season(releasing(tv(100, Some(12))), tmdb(900), 1, 0, 12, 0);
    let map = mapped("Anime/Show", &["Show - 13.mkv"], &airing, &data);
    assert_eq!(
        keys(&map),
        vec!["s01e13 Show - 13.mkv"],
        "a stale episode count is not an overflow"
    );
}

#[tokio::test]
async fn a_film_has_no_episode_map() {
    let data = crosswalk(&[]);
    let film = season(entry(60, "MOVIE", Some(1), &[]), anilist(60), 1, 0, 1, 0);
    let parsed = parse_release("Anime/Show", &["Show.mkv"]);
    assert!(map_episodes(&parsed, &film, Some(&data)).is_none());
}

#[tokio::test]
async fn the_resolver_and_the_mapper_agree_on_a_season_hint() {
    let source = Source::new(vec![
        tv_with_sequel(1, 12, 2),
        tv_with_sequel(2, 12, 3),
        tv(3, Some(12)),
    ]);
    let data = crosswalk(&[(1, 900, Some(1)), (2, 900, Some(2)), (3, 900, Some(3))]);
    let resolver = bakalibrary_matcher::season::SeasonResolver::new(&source);
    let target = resolver
        .resolve(1, Some(2), Some(&data))
        .await
        .expect("the source answers")
        .expect("the entry exists");
    let map = mapped("Anime/Show S2", &["Show S2 - 01.mkv"], &target, &data);
    assert_eq!(map.show, tmdb(900));
    assert_eq!(keys(&map), vec!["s02e01 Show S2 - 01.mkv"]);
}

#[test]
fn an_sp_file_without_a_number_goes_to_season_zero() {
    let data = crosswalk(&[(100, 900, Some(1))]);
    let season = season(tv(100, Some(12)), tmdb(900), 1, 0, 12, 0);
    let map = mapped(
        "Anime/Show",
        &["Show - 01.mkv", "Show - SP.mkv"],
        &season,
        &data,
    );
    assert_eq!(
        keys(&map),
        vec!["s00e01 Show - SP.mkv", "s01e01 Show - 01.mkv"]
    );
    assert_eq!(map.episodes[0].origin, EpisodeOrigin::Special);
}

#[test]
fn a_special_folder_file_without_a_number_goes_to_season_zero() {
    let data = crosswalk(&[(100, 900, Some(1))]);
    let season = season(tv(100, Some(12)), tmdb(900), 1, 0, 12, 0);
    let map = mapped(
        "Anime/Show",
        &[
            "Show - 01.mkv",
            "OVA/Show - OVA.mkv",
            "Specials/Show - Bonus.mkv",
        ],
        &season,
        &data,
    );
    assert_eq!(
        keys(&map),
        vec![
            "s00e01 OVA/Show - OVA.mkv",
            "s00e02 Specials/Show - Bonus.mkv",
            "s01e01 Show - 01.mkv",
        ]
    );
}

#[test]
fn an_unnumbered_file_without_a_special_marker_is_not_mapped() {
    let data = crosswalk(&[(100, 900, Some(1))]);
    let season = season(tv(100, Some(12)), tmdb(900), 1, 0, 12, 0);
    let map = mapped("Anime/Show", &["Show.mkv"], &season, &data);
    assert!(map.episodes.is_empty());
}
