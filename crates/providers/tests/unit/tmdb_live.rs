//! Live TMDB calls, run by hand when the fixtures need refreshing:
//! `BAKALIBRARY__TMDB_TOKEN=... cargo nextest run -p bakalibrary-providers
//! --run-ignored only tmdb_live`.
//!
//! Nothing here runs in the normal suite: there is no token in CI, and the
//! fixtures are written from TMDB's documented responses.

use time::Month;

use crate::support::{tmdb_settings, tmdb_with};

/// The real API; the harness normally points at a fixture server.
const ENDPOINT: &str = "https://api.themoviedb.org/3";

fn token() -> String {
    std::env::var("BAKALIBRARY__TMDB_TOKEN")
        .expect("BAKALIBRARY__TMDB_TOKEN must hold a v3 API key or a v4 read token")
}

#[tokio::test]
#[ignore = "live TMDB call; needs BAKALIBRARY__TMDB_TOKEN"]
async fn live_movie_search_and_details() {
    let server = wiremock::MockServer::start().await;
    let harness = tmdb_with(&server, &token(), "en-US", tmdb_settings()).await;
    let client = harness.client.with_base_url(ENDPOINT);

    let hits = client
        .search_movies("Tremors", Some(1990))
        .await
        .expect("live search");
    let hit = hits
        .iter()
        .find(|hit| {
            hit.release_date
                .is_some_and(|date| date.year() == 1990 && date.month() == Month::January)
        })
        .expect("Tremors (1990) in the results");

    let movie = client
        .movie(hit.id)
        .await
        .expect("live movie")
        .expect("the movie exists");
    assert_eq!(movie.title, "Tremors");
    assert!(
        movie.images.poster().is_some(),
        "TMDB still serves a poster"
    );
}

#[tokio::test]
#[ignore = "live TMDB call; needs BAKALIBRARY__TMDB_TOKEN"]
async fn live_show_details_and_season() {
    let server = wiremock::MockServer::start().await;
    let harness = tmdb_with(&server, &token(), "en-US", tmdb_settings()).await;
    let client = harness.client.with_base_url(ENDPOINT);

    let hits = client
        .search_tv("Hannibal", Some(2013))
        .await
        .expect("live search");
    let hit = hits.first().expect("Hannibal in the results");

    let show = client
        .tv(hit.id)
        .await
        .expect("live show")
        .expect("the show exists");
    assert!(show.number_of_seasons >= 3);
    assert!(show.imdb_id.is_some() || show.tvdb_id.is_some());

    let season = client
        .season(show.id, 3)
        .await
        .expect("live season")
        .expect("season 3 exists");
    assert!(!season.episodes.is_empty());
}
