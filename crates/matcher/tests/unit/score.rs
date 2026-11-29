//! Score adjustments and their interaction with the title similarity.

use bakalibrary_matcher::candidate::{Candidate, Format, Provider};
use bakalibrary_matcher::score::{
    EPISODE_OVERFLOW, FORMAT_FIT, FORMAT_MISMATCH, PREFIX_START, ReleaseSignals, SEASON_MATCH,
    SEASON_MISMATCH, SUBTITLE_EXTRA, YEAR_MATCH, YEAR_MISMATCH, score,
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
    assert!((score(&release, &value).adjustment.season + SEASON_MISMATCH).abs() < 1e-12);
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

/// A 2007 film entry with the given primary title.
fn film(title: &str) -> Candidate {
    Candidate {
        provider: Provider::Tmdb,
        provider_id: title.len().to_string(),
        kind: MediaKind::Movie,
        format: Format::Movie,
        titles: vec![title.to_owned()],
        episodes: None,
        year: Some(2007),
        airing: false,
        season: None,
    }
}

#[test]
fn a_subtitle_the_release_does_not_name_costs_the_subtitle_penalty() {
    let signals = signals("28 weeks later");
    let bare = score(&signals, &film("28 Weeks Later"));
    let rage = score(&signals, &film("28 Weeks Later: Rage"));
    let squaddies = score(&signals, &film("28 Weeks Later (Squaddies Story)"));

    assert_eq!(bare.adjustment.subtitle, 0.0);
    assert!((rage.adjustment.subtitle + SUBTITLE_EXTRA).abs() < 1e-12);
    assert!((squaddies.adjustment.subtitle + SUBTITLE_EXTRA).abs() < 1e-12);
    assert!(squaddies.similarity < 1.0, "the bracketed subtitle is kept");
}

#[test]
fn a_season_or_cour_marker_is_not_a_different_work() {
    let signals = signals("nier automata ver 1 1a");
    let mut part = candidate("NieR:Automata Ver1.1a Cour 2");
    part.format = Format::Tv;
    let scored = score(&signals, &part);
    assert_eq!(scored.adjustment.subtitle, 0.0, "{scored:?}");
}

#[test]
fn the_unclamped_score_orders_candidates_that_clamp_to_one() {
    let release = bakalibrary_parse::parse_release(
        "28.Weeks.Later.2007.1080p.BluRay.2xRus.Ukr.Eng.HDCLUB-SbR.mkv",
        &[],
    );
    let signals = ReleaseSignals::from_parsed(&release);
    let bare = score(&signals, &film("28 Weeks Later"));
    let rage = score(&signals, &film("28 Weeks Later: Rage"));

    assert_eq!(bare.score, 1.0);
    assert!(bare.raw > 1.0, "the bare title sums past one: {}", bare.raw);
    assert!(
        rage.score < 1.0,
        "the subtitle keeps it below one: {}",
        rage.score
    );
    assert!(bare.raw - rage.raw > 0.05, "{} vs {}", bare.raw, rage.raw);
}

#[test]
fn the_bare_title_wins_the_28_weeks_later_search() {
    use bakalibrary_matcher::decision::{Decision, Outcome, Thresholds};

    let release = bakalibrary_parse::parse_release(
        "28.Weeks.Later.2007.1080p.BluRay.2xRus.Ukr.Eng.HDCLUB-SbR.mkv",
        &[],
    );
    let signals = ReleaseSignals::from_parsed(&release);
    let candidates = vec![
        film("28 Weeks Later: Rage"),
        film("28 Weeks Later"),
        film("28 Weeks Later (Squaddies Story)"),
    ];
    let decision = Decision::decide(&signals, &candidates, Thresholds::default());

    assert_eq!(decision.outcome, Outcome::Accepted, "{decision:?}");
    assert_eq!(
        decision
            .winner()
            .map(|winner| winner.candidate.titles[0].as_str()),
        Some("28 Weeks Later")
    );
}

#[test]
fn a_title_that_starts_with_the_release_title_clears_the_margin() {
    use bakalibrary_matcher::decision::{Decision, Outcome, Thresholds};

    let release = bakalibrary_parse::parse_release("Black.Mirror.S06.1080p.WEB-DL.H264.mkv", &[]);
    let signals = ReleaseSignals::from_parsed(&release);
    let exact = candidate("Black Mirror");
    let longer = candidate("Little Black Mirror");

    let exact_score = score(&signals, &exact);
    let longer_score = score(&signals, &longer);
    assert_eq!(exact_score.adjustment.prefix, PREFIX_START);
    assert_eq!(longer_score.adjustment.prefix, 0.0);
    assert!(
        exact_score.raw - longer_score.raw > Thresholds::default().margin,
        "{} vs {}",
        exact_score.raw,
        longer_score.raw
    );

    let decision = Decision::decide(&signals, &[longer, exact], Thresholds::default());
    assert_eq!(decision.outcome, Outcome::Accepted, "{decision:?}");
    assert_eq!(
        decision
            .winner()
            .map(|winner| winner.candidate.titles[0].as_str()),
        Some("Black Mirror")
    );
}

#[test]
fn season_and_movie_markers_are_dropped_for_the_comparison_only() {
    use bakalibrary_matcher::score::comparison_title;

    assert_eq!(
        comparison_title("Sousou no Frieren 3rd Season"),
        "sousou no frieren"
    );
    assert_eq!(
        comparison_title("Sousou no Frieren Season 2"),
        "sousou no frieren"
    );
    assert_eq!(comparison_title("Blame! (Movie)"), "blame");
    assert_eq!(
        comparison_title("Attack on Titan Part 2"),
        "attack on titan"
    );
    assert_eq!(
        comparison_title("Kaguya-sama: Love Is War"),
        "kaguya sama love is war"
    );
    assert_eq!(
        comparison_title("Movie"),
        "movie",
        "a title that is only a marker is kept"
    );
    assert_eq!(
        comparison_title("Sousou no Frieren II"),
        "sousou no frieren ii",
        "roman sequels stay"
    );

    let release = signals("sousou no frieren");
    let mut value = candidate("Sousou no Frieren 3rd Season");
    value.titles = vec!["Sousou no Frieren 3rd Season".to_owned()];
    let scored = score(&release, &value);
    assert!(
        (scored.similarity - 1.0).abs() < 1e-12,
        "{}",
        scored.similarity
    );
    assert_eq!(
        value.titles,
        vec!["Sousou no Frieren 3rd Season".to_owned()],
        "display titles are untouched"
    );
}

#[test]
fn the_season_named_in_the_title_is_scored() {
    use bakalibrary_matcher::score::{SEASON_MATCH, SEASON_MISMATCH, title_season};

    assert_eq!(
        title_season("Tensei Shitara Slime Datta Ken 3rd Season"),
        Some(3)
    );
    assert_eq!(
        title_season("Tensei Shitara Slime Datta Ken 4th Season Part 3"),
        Some(4)
    );
    assert_eq!(title_season("Sousou no Frieren Season 2"), Some(2));
    assert_eq!(title_season("Sousou no Frieren II"), None);

    let mut release = signals("tensei shitara slime datta ken");
    release.season = Some(3);
    let mut third = candidate("Tensei Shitara Slime Datta Ken 3rd Season");
    third.season = None;
    let mut fourth = candidate("Tensei Shitara Slime Datta Ken 4th Season Part 3");
    fourth.season = None;
    let third_score = score(&release, &third);
    let fourth_score = score(&release, &fourth);
    assert!((third_score.adjustment.season - SEASON_MATCH).abs() < 1e-12);
    assert!((fourth_score.adjustment.season + SEASON_MISMATCH).abs() < 1e-12);
    assert!(
        third_score.raw - fourth_score.raw > 0.09,
        "{} vs {}",
        third_score.raw,
        fourth_score.raw
    );
}
