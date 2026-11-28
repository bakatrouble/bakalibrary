//! Season hints and suffix stripping.

use bakalibrary_parse::season::{hint, roman_suffix, strip_suffix};
use bakalibrary_parse::{SeasonSource, TitleSource};

#[test]
fn anitomy_style_seasons_are_recognised() {
    let cases = [
        ("Kaguya-sama S2", 2),
        ("Kaguya-sama S02", 2),
        ("[S01_E01] Show", 1),
        ("Love Live! 2nd Season", 2),
        ("Love Live! 3rd Season", 3),
        ("Season 1", 1),
        ("Show Season 2", 2),
    ];
    for (text, season) in cases {
        let hint = hint(text).expect(text);
        assert_eq!(hint.season, season, "{text}");
        assert_eq!(hint.source, SeasonSource::Words, "{text}");
    }
}

#[test]
fn the_sample_spellings_are_recognised() {
    let cases = [
        (
            "[Ohys-Raws] Gochuumon wa Usagi Desuka 2 [TV-2] [HDTVRip] [720p]",
            2,
        ),
        ("Gochuumon wa Usagi Desuka 2 TV-2", 2),
        ("Мир Дикого Запада. 3 сезон. 2020. BDRip. 1080p", 3),
        ("3 сезон", 3),
        ("Show. 2 сезон", 2),
        ("Re Zero III", 3),
        ("Kaguya-sama wa Kokurasetai IV", 4),
    ];
    for (text, season) in cases {
        assert_eq!(hint(text).map(|hint| hint.season), Some(season), "{text}");
    }
}

#[test]
fn a_bare_roman_numeral_is_marked_as_such() {
    let hint = hint("Re Zero III").expect("season 3");
    assert_eq!(hint.source, SeasonSource::Roman);
    assert_eq!(roman_suffix("Re Zero III"), Some(3));
    assert_eq!(roman_suffix("Final Fantasy III"), Some(3));
    assert_eq!(roman_suffix("Rocky IV"), Some(4));
    assert_eq!(roman_suffix("MIX"), None);
    assert_eq!(roman_suffix("Shingeki no Kyojin The Final Season"), None);
}

#[test]
fn a_season_word_is_not_a_roman_numeral() {
    assert_eq!(hint("Shingeki no Kyojin The Final Season"), None);
    assert_eq!(hint("Kaguya-sama wa Kokurasetai - Ultra Romantic"), None);
}

#[test]
fn season_suffixes_are_removed() {
    let cases = [
        ("Re Zero III", 3, "Re Zero"),
        (
            "Re Zero kara Hajimeru Isekai Seikatsu III",
            3,
            "Re Zero kara Hajimeru Isekai Seikatsu",
        ),
        (
            "Gochuumon wa Usagi Desuka 2",
            2,
            "Gochuumon wa Usagi Desuka",
        ),
        ("Kaguya-sama S2", 2, "Kaguya-sama"),
        ("Love Live! 2nd Season", 2, "Love Live!"),
        ("Мир Дикого Запада. 3 сезон.", 3, "Мир Дикого Запада"),
        ("Show Season 2", 2, "Show"),
        ("Show [TV-2]", 2, "Show"),
    ];
    for (text, season, expected) in cases {
        assert_eq!(
            strip_suffix(text, season).as_deref(),
            Some(expected),
            "{text}"
        );
    }
}

#[test]
fn a_title_without_a_season_suffix_stays_whole() {
    assert_eq!(strip_suffix("Love Live!", 2), None);
    assert_eq!(strip_suffix("Kaguya-sama wa Kokurasetai", 2), None);
    assert_eq!(strip_suffix("III", 3), None);
}

#[test]
fn folder_titles_keep_their_source() {
    // The enum is part of the public data, so the wire names matter.
    let source = TitleSource::FolderWithoutSeason;
    assert_eq!(
        serde_json::to_string(&source).expect("serialise"),
        "\"folder_without_season\""
    );
}
