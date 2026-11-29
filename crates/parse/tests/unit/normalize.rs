//! Normalisation: NFKC, brackets, transliteration and the scoring key.

use bakalibrary_parse::{normalize, split_base, strip_brackets};

#[test]
fn nfkc_folds_full_width_and_ligatures() {
    assert_eq!(normalize("Ｋａｇｕｙａ－ｓａｍａ"), "kaguya sama");
    assert_eq!(normalize("Pokémon"), "pokemon");
    assert_eq!(normalize("Æon Flux"), "aeon flux");
}

#[test]
fn brackets_and_group_tags_are_dropped() {
    assert_eq!(
        strip_brackets("[VCB-Studio] Kaguya-sama wa Kokurasetai! [BDRip 1080p]"),
        "Kaguya-sama wa Kokurasetai!"
    );
    assert_eq!(
        strip_brackets("[Ohys-Raws] Gochuumon wa Usagi Desuka 2 [TV-2] [HDTVRip] [720p]"),
        "Gochuumon wa Usagi Desuka 2"
    );
    assert_eq!(
        normalize("[VCB-Studio] Kaguya-sama wa Kokurasetai! [BDRip 1080p]"),
        "kaguya sama wa kokurasetai"
    );
}

#[test]
fn cyrillic_titles_transliterate() {
    assert_eq!(normalize("Мир Дикого Запада"), "mir dikogo zapada");
    assert_eq!(normalize("Девушка в маске"), "devushka v maske");
    assert_eq!(normalize("3 сезон"), "3 sezon");
}

#[test]
fn punctuation_becomes_a_word_break() {
    assert_eq!(
        normalize("Re:Zero kara Hajimeru Isekai Seikatsu"),
        "re zero kara hajimeru isekai seikatsu"
    );
    assert_eq!(normalize("K-On!"), "k on");
    assert_eq!(normalize("  "), "");
}

#[test]
fn titles_split_at_their_first_dash() {
    assert_eq!(
        split_base("Kaguya-sama wa Kokurasetai - Ultra Romantic"),
        Some("Kaguya-sama wa Kokurasetai")
    );
    assert_eq!(
        split_base("Gekijouban Danmachi - Orion no Ya"),
        Some("Gekijouban Danmachi")
    );
    assert_eq!(split_base("Steins;Gate"), None);
    assert_eq!(split_base(" - "), None);
}

#[test]
fn a_bracketed_subtitle_is_kept_by_the_matching_form() {
    assert_eq!(
        bakalibrary_parse::normalize_keeping_brackets("28 Weeks Later (Squaddies Story)"),
        "28 weeks later squaddies story"
    );
    assert_eq!(
        bakalibrary_parse::normalize("28 Weeks Later (Squaddies Story)"),
        "28 weeks later"
    );
}
