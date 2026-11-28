//! Provider payloads as NFO metadata and tracker ids.

use bakalibrary_layout::media;
use bakalibrary_layout::nfo::UniqueIds;
use bakalibrary_providers::crosswalk::CrosswalkEntry;
use time::Month;

use crate::support::{anime, crosswalk, date, movie, naming, show};

#[test]
fn an_anilist_entry_fills_the_plot_genres_studios_and_rating() {
    let info = media::anime_info(&anime(), naming());
    assert_eq!(info.titles.title, "Shingeki no Kyojin");
    assert_eq!(info.titles.original.as_deref(), Some("Attack on Titan"));
    assert!(info.plot.as_deref().is_some_and(|plot| plot.contains("titans")));
    assert_eq!(info.genres, ["Action", "Drama", "Fantasy", "Mystery"]);
    assert_eq!(info.studios, ["WIT STUDIO"]);
    assert_eq!(info.year, Some(2013));
    assert_eq!(info.premiered, Some(date(2013, Month::April, 7)));
    assert_eq!(info.status.as_deref(), Some("Finished"));
    assert_eq!(info.rating, Some(8.5));
}

#[test]
fn the_year_alone_becomes_a_premiere_date() {
    let mut entry = anime();
    entry.start_date = None;
    let info = media::anime_info(&entry, naming());
    assert_eq!(info.year, Some(2013));
    assert_eq!(info.premiered, Some(date(2013, Month::January, 1)));
}

#[test]
fn a_show_and_a_film_take_their_first_air_or_release_date() {
    let film = media::movie_info(&movie(), naming());
    assert_eq!(film.year, Some(1990));
    assert_eq!(film.premiered, Some(date(1990, Month::January, 19)));
    assert_eq!(film.rating, Some(6.9));
    assert_eq!(film.genres, ["Horror", "Comedy"]);

    let show = media::show_info(&show(), naming());
    assert_eq!(show.year, Some(2013));
    assert_eq!(show.status.as_deref(), Some("Ended"));
    assert_eq!(show.rating, Some(8.5));
}

#[test]
fn an_anilist_film_prefers_the_crosswalks_tmdb_movie_id() {
    let mut entry = anime();
    entry.format = Some(bakalibrary_providers::anilist::MediaFormat::Movie);
    let entry_crosswalk = CrosswalkEntry {
        tmdb_tv: Some(1),
        tmdb_movies: vec![9362],
        ..crosswalk()
    };
    let ids = media::anime_ids(&entry, Some(&entry_crosswalk));
    assert_eq!(ids.tmdb, Some(9362));
    assert_eq!(ids.anilist, Some(16_498));
    assert_eq!(ids.mal, Some(16_498));
    assert_eq!(ids.tvdb, Some(267_440));
    assert_eq!(ids.anidb, Some(9541));
    assert_eq!(ids.imdb.as_deref(), Some("tt2560140"));
}

#[test]
fn an_episodic_entry_prefers_the_crosswalks_tmdb_show_id() {
    let ids = media::anime_ids(&anime(), Some(&crosswalk()));
    assert_eq!(ids.tmdb, Some(1429));
}

#[test]
fn a_film_without_a_crosswalk_still_carries_its_anilist_id() {
    let ids: UniqueIds = media::anime_ids(&anime(), None);
    assert_eq!(ids.anilist, Some(16_498));
    assert_eq!(ids.tmdb, None);
}
