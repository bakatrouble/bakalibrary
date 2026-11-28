//! The AniList client against the recorded fixtures for the sample titles.
//!
//! The recordings were taken from `https://graphql.anilist.co` with the
//! documents in `crates/providers/src/anilist/graphql.rs`. The ignored live
//! test in `anilist_live.rs` checks the endpoint still answers them.

use bakalibrary_providers::anilist::{AnilistError, MediaFormat, MediaRelation, MediaStatus};
use bakalibrary_providers::meta::FINISHED_REFRESH;
use bakalibrary_schema::MediaKind;
use bakalibrary_store::records::MetaRecord;
use serde_json::{Value, json};
use std::sync::Arc;
use std::sync::atomic::{AtomicUsize, Ordering};
use time::OffsetDateTime;
use wiremock::matchers::{method, path};
use wiremock::{Mock, MockServer, ResponseTemplate};

use crate::support::{anilist, anilist_settings, anilist_with};

const SEARCH_FRIEREN: &str = include_str!("../fixtures/anilist/search-frieren.json");
const MEDIA_16498: &str = include_str!("../fixtures/anilist/media-16498.json");
const MEDIA_MISSING: &str = include_str!("../fixtures/anilist/media-missing.json");

fn respond(body: &str) -> ResponseTemplate {
    ResponseTemplate::new(200).set_body_raw(body.to_owned(), "application/json")
}

fn media_payload(body: &str) -> Value {
    serde_json::from_str::<Value>(body).expect("fixture JSON")["data"]["Media"].clone()
}

async fn serve_media(server: &MockServer, body: &str) {
    Mock::given(method("POST"))
        .and(path("/graphql"))
        .respond_with(respond(body))
        .expect(1)
        .mount(server)
        .await;
}

fn now() -> OffsetDateTime {
    OffsetDateTime::now_utc()
}

fn cached_record(payload: Value, refresh_after: OffsetDateTime) -> MetaRecord {
    MetaRecord {
        provider: "anilist".to_owned(),
        provider_id: "16498".to_owned(),
        kind: MediaKind::Anime,
        payload,
        fetched_at: now() - time::Duration::days(30),
        refresh_after,
    }
}

#[tokio::test]
async fn search_sends_the_page_document_and_decodes_the_hits() {
    let server = MockServer::start().await;
    Mock::given(method("POST"))
        .and(path("/graphql"))
        .respond_with(respond(SEARCH_FRIEREN))
        .expect(1)
        .mount(&server)
        .await;
    let harness = anilist(&server).await;

    let hits = harness
        .client
        .search("Sousou no Frieren", 5)
        .await
        .expect("search");

    assert_eq!(hits.len(), 5);
    let first = &hits[0];
    assert_eq!(first.id, 154_587);
    let title = first.title.as_ref().expect("title");
    assert_eq!(title.romaji.as_deref(), Some("Sousou no Frieren"));
    assert_eq!(
        title.english.as_deref(),
        Some("Frieren: Beyond Journey\u{2019}s End")
    );
    assert_eq!(first.format, Some(MediaFormat::Tv));
    assert_eq!(first.episodes, Some(28));
    assert_eq!(first.season_year, Some(2023));
    assert_eq!(first.status, Some(MediaStatus::Finished));
    assert!(
        first
            .synonyms
            .as_ref()
            .expect("synonyms")
            .iter()
            .flatten()
            .any(|synonym| synonym == "Frieren at the Funeral")
    );

    let requests = server.received_requests().await.expect("requests");
    let body: Value = serde_json::from_slice(&requests[0].body).expect("request body");
    let query = body["query"].as_str().expect("query string");
    assert!(query.contains("Page("), "not the Page document: {query}");
    assert!(query.contains("media(search:"), "no media search: {query}");
    assert_eq!(body["variables"]["search"], "Sousou no Frieren");
    assert_eq!(body["variables"]["type"], "ANIME");
    assert_eq!(body["variables"]["perPage"], 5);
}

