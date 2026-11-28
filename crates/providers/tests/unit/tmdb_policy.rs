//! The refresh window a payload asks for, and how artwork is chosen.
//!
//! These are pure decisions, so they are checked without a server: one day
//! while an entry airs, a fortnight once it has finished.

use bakalibrary_providers::meta::{AIRING_REFRESH, FINISHED_REFRESH};
use bakalibrary_providers::tmdb::{
    Artwork, CachedPayload, EpisodePayload, Images, MoviePayload, SeasonPayload, ShowPayload,
};
use time::{Date, OffsetDateTime};

fn today() -> Date {
    OffsetDateTime::now_utc().date()
}

fn days_from_today(days: i64) -> Date {
    today()
        .checked_add(time::Duration::days(days))
        .expect("a representable date")
}

fn artwork(path: &str, language: Option<&str>, vote_count: u32) -> Artwork {
    Artwork {
        path: path.to_owned(),
        url: format!("https://image.tmdb.org/t/p/w185{path}"),
        language: language.map(str::to_owned),
        width: 1000,
        height: 1500,
        vote_average: 5.0,
        vote_count,
    }
}

fn movie(release_date: Option<Date>) -> MoviePayload {
    MoviePayload {
        id: 1,
        title: "Film".to_owned(),
        original_title: "Film".to_owned(),
        overview: String::new(),
        tagline: String::new(),
        release_date,
        status: "Released".to_owned(),
        runtime: Some(90),
        original_language: Some("en".to_owned()),
        vote_average: 7.0,
        vote_count: 10,
        genres: Vec::new(),
        imdb_id: None,
        website: String::new(),
        images: Images::default(),
    }
}

fn show(in_production: bool, last_air_date: Option<Date>) -> ShowPayload {
    ShowPayload {
        id: 2,
        name: "Show".to_owned(),
        original_name: "Show".to_owned(),
        overview: String::new(),
        tagline: String::new(),
        first_air_date: Some(days_from_today(-400)),
        last_air_date,
        status: "Ended".to_owned(),
        in_production,
        number_of_seasons: 1,
        number_of_episodes: 1,
        original_language: Some("en".to_owned()),
        vote_average: 7.0,
        vote_count: 10,
        genres: Vec::new(),
        imdb_id: None,
        tvdb_id: None,
        website: String::new(),
        seasons: Vec::new(),
        images: Images::default(),
    }
}

fn episode(air_date: Option<Date>) -> EpisodePayload {
    EpisodePayload {
        id: 3,
        name: "Episode".to_owned(),
        overview: String::new(),
        episode_number: 1,
        season_number: 1,
        runtime: Some(45),
        still: None,
        air_date,
        vote_average: 7.0,
        vote_count: 10,
    }
}

fn season(air_date: Option<Date>, episodes: Vec<EpisodePayload>) -> SeasonPayload {
    SeasonPayload {
        id: 4,
        season_number: 1,
        name: "Season 1".to_owned(),
        overview: String::new(),
        air_date,
        images: Images::default(),
        episodes,
    }
}

#[test]
fn a_released_movie_keeps_for_a_fortnight_and_an_upcoming_one_for_a_day() {
    let now = OffsetDateTime::now_utc();
    assert_eq!(
        movie(Some(days_from_today(-30))).refresh_after(now),
        now + FINISHED_REFRESH
    );
    assert_eq!(
        movie(Some(days_from_today(30))).refresh_after(now),
        now + AIRING_REFRESH
    );
    assert_eq!(movie(None).refresh_after(now), now + AIRING_REFRESH);
}

#[test]
fn a_show_in_production_refreshes_after_a_day() {
    let now = OffsetDateTime::now_utc();
    assert_eq!(
        show(true, Some(days_from_today(-30))).refresh_after(now),
        now + AIRING_REFRESH
    );
    assert_eq!(
        show(false, Some(days_from_today(-30))).refresh_after(now),
        now + FINISHED_REFRESH
    );
    assert_eq!(
        show(false, Some(days_from_today(30))).refresh_after(now),
        now + AIRING_REFRESH
    );
}

#[test]
fn a_finished_season_keeps_for_a_fortnight() {
    let now = OffsetDateTime::now_utc();
    let finished = season(
        Some(days_from_today(-200)),
        vec![
            episode(Some(days_from_today(-210))),
            episode(Some(days_from_today(-203))),
        ],
    );
    assert_eq!(finished.refresh_after(now), now + FINISHED_REFRESH);
}

#[test]
fn a_season_with_a_future_episode_refreshes_after_a_day() {
    let now = OffsetDateTime::now_utc();
    let airing = season(
        Some(days_from_today(-7)),
        vec![
            episode(Some(days_from_today(-7))),
            episode(Some(days_from_today(7))),
        ],
    );
    assert_eq!(airing.refresh_after(now), now + AIRING_REFRESH);
    let unannounced = season(None, Vec::new());
    assert_eq!(unannounced.refresh_after(now), now + AIRING_REFRESH);
}

#[test]
fn an_episode_without_an_air_date_counts_as_airing() {
    let now = OffsetDateTime::now_utc();
    assert_eq!(episode(None).refresh_after(now), now + AIRING_REFRESH);
    assert_eq!(
        episode(Some(days_from_today(-1))).refresh_after(now),
        now + FINISHED_REFRESH
    );
}

#[test]
fn images_prefer_a_textless_poster_and_backdrop() {
    let images = Images {
        posters: vec![
            artwork("/poster-en.jpg", Some("en"), 400),
            artwork("/poster-textless.jpg", None, 3),
        ],
        backdrops: vec![
            artwork("/backdrop-ru.jpg", Some("ru"), 40),
            artwork("/backdrop-textless.jpg", None, 2),
        ],
    };

    assert_eq!(
        images.poster().map(|poster| poster.path.as_str()),
        Some("/poster-textless.jpg")
    );
    assert_eq!(
        images.backdrop().map(|backdrop| backdrop.path.as_str()),
        Some("/backdrop-textless.jpg")
    );
    assert!(!images.is_empty());
}

#[test]
fn without_a_textless_image_the_best_voted_one_wins() {
    let images = Images {
        posters: vec![
            artwork("/poster-en.jpg", Some("en"), 10),
            artwork("/poster-ru.jpg", Some("ru"), 90),
        ],
        backdrops: Vec::new(),
    };

    assert_eq!(
        images.poster().map(|poster| poster.path.as_str()),
        Some("/poster-ru.jpg")
    );
    assert!(images.backdrop().is_none());
    assert!(Images::default().is_empty());
}
