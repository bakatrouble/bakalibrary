//! Title choices: display, alternative and the extra tag (PLAN decision 5).

use bakalibrary_layout::nfo::{Info, UniqueIds};
use bakalibrary_layout::titles::{
    AnimeAltTitle, AnimeTitle, Naming, Titles, TmdbTitle, sort_title,
};

fn naming(anime_title: AnimeTitle, alt: AnimeAltTitle, tmdb: TmdbTitle) -> Naming {
    Naming {
        anime_title,
        anime_alt_title: alt,
        tmdb_title: tmdb,
    }
}

#[test]
fn anime_romaji_display_keeps_english_as_the_alternative() {
    let titles = Titles::anime(
        naming(
            AnimeTitle::Romaji,
            AnimeAltTitle::English,
            TmdbTitle::Original,
        ),
        "Shingeki no Kyojin",
        "Attack on Titan",
        "進撃の巨人",
    );
    assert_eq!(titles.title, "Shingeki no Kyojin");
    assert_eq!(titles.original.as_deref(), Some("Attack on Titan"));
    assert_eq!(titles.tags, ["進撃の巨人"]);
    assert_eq!(titles.sort(), "Shingeki no Kyojin");
}

#[test]
fn anime_native_alternative_leaves_english_as_the_tag() {
    let titles = Titles::anime(
        naming(
            AnimeTitle::Romaji,
            AnimeAltTitle::Native,
            TmdbTitle::Original,
        ),
        "Shingeki no Kyojin",
        "Attack on Titan",
        "進撃の巨人",
    );
    assert_eq!(titles.original.as_deref(), Some("進撃の巨人"));
    assert_eq!(titles.tags, ["Attack on Titan"]);
}

#[test]
fn a_missing_chosen_title_falls_back_to_romaji() {
    let titles = Titles::anime(
        naming(
            AnimeTitle::English,
            AnimeAltTitle::English,
            TmdbTitle::Original,
        ),
        "Shingeki no Kyojin",
        "",
        "進撃の巨人",
    );
    assert_eq!(titles.title, "Shingeki no Kyojin");
    // The alternative is the same title, so it is left out.
    assert_eq!(titles.original, None);
    assert_eq!(titles.tags, ["進撃の巨人"]);
}

#[test]
fn an_alternative_equal_to_the_display_title_is_left_out() {
    let titles = Titles::anime(
        naming(
            AnimeTitle::Romaji,
            AnimeAltTitle::English,
            TmdbTitle::Original,
        ),
        "Tremors",
        "Tremors",
        "",
    );
    assert_eq!(titles.original, None);
    assert!(titles.tags.is_empty());
}

#[test]
fn tmdb_original_display_puts_the_localised_title_in_originaltitle() {
    let titles = Titles::tmdb(
        naming(
            AnimeTitle::Romaji,
            AnimeAltTitle::English,
            TmdbTitle::Original,
        ),
        "Мир Дикого Запада",
        "Westworld",
    );
    assert_eq!(titles.title, "Westworld");
    assert_eq!(titles.original.as_deref(), Some("Мир Дикого Запада"));
    assert!(titles.tags.is_empty());
}

#[test]
fn tmdb_english_display_puts_the_original_title_in_originaltitle() {
    let titles = Titles::tmdb(
        naming(
            AnimeTitle::Romaji,
            AnimeAltTitle::English,
            TmdbTitle::English,
        ),
        "Мир Дикого Запада",
        "Westworld",
    );
    assert_eq!(titles.title, "Мир Дикого Запада");
    assert_eq!(titles.original.as_deref(), Some("Westworld"));
}

#[test]
fn tmdb_titles_that_match_have_no_alternative() {
    let titles = Titles::tmdb(
        naming(
            AnimeTitle::Romaji,
            AnimeAltTitle::English,
            TmdbTitle::English,
        ),
        "Tremors",
        "Tremors",
    );
    assert_eq!(titles.title, "Tremors");
    assert_eq!(titles.original, None);
}

#[test]
fn a_sort_title_drops_the_leading_article() {
    let titles = Titles::tmdb(
        naming(
            AnimeTitle::Romaji,
            AnimeAltTitle::English,
            TmdbTitle::Original,
        ),
        "The Mentalist",
        "The Mentalist",
    );
    assert_eq!(titles.sort(), "Mentalist");
}

#[test]
fn a_non_ascii_title_is_not_sliced_mid_character() {
    // Any UTF-8 character wider than one byte can straddle the byte index an
    // ASCII article ends at; `sort_title` must not panic on these.
    for title in ["進撃の巨人", "미생", "Мир", "Amélie", "神風", "원피스"] {
        assert_eq!(sort_title(title), title, "{title}");
    }
    // A native title that nevertheless starts with an ASCII article still
    // sorts under the rest of the name.
    assert_eq!(sort_title("A 進撃"), "進撃");
}

#[test]
fn a_movie_nfo_is_written_for_a_native_or_wide_title() {
    let titles = Titles::tmdb(
        naming(
            AnimeTitle::Romaji,
            AnimeAltTitle::English,
            TmdbTitle::Original,
        ),
        "Misaeng",
        "미생",
    );
    assert_eq!(titles.sort(), "미생");
    let info = Info {
        titles,
        ..Info::default()
    };
    let xml = bakalibrary_layout::nfo::movie(&info, &UniqueIds::default()).expect("movie nfo");
    assert!(xml.contains("<sorttitle>미생</sorttitle>"));
}