#[tokio::test]
async fn media_decodes_the_entry_relations_and_caches_it() {
    let server = MockServer::start().await;
    serve_media(&server, MEDIA_16498).await;
    let harness = anilist(&server).await;

    let media = harness
        .client
        .media(16_498)
        .await
        .expect("media")
        .expect("the entry exists");

    assert_eq!(media.id, 16_498);
    assert_eq!(media.id_mal, Some(16_498));
    assert_eq!(
        media
            .title
            .as_ref()
            .and_then(|title| title.romaji.as_deref()),
        Some("Shingeki no Kyojin")
    );
    assert_eq!(
        media.start_date.as_ref().and_then(|date| date.year),
        Some(2013)
    );
    assert!(
        media
            .cover_image
            .as_ref()
            .and_then(|cover| cover.extra_large.as_deref())
            .is_some_and(|url| url.starts_with("https://"))
    );
    assert!(
        media
            .description
            .as_deref()
            .is_some_and(|plot| plot.contains("titans"))
    );
    assert_eq!(
        media.genres.as_ref().map(Vec::len),
        Some(4),
        "the fixture lists Action, Drama, Fantasy and Mystery"
    );
    assert_eq!(media.average_score, Some(85));
    assert_eq!(
        media
            .studios
            .as_ref()
            .and_then(|studios| studios.nodes.as_ref())
            .into_iter()
            .flatten()
            .flatten()
            .map(|studio| studio.name.as_str())
            .collect::<Vec<_>>(),
        ["WIT STUDIO"]
    );
    let sequel = media
        .relations
        .as_ref()
        .and_then(|relations| relations.edges.as_ref())
        .into_iter()
        .flatten()
        .flatten()
        .find(|edge| edge.relation_type == Some(MediaRelation::Sequel))
        .and_then(|edge| edge.node.as_ref())
        .expect("a SEQUEL edge");
    assert_eq!(sequel.id, 20_958);
    assert_eq!(sequel.episodes, Some(12));

    let record = harness
        .store
        .meta
        .get("anilist", "16498", MediaKind::Anime)
        .await
        .expect("cache read")
        .expect("the fetch was cached");
    assert_eq!(record.payload["id"], 16_498);
    assert_eq!(record.payload["title"]["romaji"], "Shingeki no Kyojin");
    let requests = server.received_requests().await.expect("requests");
    let body: Value = serde_json::from_slice(&requests[0].body).expect("request body");
    let query = body["query"].as_str().expect("query string");
    assert!(query.contains("description"), "no plot in the media query");
    assert!(query.contains("studios(isMain: true)"), "no main studios");
    assert_eq!(record.refresh_after, record.fetched_at + FINISHED_REFRESH);

    let again = harness
        .client
        .media(16_498)
        .await
        .expect("cached media")
        .expect("the entry exists");
    assert_eq!(
        again.title.and_then(|title| title.romaji),
        Some("Shingeki no Kyojin".to_owned())
    );
}

#[tokio::test]
async fn a_fresh_cache_record_answers_without_a_request() {
    let server = MockServer::start().await;
    let harness = anilist(&server).await;
    let payload = media_payload(MEDIA_16498);
    harness
        .store
        .meta
        .put(&cached_record(payload, now() + time::Duration::hours(1)))
        .await
        .expect("seed the cache");

    let media = harness
        .client
        .media(16_498)
        .await
        .expect("cached media")
        .expect("the entry exists");

    assert_eq!(media.id, 16_498);
    assert!(
        server
            .received_requests()
            .await
            .expect("requests")
            .is_empty(),
        "a fresh record must not reach AniList"
    );
}

#[tokio::test]
async fn an_expired_record_is_fetched_again_and_replaced() {
    let server = MockServer::start().await;
    serve_media(&server, MEDIA_16498).await;
    let harness = anilist(&server).await;
    harness
        .store
        .meta
        .put(&cached_record(
            json!({"id": 16_498}),
            now() - time::Duration::days(1),
        ))
        .await
        .expect("seed a stale record");

    let media = harness
        .client
        .media(16_498)
        .await
        .expect("media")
        .expect("the entry exists");

    assert_eq!(media.id, 16_498);
    let record = harness
        .store
        .meta
        .get("anilist", "16498", MediaKind::Anime)
        .await
        .expect("cache read")
        .expect("the record is still there");
    assert_eq!(record.payload["title"]["romaji"], "Shingeki no Kyojin");
    assert!(record.refresh_after > now(), "the refresh window moved");
}

