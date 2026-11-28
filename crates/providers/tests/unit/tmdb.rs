//! The TMDB client against the documented-shape fixtures: search, the detail
//! calls and their artwork.
//!
//! The fixtures were written from TMDB's documented v3 responses; see
//! `tests/fixtures/tmdb/README.md`. The ignored live tests in `tmdb_live.rs`
//! check them against the real endpoint.

use bakalibrary_providers::http::Provider;
use bakalibrary_providers::tmdb::{Language, TmdbError, primary_language, search_language};
use time::Date;
use time::Month;
use wiremock::matchers::{method, path, query_param};
use wiremock::{Mock, MockServer, ResponseTemplate};

use crate::support::{TMDB_KEY, factory, tmdb, tmdb_settings, tmdb_with};

const SEARCH_TREMORS: &str = include_str!("../fixtures/tmdb/search-movie-tremors.json");
const SEARCH_HANNIBAL: &str = include_str!("../fixtures/tmdb/search-tv-hannibal.json");
const MOVIE_9362: &str = include_str!("../fixtures/tmdb/movie-9362.json");
const MOVIE_9362_IMAGES: &str = include_str!("../fixtures/tmdb/movie-9362-images.json");
const TV_40008: &str = include_str!("../fixtures/tmdb/tv-40008.json");
const TV_40008_IMAGES: &str = include_str!("../fixtures/tmdb/tv-40008-images.json");
const TV_40008_EXTERNAL_IDS: &str = include_str!("../fixtures/tmdb/tv-40008-external-ids.json");
const SEASON_3: &str = include_str!("../fixtures/tmdb/tv-40008-season-3.json");
const SEASON_3_IMAGES: &str = include_str!("../fixtures/tmdb/tv-40008-season-3-images.json");
const EPISODE_1: &str = include_str!("../fixtures/tmdb/tv-40008-season-3-episode-1.json");
const EPISODE_1_IMAGES: &str =
    include_str!("../fixtures/tmdb/tv-40008-season-3-episode-1-images.json");

fn respond(body: &str) -> ResponseTemplate {
    ResponseTemplate::new(200).set_body_raw(body.to_owned(), "application/json")
}

/// Serve one fixture on one exact path; the request must arrive exactly once.
async fn serve(server: &MockServer, route: &str, body: &str) {
    Mock::given(method("GET"))
        .and(path(route))
        .respond_with(respond(body))
        .expect(1)
        .mount(server)
        .await;
}

fn date(year: i32, month: Month, day: u8) -> Date {
    Date::from_calendar_date(year, month, day).expect("valid date")
}

#[tokio::test]
async fn search_movies_sends_the_title_year_and_language() {
    let server = MockServer::start().await;
    Mock::given(method("GET"))
        .and(path("/search/movie"))
        .and(query_param("query", "Tremors"))
        .and(query_param("year", "1990"))
        .and(query_param("language", "en"))
        .and(query_param("api_key", TMDB_KEY))
        .respond_with(respond(SEARCH_TREMORS))
        .expect(1)
        .mount(&server)
        .await;
    let harness = tmdb(&server).await;

    let hits = harness
        .client
        .search_movies("Tremors", Some(1990))
        .await
        .expect("search");

    assert_eq!(hits.len(), 2);
    let first = &hits[0];
    assert_eq!(first.id, 9362);
    assert_eq!(first.name, "Tremors");
    assert_eq!(first.original_name, "Tremors");
    assert_eq!(first.release_date, Some(date(1990, Month::January, 19)));
    assert_eq!(first.vote_count, 2103);
}

#[tokio::test]
async fn a_cyrillic_title_is_searched_in_russian() {
    let server = MockServer::start().await;
    Mock::given(method("GET"))
        .and(path("/search/movie"))
        .and(query_param("query", "Дрожь земли"))
        .and(query_param("language", "ru"))
        .respond_with(respond(SEARCH_TREMORS))
        .expect(1)
        .mount(&server)
        .await;
    let harness = tmdb(&server).await;

    let hits = harness
        .client
        .search_movies("Дрожь земли", None)
        .await
        .expect("search");

    assert_eq!(hits.len(), 2, "the fixture answers the Russian query too");
    let requests = server.received_requests().await.expect("requests");
    assert!(
        !requests[0].url.query_pairs().any(|(key, _)| key == "year"),
        "a search without a year must not send one"
    );
}

#[tokio::test]
async fn search_tv_sends_the_first_air_year() {
    let server = MockServer::start().await;
    Mock::given(method("GET"))
        .and(path("/search/tv"))
        .and(query_param("query", "Hannibal"))
        .and(query_param("year", "2013"))
        .and(query_param("language", "en"))
        .respond_with(respond(SEARCH_HANNIBAL))
        .expect(1)
        .mount(&server)
        .await;
    let harness = tmdb(&server).await;

    let hits = harness
        .client
        .search_tv("Hannibal", Some(2013))
        .await
        .expect("search");

    assert_eq!(hits.len(), 1);
    assert_eq!(hits[0].id, 40_008);
    assert_eq!(hits[0].name, "Hannibal");
    assert_eq!(hits[0].release_date, Some(date(2013, Month::April, 4)));
    assert_eq!(hits[0].origin_country, ["US"]);
}

