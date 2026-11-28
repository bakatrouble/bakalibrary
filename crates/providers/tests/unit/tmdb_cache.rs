//! The TMDB metadata cache and the failure paths.

use std::sync::Arc;
use std::sync::atomic::{AtomicUsize, Ordering};
use std::time::Duration;

use bakalibrary_providers::meta::FINISHED_REFRESH;
use bakalibrary_providers::tmdb::TmdbError;
use bakalibrary_schema::MediaKind;
use bakalibrary_store::records::MetaRecord;
use serde_json::json;
use time::OffsetDateTime;
use wiremock::matchers::{any, method, path};
use wiremock::{Mock, MockServer, ResponseTemplate};

use crate::support::{TMDB_KEY, tmdb, tmdb_settings, tmdb_with};

const MOVIE_9362: &str = include_str!("../fixtures/tmdb/movie-9362.json");
const MOVIE_9362_IMAGES: &str = include_str!("../fixtures/tmdb/movie-9362-images.json");

fn respond(body: &str) -> ResponseTemplate {
    ResponseTemplate::new(200).set_body_raw(body.to_owned(), "application/json")
}

async fn serve(server: &MockServer, route: &str, body: &str) {
    Mock::given(method("GET"))
        .and(path(route))
        .respond_with(respond(body))
        .mount(server)
        .await;
}

async fn serve_movie(server: &MockServer) {
    serve(server, "/movie/9362", MOVIE_9362).await;
    serve(server, "/movie/9362/images", MOVIE_9362_IMAGES).await;
}

fn missing_entry() -> ResponseTemplate {
    ResponseTemplate::new(404).set_body_raw(
        json!({
            "status_code": 34,
            "status_message": "The resource you requested could not be found.",
            "success": false
        })
        .to_string(),
        "application/json",
    )
}

async fn record(harness: &crate::support::TmdbHarness, id: &str) -> MetaRecord {
    harness
        .store
        .meta
        .get("tmdb", id, MediaKind::Movie)
        .await
        .expect("cache read")
        .expect("the movie was cached")
}

#[tokio::test]
async fn movie_details_are_cached_after_the_first_call() {
    let server = MockServer::start().await;
    serve_movie(&server).await;
    let harness = tmdb(&server).await;

    let first = harness
        .client
        .movie(9362)
        .await
        .expect("movie")
        .expect("the movie exists");

    let stored = record(&harness, "movie/9362").await;
    assert_eq!(stored.provider, "tmdb");
    assert_eq!(stored.kind, MediaKind::Movie);
    assert_eq!(stored.payload["title"], "Tremors");
    assert_eq!(stored.refresh_after, stored.fetched_at + FINISHED_REFRESH);

    let again = harness
        .client
        .movie(9362)
        .await
        .expect("cached movie")
        .expect("the movie exists");
    assert_eq!(again, first);

    let requests = server.received_requests().await.expect("requests");
    assert_eq!(requests.len(), 2, "one details and one images request");
    for request in requests {
        assert!(
            request
                .url
                .query_pairs()
                .any(|(key, value)| key == "language" && value == "en"),
            "details must use the configured language: {}",
            request.url
        );
    }
}

#[tokio::test]
async fn a_fresh_record_answers_without_a_request() {
    let server = MockServer::start().await;
    serve_movie(&server).await;
    let harness = tmdb(&server).await;
    harness.client.movie(9362).await.expect("first fetch");

    let mut stored = record(&harness, "movie/9362").await;
    stored.payload["title"] = json!("Cached Tremors");
    stored.refresh_after = OffsetDateTime::now_utc() + time::Duration::hours(1);
    harness.store.meta.put(&stored).await.expect("seed");

    let cached = harness
        .client
        .movie(9362)
        .await
        .expect("cached movie")
        .expect("the movie exists");

    assert_eq!(cached.title, "Cached Tremors");
    assert_eq!(
        server.received_requests().await.expect("requests").len(),
        2,
        "a fresh record must not reach TMDB again"
    );
}

#[tokio::test]
async fn an_expired_record_is_fetched_again_and_replaced() {
    let server = MockServer::start().await;
    serve_movie(&server).await;
    let harness = tmdb(&server).await;
    let stale = MetaRecord {
        provider: "tmdb".to_owned(),
        provider_id: "movie/9362".to_owned(),
        kind: MediaKind::Movie,
        payload: json!({"id": 9362, "title": "Stale"}),
        fetched_at: OffsetDateTime::now_utc() - time::Duration::days(30),
        refresh_after: OffsetDateTime::now_utc() - time::Duration::days(1),
    };
    harness.store.meta.put(&stale).await.expect("seed");

    let movie = harness
        .client
        .movie(9362)
        .await
        .expect("movie")
        .expect("the movie exists");

    assert_eq!(movie.title, "Tremors");
    let stored = record(&harness, "movie/9362").await;
    assert_eq!(stored.payload["title"], "Tremors");
    assert!(stored.refresh_after > OffsetDateTime::now_utc());
}

