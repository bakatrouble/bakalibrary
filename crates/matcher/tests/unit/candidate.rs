//! Mapping AniList and TMDB search hits to candidates.

use bakalibrary_matcher::candidate::{Candidate, Format, Provider};
use bakalibrary_providers::anilist::SearchHit;
use bakalibrary_schema::MediaKind;
use serde_json::json;

use crate::support::{hits_for, tmdb_movie_hits, tmdb_show_hits};

/// The first recorded AniList hit for a release.
fn anilist(release: &str) -> Candidate {
    let hit: SearchHit = serde_json::from_value(hits_for(release).remove(0)).expect("search hit");
    Candidate::anilist(&hit)
}

#[test]
fn anilist_keeps_the_primary_titles_and_the_synonyms() {
    let candidate = anilist("Anime/Bishounen Tanteidan");
    assert_eq!(candidate.provider, Provider::Anilist);
    assert_eq!(candidate.provider_id, "113428");
    assert_eq!(candidate.titles[0], "Bishounen Tanteidan");
    assert_eq!(candidate.titles[1], "Pretty Boy Detective Club");
    assert!(
        candidate.titles.len() >= 5,
        "romaji, english, native and the synonyms: {:?}",
        candidate.titles
    );
    assert!(
        candidate
            .titles
            .iter()
            .all(|title| !title.trim().is_empty()),
        "no blank title survives"
    );
}

#[test]
fn anilist_carries_the_fields_the_score_reads() {
    let candidate = anilist("Anime/Bishounen Tanteidan");
    assert_eq!(candidate.kind, MediaKind::Anime);
    assert_eq!(candidate.format, Format::Tv);
    assert_eq!(candidate.episodes, Some(12));
    assert_eq!(candidate.year, Some(2021));
    assert!(!candidate.airing, "the entry finished in 2021");
    assert_eq!(candidate.season, None, "the resolver has not run");
}

#[test]
fn anilist_formats_map_to_the_scoring_kinds() {
    assert_eq!(
        anilist("Anime/Blame! (Movie) [BDRip 1920x804 x264 FLAC]").format,
        Format::Movie
    );
    assert_eq!(
        anilist("Anime/[NanDesuKa] Kaguya-sama wa Kokurasetai - OVA [WEBRip 1080p x264 AAC]")
            .format,
        Format::Ova
    );
    assert_eq!(
        anilist("Anime/Shikanoko Nokonoko Koshitantan - Season 1 (2024)").format,
        Format::Ona
    );
}

#[test]
fn a_releasing_entry_is_airing() {
    let mut value = hits_for("Anime/Yani Neko [WEB-DL 1080p]").remove(0);
    value["status"] = json!("RELEASING");
    let hit: SearchHit = serde_json::from_value(value).expect("search hit");
    assert!(Candidate::anilist(&hit).airing);
}

#[test]
fn a_non_positive_episode_count_is_dropped() {
    let mut value = hits_for("Anime/Bishounen Tanteidan").remove(0);
    value["episodes"] = json!(0);
    let hit: SearchHit = serde_json::from_value(value).expect("search hit");
    assert_eq!(Candidate::anilist(&hit).episodes, None);
}

#[test]
fn a_tmdb_movie_uses_the_localised_and_original_titles() {
    let movie = &tmdb_movie_hits()[0];
    let candidate = Candidate::tmdb_movie(movie);
    assert_eq!(candidate.provider, Provider::Tmdb);
    assert_eq!(candidate.provider_id, "9362");
    assert_eq!(candidate.kind, MediaKind::Movie);
    assert_eq!(candidate.format, Format::Movie);
    assert_eq!(candidate.titles, ["Tremors"]);
    assert_eq!(candidate.year, Some(1990));
    assert_eq!(
        candidate.episodes, None,
        "a search hit has no episode count"
    );
    assert!(!candidate.airing);
}

#[test]
fn a_tmdb_show_is_a_series_with_its_first_air_year() {
    let show = &tmdb_show_hits()[0];
    let candidate = Candidate::tmdb_show(show);
    assert_eq!(candidate.provider, Provider::Tmdb);
    assert_eq!(candidate.provider_id, "40008");
    assert_eq!(candidate.kind, MediaKind::Show);
    assert_eq!(candidate.format, Format::Tv);
    assert_eq!(candidate.year, Some(2013));
}

#[test]
fn the_resolver_sets_the_season_position() {
    let candidate = anilist("Anime/Bishounen Tanteidan").with_season(Some(2));
    assert_eq!(candidate.season, Some(2));
}

#[test]
fn the_episodic_and_film_predicates_cover_the_formats() {
    assert!(Format::Tv.episodic());
    assert!(Format::TvShort.episodic());
    assert!(Format::Ona.episodic());
    assert!(Format::Ova.episodic());
    assert!(!Format::Special.episodic());
    assert!(!Format::Movie.episodic());
    assert!(Format::Movie.film());
    assert!(!Format::Music.film());
    assert_eq!(Format::Movie, Format::movie());
    assert_eq!(Format::Tv, Format::show());
}