#[tokio::test]
async fn an_unreadable_record_is_fetched_again() {
    let server = MockServer::start().await;
    serve_media(&server, MEDIA_16498).await;
    let harness = anilist(&server).await;
    harness
        .store
        .meta
        .put(&cached_record(
            json!({"id": 16_498, "title": "not an object"}),
            now() + time::Duration::hours(1),
        ))
        .await
        .expect("seed a broken record");

    let media = harness
        .client
        .media(16_498)
        .await
        .expect("media")
        .expect("the entry exists");

    assert_eq!(media.id, 16_498);
    let record = harness
        .store
        .meta
        .get("anilist", "16498", MediaKind::Anime)
        .await
        .expect("cache read")
        .expect("the record was replaced");
    assert_eq!(record.payload["id"], 16_498);
}

#[tokio::test]
async fn an_unknown_entry_is_none_and_is_not_cached() {
    let server = MockServer::start().await;
    Mock::given(method("POST"))
        .and(path("/graphql"))
        .respond_with(ResponseTemplate::new(404).set_body_raw(MEDIA_MISSING, "application/json"))
        .expect(1)
        .mount(&server)
        .await;
    let harness = anilist(&server).await;

    let media = harness.client.media(999_999_999).await.expect("media");

    assert!(media.is_none());
    assert_eq!(
        harness
            .store
            .meta
            .get("anilist", "999999999", MediaKind::Anime)
            .await
            .expect("cache read"),
        None
    );
}

#[tokio::test]
async fn a_server_error_is_reported_with_its_status() {
    let server = MockServer::start().await;
    Mock::given(method("POST"))
        .and(path("/graphql"))
        .respond_with(ResponseTemplate::new(502).set_body_string("bad gateway"))
        .mount(&server)
        .await;
    let harness = anilist_with(&server, anilist_settings()).await;

    match harness.client.search("Frieren", 5).await {
        Err(AnilistError::Http { status, message }) => {
            assert_eq!(status, 502);
            assert_eq!(message, "bad gateway");
        }
        other => panic!("expected an HTTP error, got {other:?}"),
    }
}

#[tokio::test]
async fn a_rate_limited_request_waits_and_is_sent_again() {
    let server = MockServer::start().await;
    let calls = Arc::new(AtomicUsize::new(0));
    let counter = Arc::clone(&calls);
    Mock::given(method("POST"))
        .and(path("/graphql"))
        .respond_with(move |_request: &wiremock::Request| {
            if counter.fetch_add(1, Ordering::SeqCst) == 0 {
                ResponseTemplate::new(429).insert_header("Retry-After", "0")
            } else {
                respond(SEARCH_FRIEREN)
            }
        })
        .mount(&server)
        .await;
    let harness = anilist(&server).await;

    let hits = harness
        .client
        .search("Sousou no Frieren", 5)
        .await
        .expect("the retry succeeds");

    assert_eq!(hits.len(), 5);
    assert_eq!(calls.load(Ordering::SeqCst), 2);
}

#[tokio::test]
async fn three_rate_limited_answers_end_the_call() {
    let server = MockServer::start().await;
    let calls = Arc::new(AtomicUsize::new(0));
    let counter = Arc::clone(&calls);
    Mock::given(method("POST"))
        .and(path("/graphql"))
        .respond_with(move |_request: &wiremock::Request| {
            counter.fetch_add(1, Ordering::SeqCst);
            ResponseTemplate::new(429).insert_header("Retry-After", "0")
        })
        .mount(&server)
        .await;
    let harness = anilist(&server).await;

    match harness.client.search("Sousou no Frieren", 5).await {
        Err(AnilistError::RateLimited { attempts }) => assert_eq!(attempts, 3),
        other => panic!("expected a rate limit error, got {other:?}"),
    }
    assert_eq!(calls.load(Ordering::SeqCst), 3);
}

#[tokio::test]
async fn the_reported_limit_replaces_the_configured_pace() {
    let server = MockServer::start().await;
    Mock::given(method("POST"))
        .and(path("/graphql"))
        .respond_with(respond(SEARCH_FRIEREN).insert_header("x-ratelimit-limit", "60"))
        .mount(&server)
        .await;
    let harness = anilist(&server).await;

    harness
        .client
        .search("Sousou no Frieren", 5)
        .await
        .expect("search");

    assert_eq!(harness.client.limit_per_minute().await, 60);
}
