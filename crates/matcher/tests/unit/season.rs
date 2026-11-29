//! The SEQUEL chain walk, the hint target and the crosswalk group.

use bakalibrary_matcher::candidate::{Candidate, Format, Provider};
use bakalibrary_matcher::season::{ResolvedSeason, SeasonResolver};
use bakalibrary_schema::{MediaKind, ProviderKind, ProviderRef};

use crate::season_support::{Source, crosswalk, entry, linked, media, tv, tv_with_sequel};

fn resolver(source: &Source) -> SeasonResolver<'_> {
    SeasonResolver::new(source)
}

async fn resolved(
    source: &Source,
    id: i32,
    hint: Option<u32>,
    data: Option<&bakalibrary_providers::crosswalk::Crosswalk>,
) -> ResolvedSeason {
    resolver(source)
        .resolve(id, hint, data)
        .await
        .expect("the source answers")
        .expect("the entry exists")
}

#[tokio::test]
async fn a_season_hint_walks_the_sequel_chain() {
    let source = Source::new(vec![
        tv_with_sequel(1, 24, 2),
        tv_with_sequel(2, 12, 3),
        tv(3, Some(12)),
    ]);
    let season = resolved(&source, 1, Some(3), None).await;
    assert_eq!(season.media.id, 3);
    assert_eq!(season.position, 3);
    assert_eq!(season.prequel_episodes, Some(36));
    assert!(!season.hint_unmet);
    assert_eq!(
        season.group.show,
        ProviderRef::new(ProviderKind::Anilist, 3),
        "without a crosswalk the entry is its own show"
    );
    assert_eq!(season.group.season, 1);
}

#[tokio::test]
async fn a_hit_on_a_later_season_knows_its_position() {
    let source = Source::new(vec![
        linked(1, 24, None, Some(2)),
        linked(2, 12, Some(1), Some(3)),
        linked(3, 12, Some(2), None),
    ]);
    let season = resolved(&source, 2, None, None).await;
    assert_eq!(season.media.id, 2);
    assert_eq!(season.position, 2);
    assert_eq!(season.prequel_episodes, Some(24));
}

#[tokio::test]
async fn the_crosswalk_season_wins_over_the_chain_position() {
    let source = Source::new(vec![
        tv_with_sequel(1, 24, 2),
        tv_with_sequel(2, 12, 3),
        tv(3, Some(12)),
    ]);
    let data = crosswalk(&[(1, 100, Some(1)), (2, 100, Some(2)), (3, 100, Some(3))]);
    let season = resolved(&source, 1, Some(3), Some(&data)).await;
    assert_eq!(season.media.id, 3);
    assert_eq!(
        season.group.show,
        ProviderRef::new(ProviderKind::TmdbTv, 100)
    );
    assert_eq!(season.group.season, 3);
    assert_eq!(season.group.base, Some(0));
    assert_eq!(season.group.capacity, Some(12));
}

#[tokio::test]
async fn a_split_cour_part_continues_the_tmdb_season() {
    // A season 2 cut into two 13/12 episode entries that TMDB keeps as one
    // season: the second part starts after the first part's 13 episodes.
    let source = Source::new(vec![
        linked(10, 12, None, Some(20)),
        linked(20, 13, Some(10), Some(21)),
        linked(21, 12, Some(20), None),
    ]);
    let data = crosswalk(&[(10, 500, Some(1)), (20, 500, Some(2)), (21, 500, Some(2))]);
    let part = resolved(&source, 21, Some(2), Some(&data)).await;
    assert_eq!(part.media.id, 21, "the part's own season keeps the hit");
    assert_eq!(part.group.base, Some(13));
    assert_eq!(part.group.capacity, Some(25));
    assert_eq!(part.prequel_episodes, Some(25));
}

#[tokio::test]
async fn a_crosswalk_show_without_a_season_number_is_its_own_group() {
    // The real anime-lists dataset has rows that name a TMDB show but leave
    // the season blank (finished TV shows such as Hikaru no Go). The entry
    // must still carry its own episode count as its capacity, not zero.
    let source = Source::new(vec![tv(1, Some(75))]);
    let data = crosswalk(&[(1, 30982, None)]);
    let season = resolved(&source, 1, None, Some(&data)).await;
    assert_eq!(
        season.group.show,
        ProviderRef::new(ProviderKind::TmdbTv, 30982)
    );
    assert_eq!(season.group.base, Some(0));
    assert_eq!(season.group.capacity, Some(75));
}

#[tokio::test]
async fn a_hint_beyond_the_chain_keeps_the_matched_entry() {
    let source = Source::new(vec![tv_with_sequel(1, 12, 2), tv(2, Some(12))]);
    let season = resolved(&source, 1, Some(4), None).await;
    assert_eq!(season.media.id, 1);
    assert!(season.hint_unmet);
}