#[tokio::test]
async fn movie_details_carry_the_plot_genres_and_textless_artwork() {
    let server = MockServer::start().await;
    serve(&server, "/movie/9362", MOVIE_9362).await;
    serve(&server, "/movie/9362/images", MOVIE_9362_IMAGES).await;
    let harness = tmdb(&server).await;

    let movie = harness
        .client
        .movie(9362)
        .await
        .expect("movie")
        .expect("the movie exists");

    assert_eq!(movie.id, 9362);
    assert_eq!(movie.title, "Tremors");
    assert_eq!(movie.original_title, "Tremors");
    assert_eq!(movie.release_date, Some(date(1990, Month::January, 19)));
    assert_eq!(movie.runtime, Some(96));
    assert_eq!(movie.status, "Released");
    assert_eq!(movie.imdb_id.as_deref(), Some("tt0100814"));
    assert_eq!(movie.genres, ["Horror", "Comedy", "Science Fiction"]);
    assert_eq!(movie.original_language.as_deref(), Some("en"));

    let poster = movie.images.poster().expect("a poster");
    assert_eq!(
        poster.path, "/tremorsPosterTextless.jpg",
        "the textless poster wins over the one with fewer votes"
    );
    assert_eq!(
        poster.url,
        "https://image.tmdb.org/t/p/w185/tremorsPosterTextless.jpg"
    );
    let backdrop = movie.images.backdrop().expect("a backdrop");
    assert_eq!(
        backdrop.url,
        "https://image.tmdb.org/t/p/original/tremorsBackdrop.jpg"
    );
}

#[tokio::test]
async fn show_details_carry_external_ids_and_season_summaries() {
    let server = MockServer::start().await;
    serve(&server, "/tv/40008", TV_40008).await;
    serve(&server, "/tv/40008/images", TV_40008_IMAGES).await;
    serve(&server, "/tv/40008/external_ids", TV_40008_EXTERNAL_IDS).await;
    let harness = tmdb(&server).await;

    let show = harness
        .client
        .tv(40_008)
        .await
        .expect("show")
        .expect("the show exists");

    assert_eq!(show.name, "Hannibal");
    assert_eq!(show.first_air_date, Some(date(2013, Month::April, 4)));
    assert_eq!(show.last_air_date, Some(date(2015, Month::August, 29)));
    assert_eq!(show.status, "Ended");
    assert!(!show.in_production);
    assert_eq!(show.number_of_seasons, 3);
    assert_eq!(show.number_of_episodes, 39);
    assert_eq!(show.imdb_id.as_deref(), Some("tt2243973"));
    assert_eq!(show.tvdb_id, Some(259_063));

    assert_eq!(show.seasons.len(), 3);
    let third = &show.seasons[2];
    assert_eq!(third.season_number, 3);
    assert_eq!(third.name, "Season 3");
    assert_eq!(third.episode_count, 13);
    let season_poster = third.poster.as_ref().expect("a season poster");
    assert_eq!(
        season_poster.url,
        "https://image.tmdb.org/t/p/w185/hannibalSeason3.jpg"
    );

    assert_eq!(
        show.images.poster().expect("a poster").path,
        "/hannibalPosterTextless.jpg"
    );
}

#[tokio::test]
async fn season_details_carry_the_episodes_and_the_textless_poster() {
    let server = MockServer::start().await;
    serve(&server, "/tv/40008/season/3", SEASON_3).await;
    serve(&server, "/tv/40008/season/3/images", SEASON_3_IMAGES).await;
    let harness = tmdb(&server).await;

    let season = harness
        .client
        .season(40_008, 3)
        .await
        .expect("season")
        .expect("the season exists");

    assert_eq!(season.season_number, 3);
    assert_eq!(season.air_date, Some(date(2015, Month::June, 4)));
    assert_eq!(season.episodes.len(), 2);
    let first = &season.episodes[0];
    assert_eq!(first.episode_number, 1);
    assert_eq!(first.name, "Antipasto");
    assert_eq!(first.air_date, Some(date(2015, Month::June, 4)));
    assert_eq!(first.runtime, Some(43));
    assert_eq!(
        first.still.as_ref().expect("a still").url,
        "https://image.tmdb.org/t/p/w300/hannibalS03E01.jpg"
    );
    assert_eq!(
        season.images.poster().expect("a poster").path,
        "/hannibalSeason3Textless.jpg"
    );
}

#[tokio::test]
async fn episode_details_carry_the_still_and_air_date() {
    let server = MockServer::start().await;
    serve(&server, "/tv/40008/season/3/episode/1", EPISODE_1).await;
    let harness = tmdb(&server).await;

    let episode = harness
        .client
        .episode(40_008, 3, 1)
        .await
        .expect("episode")
        .expect("the episode exists");

    assert_eq!(episode.id, 1_065_965);
    assert_eq!(episode.name, "Antipasto");
    assert_eq!(episode.season_number, 3);
    assert_eq!(episode.air_date, Some(date(2015, Month::June, 4)));
    assert_eq!(episode.runtime, Some(43));
    assert_eq!(
        episode.still.as_ref().expect("a still").url,
        "https://image.tmdb.org/t/p/w300/hannibalS03E01.jpg"
    );
}

