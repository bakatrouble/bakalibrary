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

#[test]
fn the_source_and_resolution_tokens_are_kept() {
    let parsed = parse_name("Snatch.2000.1080p.BDRip.x264.DD.DTS.mkv");
    assert_eq!(parsed.source.as_deref(), Some("BDRip"));
    assert_eq!(parsed.resolution.as_deref(), Some("1080p"));

    let interlaced = parse_name("Show - 01 [HDTV 1920x1080].mkv");
    assert_eq!(interlaced.source.as_deref(), Some("HDTV"));
    assert_eq!(interlaced.resolution.as_deref(), Some("1920x1080"));

    let bare = parse_name("Show - 01 [Ma10p_1080p].mkv");
    assert_eq!(bare.source, None);
    assert_eq!(bare.resolution.as_deref(), Some("1080p"));
}

#[test]
fn a_streaming_service_tag_does_not_hide_the_rip_format() {
    // anitomy reports the service tag and the rip format as two separate
    // Source elements, in whichever order the name has them; the format
    // token is the one duplicate ranking groups by.
    let service_first = parse_name("Baby.Reindeer.S01E01.1080p.NF.WEB-DL.H.264.mkv");
    assert_eq!(service_first.source.as_deref(), Some("WEB-DL"));

    let format_first = parse_name("Show.S01E01.WEB-DL.AMZN.1080p.mkv");
    assert_eq!(format_first.source.as_deref(), Some("WEB-DL"));

    // With no rip-format token at all, the service tag still stands.
    let service_only = parse_name("Demon.Slayer.S01E01.CR-ToonsHub.mkv");
    assert_eq!(service_only.source.as_deref(), Some("CR"));
}

#[test]
fn a_rip_credit_and_dotted_words_leave_a_clean_title() {
    let parsed = bakalibrary_parse::parse_name("Avatar.The Way of Water.Rip by SeRoGa00.mkv");
    assert_eq!(parsed.title.as_deref(), Some("Avatar The Way of Water"));
    assert_eq!(parsed.kind, Some(bakalibrary_parse::KindHint::Movie));
}

#[test]
fn a_gekijouban_prefix_is_removed_and_marks_a_movie() {
    let parsed = bakalibrary_parse::parse_name("Gekijouban Youjo Senki [BDRip] [1080p]");
    assert_eq!(parsed.title.as_deref(), Some("Youjo Senki"));
    assert_eq!(parsed.kind, Some(bakalibrary_parse::KindHint::Movie));
}

#[test]
fn a_movie_marker_at_either_end_is_removed_and_marks_a_movie() {
    let bracketed = bakalibrary_parse::parse_name("Blame! (Movie) [BDRip 1920x804 x264 FLAC]");
    assert_eq!(bracketed.title.as_deref(), Some("Blame!"));
    let trailing = bakalibrary_parse::parse_name("Gotoubun no Hanayome Movie.mkv");
    assert_eq!(trailing.title.as_deref(), Some("Gotoubun no Hanayome"));
    assert_eq!(trailing.kind, Some(bakalibrary_parse::KindHint::Movie));
}

#[test]
fn a_special_numbered_zero_is_an_extra_with_no_episode() {
    let special = parse_name(
        "Tensei Shitara Slime Datta Ken 3rd Season Kanwa - Diablo Nikki - 00 (48.5) [WEB-DL CR 1080p AVC DDP].mkv",
    );
    assert_eq!(special.episode, None);
    assert_eq!(special.kind, Some(KindHint::Extra));
    assert_eq!(special.season, Some(3));

    let episode =
        parse_name("Tensei Shitara Slime Datta Ken 3rd Season - 05 [WEB-DL CR 1080p].mkv");
    assert_eq!(episode.episode, Some(EpisodeNumber::new(5)));
    assert_eq!(episode.kind, Some(KindHint::Episode));
}

#[test]
fn a_film_with_a_dotted_version_number_is_a_movie_not_an_episode() {
    let parsed = parse_name(
        "Evangelion.3.0+1.01.Thrice.Upon.a.Time.2021.1080p.AMZN.WEB-DL.DD+.5.1.H.264-RMB.mkv",
    );
    assert_eq!(parsed.kind, Some(KindHint::Movie), "{parsed:?}");
}
