//! Score adjustments and their interaction with the title similarity.

use bakalibrary_matcher::candidate::{Candidate, Format, Provider};
use bakalibrary_matcher::score::{
    EPISODE_OVERFLOW, FORMAT_FIT, FORMAT_MISMATCH, ReleaseSignals, SEASON_MATCH, YEAR_MATCH,
    YEAR_MISMATCH, score,
};
use bakalibrary_parse::{EpisodeNumber, KindHint, ParsedRelease, TitleCandidate, TitleSource};
use bakalibrary_schema::MediaKind;

/// A candidate with the given primary title and TV defaults.
fn candidate(title: &str) -> Candidate {
    Candidate {
        provider: Provider::Anilist,
        provider_id: "1".to_owned(),
        kind: MediaKind::Anime,
        format: Format::Tv,
        titles: vec![title.to_owned()],
        episodes: Some(12),
        year: Some(2024),
        airing: false,
        season: None,
    }
}

/// Signals for an episode release titled `title`.
fn signals(title: &str) -> ReleaseSignals {
    ReleaseSignals {
        titles: vec![title.to_owned()],
        ..ReleaseSignals::default()
    }
}

#[test]
fn the_title_similarity_is_the_best_provider_title_pair() {
    let signals = signals("sousou no frieren");
    let mut value = candidate("unrelated");
    value.titles = vec!["unrelated".to_owned(), "Sousou no Frieren".to_owned()];
    let scored = score(&signals, &value);
    assert!((scored.similarity - 1.0).abs() < 1e-12);
    assert!((scored.score - 1.0).abs() < 1e-12, "clamped at one");
}

#[test]
fn an_exact_year_adds_and_a_different_year_subtracts() {
    let mut value = candidate("frieren");
    let mut release = signals("frieren");
    release.year = Some(2024);
    assert!((score(&release, &value).adjustment.year - YEAR_MATCH).abs() < 1e-12);

    release.year = Some(2023);
    assert!((score(&release, &value).adjustment.year + YEAR_MISMATCH).abs() < 1e-12);

    release.year = None;
    assert!((score(&release, &value).adjustment.year).abs() < 1e-12);
    value.year = None;
    release.year = Some(2023);
    assert!((score(&release, &value).adjustment.year).abs() < 1e-12);
}

#[test]
fn a_show_year_is_not_compared_with_a_season_year() {
    let mut show = candidate("taxi driver");
    show.kind = MediaKind::Show;
    show.format = Format::Tv;
    show.year = Some(2021);
    let mut release = signals("taxi driver");
    release.year = Some(2023);
    assert!(
        (score(&release, &show).adjustment.year).abs() < 1e-12,
        "a TMDB show's first air year says nothing about season 2"
    );
}

#[test]
fn a_film_release_prefers_films_and_an_episode_release_prefers_episodes() {
    let mut release = signals("paprika");
    release.kind = Some(KindHint::Movie);
    let mut film = candidate("paprika");
    film.format = Format::Movie;
    assert!((score(&release, &film).adjustment.format - FORMAT_FIT).abs() < 1e-12);

    let episodic = candidate("paprika");
    assert!((score(&release, &episodic).adjustment.format + FORMAT_MISMATCH).abs() < 1e-12);

    let mut release = signals("paprika");
    release.kind = Some(KindHint::Episode);
    assert!((score(&release, &episodic).adjustment.format - FORMAT_FIT).abs() < 1e-12);
    assert!((score(&release, &film).adjustment.format + FORMAT_MISMATCH).abs() < 1e-12);
}

#[test]
fn a_special_or_unknown_kind_gets_no_format_adjustment() {
    let film = {
        let mut value = candidate("paprika");
        value.format = Format::Movie;
        value
    };
    let mut release = signals("paprika");
    release.kind = Some(KindHint::Extra);
    assert!((score(&release, &film).adjustment.format).abs() < 1e-12);
    release.kind = None;
    assert!((score(&release, &film).adjustment.format).abs() < 1e-12);
}

#[test]
fn episodes_above_a_finished_entry_subtract() {
    let mut release = signals("westworld");
    release.last_episode = Some(EpisodeNumber::new(25));
    let mut value = candidate("westworld");
    value.episodes = Some(12);
    assert!((score(&release, &value).adjustment.episodes + EPISODE_OVERFLOW).abs() < 1e-12);

    value.airing = true;
    assert!(
        (score(&release, &value).adjustment.episodes).abs() < 1e-12,
        "a still-airing entry may grow"
    );

    value.airing = false;
    value.episodes = Some(25);
    assert!((score(&release, &value).adjustment.episodes).abs() < 1e-12);
}

#[test]
fn a_half_episode_above_the_count_subtracts() {
    let mut release = signals("westworld");
    release.last_episode = Some(EpisodeNumber {
        whole: 48,
        hundredths: 50,
    });
    let mut value = candidate("westworld");
    value.episodes = Some(48);
    assert!((score(&release, &value).adjustment.episodes + EPISODE_OVERFLOW).abs() < 1e-12);
}

#[test]
fn a_matching_season_chain_position_adds() {
    let mut release = signals("kaguya sama wa kokurasetai");
    release.season = Some(2);
    let mut value = candidate("kaguya sama wa kokurasetai ultra romantic");
    value.season = Some(2);
    assert!((score(&release, &value).adjustment.season - SEASON_MATCH).abs() < 1e-12);

    value.season = Some(1);
    assert!((score(&release, &value).adjustment.season).abs() < 1e-12);
    value.season = None;
    assert!((score(&release, &value).adjustment.season).abs() < 1e-12);
    release.season = None;
    value.season = Some(2);
    assert!((score(&release, &value).adjustment.season).abs() < 1e-12);
}

#[test]
fn the_score_never_leaves_the_unit_interval() {
    let mut release = signals("sousou no frieren");
    release.year = Some(2024);
    release.season = Some(2);
    let mut value = candidate("Sousou no Frieren");
    value.year = Some(2024);
    value.season = Some(2);
    let scored = score(&release, &value);
    assert!((scored.similarity - 1.0).abs() < 1e-12);
    assert!(scored.adjustment.total() > 0.0);
    assert!((scored.score - 1.0).abs() < 1e-12);

    let unrelated = candidate("a completely different title");
    assert!(score(&release, &unrelated).score < 0.5);
}

#[test]
fn signals_come_from_the_parsed_release() {
    let parsed = ParsedRelease {
        titles: vec![TitleCandidate {
            text: "Sousou no Frieren".to_owned(),
            normalized: "sousou no frieren".to_owned(),
            source: TitleSource::Invariant,
        }],
        year: Some(2023),
        season: Some(1),
        kind: Some(KindHint::Episode),
        episodes: Some(bakalibrary_parse::EpisodeRange {
            first: EpisodeNumber::new(1),
            last: EpisodeNumber::new(28),
        }),
        ..ParsedRelease::default()
    };
    let signals = ReleaseSignals::from_parsed(&parsed);
    assert_eq!(signals.titles, ["sousou no frieren"]);
    assert_eq!(signals.year, Some(2023));
    assert_eq!(signals.season, Some(1));
    assert_eq!(signals.last_episode, Some(EpisodeNumber::new(28)));
    assert_eq!(signals.kind, Some(KindHint::Episode));
}