#[tokio::test]
async fn an_unreadable_record_is_fetched_again() {
    let server = MockServer::start().await;
    serve_movie(&server).await;
    let harness = tmdb(&server).await;
    harness
        .store
        .meta
        .put(&MetaRecord {
            provider: "tmdb".to_owned(),
            provider_id: "movie/9362".to_owned(),
            kind: MediaKind::Movie,
            payload: json!({"id": 9362}),
            fetched_at: OffsetDateTime::now_utc(),
            refresh_after: OffsetDateTime::now_utc() + time::Duration::hours(1),
        })
        .await
        .expect("seed a broken record");

    let movie = harness
        .client
        .movie(9362)
        .await
        .expect("movie")
        .expect("the movie exists");

    assert_eq!(movie.title, "Tremors");
    assert_eq!(
        record(&harness, "movie/9362").await.payload["title"],
        "Tremors"
    );
}

#[tokio::test]
async fn a_missing_entry_is_none_and_is_not_cached() {
    let server = MockServer::start().await;
    Mock::given(method("GET"))
        .and(path("/movie/999999"))
        .respond_with(missing_entry())
        .expect(1)
        .mount(&server)
        .await;
    let harness = tmdb(&server).await;

    let movie = harness.client.movie(999_999).await.expect("movie");

    assert!(movie.is_none());
    assert_eq!(
        harness
            .store
            .meta
            .get("tmdb", "movie/999999", MediaKind::Movie)
            .await
            .expect("cache read"),
        None
    );
}

#[tokio::test]
async fn artwork_falls_back_to_the_entry_poster_when_the_images_call_fails() {
    let server = MockServer::start().await;
    serve(&server, "/movie/9362", MOVIE_9362).await;
    Mock::given(method("GET"))
        .and(path("/movie/9362/images"))
        .respond_with(missing_entry())
        .mount(&server)
        .await;
    let harness = tmdb(&server).await;

    let movie = harness
        .client
        .movie(9362)
        .await
        .expect("movie")
        .expect("the movie exists");

    let poster = movie.images.poster().expect("the entry poster");
    assert_eq!(poster.path, "/tremorsPoster.jpg");
    assert_eq!(poster.width, 0, "a bare poster_path has no size");
    assert_eq!(
        poster.url,
        "https://image.tmdb.org/t/p/w185/tremorsPoster.jpg"
    );
}

#[tokio::test]
async fn a_rate_limited_answer_is_reported_after_the_crates_own_retry() {
    let server = MockServer::start().await;
    Mock::given(method("GET"))
        .and(path("/search/movie"))
        .respond_with(
            ResponseTemplate::new(429)
                .insert_header("retry-after", "0")
                .set_body_raw(
                    json!({
                        "status_code": 25,
                        "status_message": "Your request to the API too many times.",
                        "success": false
                    })
                    .to_string(),
                    "application/json",
                ),
        )
        .expect(2)
        .mount(&server)
        .await;
    let harness = tmdb(&server).await;

    let error = harness
        .client
        .search_movies("Tremors", None)
        .await
        .expect_err("the second 429 ends the call");

    assert!(matches!(error, TmdbError::RateLimited { .. }), "{error:?}");
    assert_eq!(
        server.received_requests().await.expect("requests").len(),
        2,
        "tmdb-rs retries a 429 once; the provider must not add another"
    );
}

#[tokio::test]
async fn a_transport_error_is_retried_the_configured_number_of_times() {
    let server = MockServer::start().await;
    let calls = Arc::new(AtomicUsize::new(0));
    let counter = Arc::clone(&calls);
    Mock::given(any())
        .respond_with(move |_request: &wiremock::Request| {
            counter.fetch_add(1, Ordering::SeqCst);
            ResponseTemplate::new(200).set_delay(Duration::from_millis(1500))
        })
        .mount(&server)
        .await;
    let mut settings = tmdb_settings();
    settings.timeout_secs = 1;
    settings.retries = 2;
    settings.retry_min = Duration::from_millis(5);
    settings.retry_max = Duration::from_millis(5);
    let harness = tmdb_with(&server, TMDB_KEY, "en-US", settings).await;

    let error = harness
        .client
        .search_movies("Tremors", None)
        .await
        .expect_err("every attempt times out");

    assert!(matches!(error, TmdbError::Transport(_)), "{error:?}");
    assert!(!error.to_string().contains(TMDB_KEY), "the token leaked");
    assert_eq!(
        calls.load(Ordering::SeqCst),
        3,
        "two retries after the first attempt"
    );
}

#[tokio::test]
async fn a_search_without_results_is_empty() {
    let server = MockServer::start().await;
    Mock::given(method("GET"))
        .and(path("/search/tv"))
        .respond_with(respond(
            &json!({
                "page": 1,
                "results": [],
                "total_pages": 1,
                "total_results": 0
            })
            .to_string(),
        ))
        .mount(&server)
        .await;
    let harness = tmdb(&server).await;

    let hits = harness
        .client
        .search_tv("Nothing Like This", None)
        .await
        .expect("search");

    assert!(hits.is_empty());
}

#[tokio::test]
async fn a_server_error_is_reported_with_its_code() {
    let server = MockServer::start().await;
    Mock::given(method("GET"))
        .and(path("/search/movie"))
        .respond_with(
            ResponseTemplate::new(500).set_body_raw(
                json!({
                    "status_code": 11,
                    "status_message": "Internal error: Something went wrong.",
                    "success": false
                })
                .to_string(),
                "application/json",
            ),
        )
        .mount(&server)
        .await;
    let harness = tmdb(&server).await;

    match harness.client.search_movies("Tremors", None).await {
        Err(TmdbError::Api { code, message }) => {
            assert_eq!(code, 11);
            assert!(message.contains("Internal error"), "{message}");
        }
        other => panic!("expected an API error, got {other:?}"),
    }
}
