//! The anitomy wrapper and its hunch fallback.

use bakalibrary_parse::KindHint;
use bakalibrary_parse::filename::parse_names;
use bakalibrary_parse::parse_name;
use bakalibrary_parse::types::EpisodeNumber;

#[test]
fn a_western_episode_parses_completely() {
    let parsed = parse_name("The_Mentalist_S01E01_x265_720p_BluRay_30NAMA.mkv");
    assert_eq!(parsed.title.as_deref(), Some("The Mentalist"));
    assert_eq!(parsed.season, Some(1));
    assert_eq!(parsed.episode, Some(EpisodeNumber::new(1)));
    assert_eq!(parsed.kind, Some(KindHint::Episode));
}

#[test]
fn a_movie_year_is_not_part_of_the_title() {
    let parsed = parse_name("Chou Kaguya-hime (2026) [BDRip 1080p x265 FLAC].mkv");
    assert_eq!(parsed.title.as_deref(), Some("Chou Kaguya-hime"));
    assert_eq!(parsed.year, Some(2026));
    assert_eq!(parsed.episode, None);
    assert_eq!(parsed.kind, Some(KindHint::Movie));

    let snatch = parse_name("Snatch.2000.1080p.BDRip.x264.DD.DTS.SRT.-MaLLIeHbKa.mkv");
    assert_eq!(snatch.title.as_deref(), Some("Snatch"));
    assert_eq!(snatch.year, Some(2000));
    assert_eq!(snatch.episode, None);
    assert_eq!(snatch.kind, Some(KindHint::Movie));
}

#[test]
fn a_bare_number_is_an_episode() {
    let parsed = parse_name("Luminous Witches 01 (BDRip 1920x1080 x264 FLAC).mkv");
    assert_eq!(parsed.title.as_deref(), Some("Luminous Witches"));
    assert_eq!(parsed.episode, Some(EpisodeNumber::new(1)));
}

#[test]
fn season_words_and_half_episodes_parse() {
    let parsed = parse_name(
        "Tensei Shitara Slime Datta Ken 3rd Season Kanwa - Diablo Nikki - 00 (48.5) [WEB-DL CR 1080p AVC DDP].mkv",
    );
    assert_eq!(parsed.season, Some(3));
    assert_eq!(
        parsed.episode.map(|episode| episode.to_string()).as_deref(),
        Some("48.5")
    );
    let episode = parsed.episode.expect("episode");
    assert_eq!(episode.whole, 48);
    assert!(episode.is_fractional());
}

#[test]
fn a_double_episode_takes_the_first_number() {
    let parsed = parse_name("The_Mentalist_S03E23E24_x265_720p_WEB-DL_30NAMA.mkv");
    assert_eq!(parsed.title.as_deref(), Some("The Mentalist"));
    assert_eq!(parsed.season, Some(3));
    assert_eq!(parsed.episode, Some(EpisodeNumber::new(23)));
    assert_eq!(parsed.kind, Some(KindHint::Episode));
}

#[test]
fn anitomy_reads_roman_season_words() {
    let parsed = parse_name("Show Season III - 01.mkv");
    assert_eq!(parsed.season, Some(3));
    assert_eq!(parsed.episode, Some(EpisodeNumber::new(1)));
}

#[test]
fn episode_titles_are_kept() {
    let parsed = parse_name("Westworld.s03e01. Смилуйся, Господи.mkv");
    assert_eq!(parsed.title.as_deref(), Some("Westworld"));
    assert_eq!(parsed.episode_title.as_deref(), Some("Смилуйся, Господи"));
}

#[test]
fn a_special_keeps_its_type() {
    let parsed = parse_name("Shingeki no Kyojin - Final SP1 [BDRip 1080p AVC FLAC].mkv");
    assert_eq!(parsed.media_type.as_deref(), Some("SP"));
    assert_eq!(parsed.episode, Some(EpisodeNumber::new(1)));
    assert_eq!(parsed.kind, Some(KindHint::Episode));
}

#[test]
fn creditless_openings_and_endings_are_extras() {
    let opening =
        parse_name("[Leopard-Raws] Love Live! 2nd Season OP (BS11 1280x720 x264 AAC).mp4");
    assert_eq!(opening.kind, Some(KindHint::Extra));
    assert_eq!(opening.season, Some(2));

    let ending =
        parse_name("[Leopard-Raws] Love Live! 2nd Season ED2 (BS11 1280x720 x264 AAC).mp4");
    assert_eq!(ending.kind, Some(KindHint::Extra));
}

#[test]
fn names_parse_together_with_folder_context() {
    let parsed = parse_names(&[
        "Frieren (01-12) [Batch]/Frieren - 05 [1080p].mkv",
        "Frieren (01-12) [Batch]/Frieren - 06 [1080p].mkv",
    ]);
    assert_eq!(parsed[0].title.as_deref(), Some("Frieren"));
    assert_eq!(parsed[0].episode, Some(EpisodeNumber::new(5)));
    assert_eq!(parsed[1].episode, Some(EpisodeNumber::new(6)));
}

#[test]
fn full_width_names_are_composed_before_parsing() {
    let parsed = parse_name("Ｃｉｔｙ ｔｈｅ Ａｎｉｍａｔｉｏｎ - 01.mkv");
    assert_eq!(parsed.title.as_deref(), Some("City the Animation"));
    assert_eq!(parsed.episode, Some(EpisodeNumber::new(1)));
}

#[test]
fn episode_numbers_parse_and_print() {
    let cases = [
        ("01", "1", 1, 0),
        ("48.5", "48.5", 48, 50),
        ("12.25", "12.25", 12, 25),
        ("7.0", "7", 7, 0),
    ];
    for (text, display, whole, hundredths) in cases {
        let number: EpisodeNumber = text.parse().expect(text);
        assert_eq!(number.whole, whole, "{text}");
        assert_eq!(number.hundredths, hundredths, "{text}");
        assert_eq!(number.to_string(), display, "{text}");
    }
    assert!("v2".parse::<EpisodeNumber>().is_err());
}