#[tokio::test]
async fn a_missing_entry_stops_the_walk() {
    let source = Source::new(vec![entry(
        1,
        "TV",
        Some(12),
        &[("PREQUEL", 99, "TV", Some(12), Some(2010))],
    )]);
    let season = resolved(&source, 1, None, None).await;
    assert_eq!(season.position, 1);
    assert_eq!(season.prequel_episodes, Some(0));
}

#[tokio::test]
async fn a_side_story_is_not_a_chain_step() {
    let source = Source::new(vec![
        entry(
            1,
            "TV",
            Some(26),
            &[
                ("SEQUEL", 2, "TV", Some(12), Some(2021)),
                ("SIDE_STORY", 9, "OVA", Some(4), Some(2018)),
            ],
        ),
        tv(2, Some(12)),
    ]);
    assert_eq!(resolved(&source, 1, None, None).await.position, 1);
    assert_eq!(resolved(&source, 1, Some(2), None).await.media.id, 2);
}

#[tokio::test]
async fn a_chain_cycle_stops_at_the_first_repeat() {
    let source = Source::new(vec![
        entry(
            1,
            "TV",
            Some(12),
            &[("PREQUEL", 2, "TV", Some(12), Some(2019))],
        ),
        entry(
            2,
            "TV",
            Some(12),
            &[("PREQUEL", 1, "TV", Some(12), Some(2020))],
        ),
    ]);
    let season = resolved(&source, 1, None, None).await;
    assert_eq!(season.position, 2, "the cycle adds one step and stops");
}

#[tokio::test]
async fn several_sequels_are_ordered_by_year_then_id() {
    let source = Source::new(vec![
        entry(
            1,
            "TV",
            Some(12),
            &[
                ("SEQUEL", 5, "TV", Some(12), Some(2022)),
                ("SEQUEL", 3, "TV", Some(11), Some(2021)),
            ],
        ),
        tv(5, Some(12)),
        tv(3, Some(11)),
    ]);
    assert_eq!(resolved(&source, 1, Some(2), None).await.media.id, 3);
}

#[tokio::test]
async fn annotate_sets_positions_and_crosswalk_seasons() {
    let source = Source::new(vec![
        tv_with_sequel(1, 24, 2),
        tv(2, Some(12)),
        tv(50, Some(10)),
        entry(60, "MOVIE", Some(1), &[]),
    ]);
    let data = crosswalk(&[(1, 700, Some(1)), (2, 700, Some(2))]);
    let candidates = vec![
        candidate(1, Format::Tv),
        candidate(2, Format::Tv),
        candidate(50, Format::Tv),
        candidate(60, Format::Movie),
        tmdb_candidate(),
    ];
    let annotated = SeasonResolver::new(&source)
        .annotate(&candidates, Some(&data))
        .await
        .expect("the source answers");
    assert_eq!(annotated[0].season, Some(1));
    assert_eq!(annotated[1].season, Some(2));
    assert_eq!(annotated[2].season, None, "a standalone entry has no chain");
    assert_eq!(annotated[3].season, None, "a film is not in the chain");
    assert_eq!(
        annotated[4].season, None,
        "TMDB candidates keep their season"
    );
}

#[tokio::test]
async fn the_resolved_candidate_carries_the_library_season() {
    let source = Source::new(vec![tv(3, Some(12))]);
    let data = crosswalk(&[(3, 900, Some(4))]);
    let season = resolved(&source, 3, None, Some(&data)).await;
    let candidate = season.candidate();
    assert_eq!(candidate.provider_id, "3");
    assert_eq!(candidate.season, Some(4));
    assert_eq!(candidate.kind, MediaKind::Anime);
    assert_eq!(candidate.titles, vec!["Entry 3".to_owned()]);
}

#[tokio::test]
async fn an_unknown_entry_resolves_to_nothing() {
    let source = Source::new(vec![]);
    let season = resolver(&source)
        .resolve(7, Some(2), None)
        .await
        .expect("an empty source is not a failure");
    assert!(season.is_none());
}

#[tokio::test]
async fn a_movie_entry_decodes_with_its_format() {
    let media = media(entry(60, "MOVIE", Some(1), &[]));
    assert_eq!(
        media.format,
        Some(bakalibrary_providers::anilist::MediaFormat::Movie)
    );
}

#[tokio::test]
async fn another_show_ends_the_season_group() {
    // The chain continues into a spin-off with its own TMDB show; that entry
    // must not contribute episodes to this season's capacity.
    let source = Source::new(vec![
        linked(1, 12, None, Some(2)),
        linked(2, 10, Some(1), Some(3)),
        linked(3, 8, Some(2), None),
    ]);
    let data = crosswalk(&[(1, 900, Some(1)), (2, 901, Some(1)), (3, 900, Some(1))]);
    let season = resolved(&source, 1, None, Some(&data)).await;
    assert_eq!(season.group.show, tmdb(900));
    assert_eq!(season.group.capacity, Some(12));
}

