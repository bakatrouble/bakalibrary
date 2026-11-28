//! Library, folder and file names (PLAN section 5.6).

use bakalibrary_layout::FolderTag;
use bakalibrary_layout::Library;
use bakalibrary_layout::naming::{
    episode_stem, extra_name, item_folder, join, movie_stem, sanitize, season_folder, titled,
};
use bakalibrary_layout::titles::sort_title;
use bakalibrary_schema::EpisodeKey;

#[test]
fn the_four_libraries_have_the_planned_folders() {
    assert_eq!(Library::Anime.folder(), "Anime (bakalibrary)");
    assert_eq!(Library::AnimeMovies.folder(), "Anime Movies");
    assert_eq!(Library::Movies.folder(), "Movies");
    assert_eq!(Library::Shows.folder(), "Shows");
}

#[test]
fn an_item_folder_carries_the_year_and_the_provider_tag() {
    assert_eq!(
        item_folder(
            "Kaguya-sama Love Is War",
            Some(2019),
            FolderTag::Tmdb(125_197)
        ),
        "Kaguya-sama Love Is War (2019) [tmdbid-125197]"
    );
    assert_eq!(
        item_folder("Blame!", Some(2017), FolderTag::AniList(21_805)),
        "Blame! (2017) [anilistid-21805]"
    );
    assert_eq!(
        item_folder("Unknown Year", None, FolderTag::Tmdb(1)),
        "Unknown Year [tmdbid-1]"
    );
}

#[test]
fn an_episode_stem_is_the_show_and_the_key() {
    assert_eq!(
        episode_stem("Kaguya-sama Love Is War", EpisodeKey::new(2, 1)),
        "Kaguya-sama Love Is War S02E01"
    );
    assert_eq!(episode_stem("Show", EpisodeKey::special(3)), "Show S00E03");
}

#[test]
fn a_film_stem_keeps_its_year() {
    assert_eq!(movie_stem("Tremors", Some(1990)), "Tremors (1990)");
    assert_eq!(movie_stem("Tremors", None), "Tremors");
}

#[test]
fn season_folders_are_zero_padded() {
    assert_eq!(season_folder(2), "Season 02");
    assert_eq!(season_folder(0), "Season 00");
    assert_eq!(season_folder(12), "Season 12");
}

#[test]
fn illegal_characters_do_not_reach_the_file_system() {
    assert_eq!(
        sanitize("Kaguya-sama: Love Is War?"),
        "Kaguya-sama Love Is War"
    );
    assert_eq!(sanitize("A/B"), "A B");
    assert_eq!(sanitize("  spaced   out  "), "spaced out");
    assert_eq!(sanitize("..."), "Unknown");
}

#[test]
fn a_leading_article_is_removed_for_sorting_only() {
    assert_eq!(sort_title("The Mentalist"), "Mentalist");
    assert_eq!(sort_title("A Silent Voice"), "Silent Voice");
    assert_eq!(sort_title("Anohana"), "Anohana");
    assert_eq!(sort_title("Westworld"), "Westworld");
}

#[test]
fn a_year_is_parenthesised_once() {
    assert_eq!(titled("Hannibal", Some(2013)), "Hannibal (2013)");
    assert_eq!(titled("Hannibal", None), "Hannibal");
}

#[test]
fn a_join_keeps_one_separator() {
    assert_eq!(join("Shows", "Hannibal"), "Shows/Hannibal");
    assert_eq!(join("Shows/", "Hannibal"), "Shows/Hannibal");
}

#[test]
fn an_extra_keeps_its_own_name() {
    assert_eq!(
        extra_name("NC OP - Show [Group]", "MKV"),
        "NC OP - Show [Group].mkv"
    );
}