#[tokio::test]
async fn a_v4_read_token_is_sent_as_a_bearer_token() {
    let server = MockServer::start().await;
    let token = "eyJhbGciOiJIUzI1NiJ9.eyJhdWQiOiJiYWthbGlicmFyeSJ9.c2lnbmF0dXJl";
    Mock::given(method("GET"))
        .and(path("/search/movie"))
        .and(wiremock::matchers::header(
            "authorization",
            format!("Bearer {token}"),
        ))
        .respond_with(respond(SEARCH_TREMORS))
        .expect(1)
        .mount(&server)
        .await;
    let harness = tmdb_with(&server, token, "en-US", tmdb_settings()).await;

    harness
        .client
        .search_movies("Tremors", None)
        .await
        .expect("search");

    let requests = server.received_requests().await.expect("requests");
    assert!(
        !requests[0]
            .url
            .query_pairs()
            .any(|(key, _)| key == "api_key"),
        "a v4 token must not travel as a query parameter"
    );
}

#[tokio::test]
async fn a_blank_token_and_an_unknown_language_are_refused() {
    let server = MockServer::start().await;
    let harness = tmdb(&server).await;

    let factory = factory(tmdb_settings());
    let missing = bakalibrary_providers::tmdb::TmdbClient::new(
        &factory,
        " ",
        "en-US",
        harness.store.meta.clone(),
    );
    assert!(matches!(missing, Err(TmdbError::MissingToken)));
    let language = bakalibrary_providers::tmdb::TmdbClient::new(
        &factory,
        TMDB_KEY,
        "xx",
        harness.store.meta.clone(),
    );
    assert!(matches!(
        language,
        Err(TmdbError::UnsupportedLanguage { .. })
    ));
}

#[tokio::test]
async fn the_movie_search_reaches_the_configured_proxy() {
    let proxy = MockServer::start().await;
    Mock::given(method("GET"))
        .respond_with(respond(SEARCH_TREMORS))
        .mount(&proxy)
        .await;
    let mut settings = tmdb_settings();
    settings.proxy = Some(proxy.uri());
    settings.providers.remove(&Provider::Tmdb);
    let harness = tmdb_with(&proxy, TMDB_KEY, "en-US", settings).await;
    let client = harness.client.with_base_url("http://api.tmdb.invalid/3");

    client
        .search_movies("Tremors", None)
        .await
        .expect("search through the proxy");

    let requests = proxy.received_requests().await.expect("requests");
    assert_eq!(requests.len(), 1);
    assert_eq!(requests[0].url.host_str(), Some("api.tmdb.invalid"));
    assert_eq!(requests[0].url.path(), "/3/search/movie");
}

#[test]
fn the_metadata_language_keeps_only_its_primary_subtag() {
    assert_eq!(primary_language("en-US"), Some(Language::Eng));
    assert_eq!(primary_language("ru-RU"), Some(Language::Rus));
    assert_eq!(primary_language("EN"), Some(Language::Eng));
    assert_eq!(primary_language("zh_TW"), Some(Language::Zho));
    assert_eq!(primary_language(""), None);
    assert_eq!(primary_language("xx"), None);
}

#[test]
fn a_cyrillic_title_is_searched_in_russian_otherwise_in_the_config() {
    assert_eq!(search_language("Дрожь земли", Language::Eng), Language::Rus);
    assert_eq!(search_language("Tremors", Language::Eng), Language::Eng);
    assert_eq!(search_language("Tremors", Language::Deu), Language::Deu);
}

// The crate exposes `tv_episode_images`, but its `Images` type models only
// `posters`, `backdrops` and `logos`. TMDB's documented episode-images body
// carries `stills`, so the endpoint decodes to empty lists. This test encodes
// that gap: if a tmdb-rs update starts returning the stills, it fails and the
// client can fetch the episode image list instead of relying on the details
// payload's single `still`.
#[tokio::test]
async fn the_crate_drops_the_episode_still_list() {
    let server = MockServer::start().await;
    serve(
        &server,
        "/tv/40008/season/3/episode/1/images",
        EPISODE_1_IMAGES,
    )
    .await;
    let documented: serde_json::Value =
        serde_json::from_str(EPISODE_1_IMAGES).expect("fixture JSON");
    assert_eq!(
        documented["stills"].as_array().map(Vec::len),
        Some(1),
        "the documented body carries stills"
    );

    let client = tmdb_rs::Client::with_api_key(TMDB_KEY)
        .with_base_url(server.uri())
        .tv_episode_images(40_008, 3, 1)
        .send()
        .await
        .expect("episode images");

    assert!(client.posters.is_empty());
    assert!(client.backdrops.is_empty());
}