#[tokio::test]
async fn the_recorded_kaguya_chain_resolves_season_two() {
    let source = crate::season_support::recorded();
    let data = crosswalk(&[
        (101_921, 83_121, Some(1)),
        (112_641, 83_121, Some(2)),
        (125_368, 83_121, Some(0)),
    ]);
    let season = resolved(&source, 101_921, Some(2), Some(&data)).await;
    assert_eq!(season.media.id, 112_641, "the real SEQUEL edge names S2");
    assert_eq!(season.group.show, tmdb(83_121));
    assert_eq!(season.group.season, 2);
    assert_eq!(season.group.capacity, Some(12));
    assert_eq!(season.prequel_episodes, Some(12));
}

/// Regression: an AniList entry with no crosswalk show is its own show, and its
/// season 1 is a placeholder. The resolved candidate must not carry it, or the
/// stored season comes back as the release's hint and the episodes move to the
/// chain's first entry (Kaguya-sama Ultra Romantic was linked to Season 1).
#[tokio::test]
async fn an_entry_without_a_crosswalk_show_carries_no_library_season() {
    let source = crate::season_support::recorded();
    let season = resolved(&source, 125_367, None, None).await;

    assert_eq!(season.media.id, 125_367, "no hint keeps the matched entry");
    assert_eq!(
        season.group.show,
        ProviderRef::new(ProviderKind::Anilist, 125_367)
    );
    assert_eq!(season.candidate().season, None);
}

/// A crosswalk season is a real library season and stays on the candidate.
#[tokio::test]
async fn a_crosswalk_season_stays_on_the_candidate() {
    let source = crate::season_support::recorded();
    let data = crosswalk(&[(125_367, 83_121, Some(3))]);
    let season = resolved(&source, 125_367, None, Some(&data)).await;

    assert_eq!(season.group.show, tmdb(83_121));
    assert_eq!(season.candidate().season, Some(3));
}

fn tmdb(id: i64) -> ProviderRef {
    ProviderRef::new(ProviderKind::TmdbTv, id)
}

fn candidate(id: i32, format: Format) -> Candidate {
    Candidate {
        provider: Provider::Anilist,
        provider_id: id.to_string(),
        kind: MediaKind::Anime,
        format,
        titles: vec![format!("Entry {id}")],
        episodes: Some(12),
        year: Some(2020),
        airing: false,
        season: None,
    }
}

fn tmdb_candidate() -> Candidate {
    Candidate {
        provider: Provider::Tmdb,
        provider_id: "1396".to_owned(),
        kind: MediaKind::Show,
        format: Format::Tv,
        titles: vec!["Breaking Bad".to_owned()],
        episodes: None,
        year: Some(2008),
        airing: false,
        season: None,
    }
}

/// A TV entry with a romaji title, for the title-named season tests.
fn titled(
    id: i32,
    romaji: &str,
    episodes: i32,
    relations: &[(&'static str, i32)],
) -> serde_json::Value {
    let edges: Vec<crate::season_support::Edge> = relations
        .iter()
        .map(|(relation, node)| (*relation, *node, "TV", Some(episodes), Some(2020)))
        .collect();
    let mut value = entry(id, "TV", Some(episodes), &edges);
    value["title"]["romaji"] = serde_json::json!(romaji);
    value
}

/// Re Zero: a season, a second season, its split-cour second part, and a third
/// season. The part takes a chain slot, so the third season is chain position 4.
fn rezero() -> Source {
    Source::new(vec![
        titled(
            1,
            "Re Zero kara Hajimeru Isekai Seikatsu",
            25,
            &[("SEQUEL", 2)],
        ),
        titled(
            2,
            "Re Zero kara Hajimeru Isekai Seikatsu 2nd Season",
            25,
            &[("PREQUEL", 1), ("SEQUEL", 3)],
        ),
        titled(
            3,
            "Re Zero kara Hajimeru Isekai Seikatsu 2nd Season Part 2",
            12,
            &[("PREQUEL", 2), ("SEQUEL", 4)],
        ),
        titled(
            4,
            "Re Zero kara Hajimeru Isekai Seikatsu 3rd Season",
            16,
            &[("PREQUEL", 3)],
        ),
    ])
}

#[tokio::test]
async fn a_season_hint_is_matched_by_the_title_not_the_chain_slot() {
    let source = rezero();
    let target = resolved(&source, 4, Some(3), None).await;
    assert_eq!(
        target.media.id, 4,
        "the 3rd Season entry, not the second part"
    );
}

#[tokio::test]
async fn a_candidate_takes_the_season_its_title_names_before_its_chain_slot() {
    let source = rezero();
    let third = Candidate::anilist_entry(&media(source.entry(4)));
    let part = Candidate::anilist_entry(&media(source.entry(3)));
    let annotated = resolver(&source)
        .annotate(&[third, part], None)
        .await
        .expect("the source answers");
    assert_eq!(annotated[0].season, Some(3));
    assert_eq!(
        annotated[1].season,
        Some(2),
        "the part names the second season"
    );
}
