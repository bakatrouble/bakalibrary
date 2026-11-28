//! The anime-lists crosswalk: dataset indexing, ETag revalidation and the
//! fallback to the copy when upstream fails.
//!
//! The dataset is served from a fixture shaped after the real
//! `anime-list-full.json`: real tracker ids and the same field shapes, with
//! only the fields the index keeps.

use std::path::Path;

use bakalibrary_providers::crosswalk::{Crosswalk, CrosswalkError, CrosswalkLoader, FILE_NAME};
use bakalibrary_providers::http::Provider;
use wiremock::matchers::{any, header, method, path};
use wiremock::{Mock, MockServer, ResponseTemplate};

use crate::support::{direct, factory, settings};

const FIXTURE: &[u8] = include_bytes!("../fixtures/animelists/anime-list-full.json");
const DATASET_PATH: &str = "/anime-list-full.json";
const ETAG_FILE: &str = "anime-list-full.json.etag";

fn fixture() -> Crosswalk {
    Crosswalk::from_json(FIXTURE).expect("the fixture decodes")
}

fn loader(server: &MockServer, state: &Path) -> CrosswalkLoader {
    let mut settings = settings();
    settings.retries = 0;
    direct(&mut settings, Provider::Animelists);
    CrosswalkLoader::new(&factory(settings), state)
        .expect("crosswalk loader")
        .with_url(format!("{}{DATASET_PATH}", server.uri()))
}

fn document(etag: &str) -> ResponseTemplate {
    ResponseTemplate::new(200)
        .set_body_bytes(FIXTURE.to_vec())
        .insert_header("etag", etag)
}

async fn serve(server: &MockServer, response: ResponseTemplate) {
    Mock::given(method("GET"))
        .and(path(DATASET_PATH))
        .respond_with(response)
        .mount(server)
        .await;
}

fn etag_file(state: &Path) -> std::path::PathBuf {
    state.join("anime-lists").join(ETAG_FILE)
}

#[test]
fn the_dataset_indexes_a_show_entry() {
    let index = fixture();
    let attack = index.get(16498).expect("Attack on Titan");
    assert_eq!(attack.anilist_id, 16498);
    assert_eq!(attack.tmdb_tv, Some(1429));
    assert!(attack.tmdb_movies.is_empty());
    assert_eq!(attack.tmdb_season, Some(1));

    let one_piece = index.get(21).expect("One Piece");
    assert_eq!(one_piece.tmdb_tv, Some(37_854));
    assert_eq!(
        one_piece.tmdb_season, None,
        "the dataset has no season object"
    );
}

#[test]
fn the_dataset_indexes_movie_entries() {
    let index = fixture();
    let mononoke = index.get(164).expect("Princess Mononoke");
    assert_eq!(mononoke.tmdb_tv, None);
    assert_eq!(mononoke.tmdb_movies, [128]);
    assert_eq!(mononoke.tmdb_season, None);

    let kenshin = index.get(11441).expect("Rurouni Kenshin OVA");
    assert_eq!(kenshin.tmdb_movies, [145_675, 210_227]);
    assert_eq!(kenshin.tmdb_season, None, "only the TVDB season is present");
}

#[test]
fn the_dataset_indexes_the_other_tracker_ids() {
    let index = fixture();
    let attack = index.get(16498).expect("Attack on Titan");
    assert_eq!(attack.tvdb_id, Some(267_440));
    assert_eq!(attack.anidb_id, Some(9541));
    assert_eq!(attack.mal_id, Some(16498));
    assert_eq!(attack.imdb_ids, ["tt2560140"]);

    let railroad = index.get(1441).expect("Night on the Galactic Railroad");
    assert_eq!(railroad.imdb_ids, ["tt1920940", "tt0089206"]);

    let maid = index.get(403).expect("Hanaukyo Maid Team");
    assert_eq!(maid.tmdb_tv, None);
    assert!(maid.tmdb_movies.is_empty());
    assert_eq!(maid.tvdb_id, Some(80_654));
    assert_eq!(maid.anidb_id, Some(54));
    assert_eq!(maid.mal_id, Some(403));
    assert!(maid.imdb_ids.is_empty());
}

#[test]
fn the_dataset_skips_an_entry_without_an_anilist_id() {
    let index = fixture();
    assert_eq!(index.len(), 6, "the entry without an AniList id is skipped");
    assert!(!index.is_empty());
    assert!(index.get(999_999_999).is_none());
    let ids: Vec<i32> = index.iter().map(|entry| entry.anilist_id).collect();
    assert_eq!(ids, [21, 164, 403, 1441, 11441, 16498]);
}

#[test]
fn an_empty_dataset_is_an_empty_index() {
    let index = Crosswalk::from_json(b"[]").expect("empty array");
    assert!(index.is_empty());
    assert_eq!(index.len(), 0);
    assert!(index.get(16498).is_none());
}

#[test]
fn a_body_that_is_not_the_dataset_does_not_decode() {
    let error = Crosswalk::from_json(br#"{"anime-list": []}"#).expect_err("not an array");
    assert!(matches!(error, CrosswalkError::Decode(_)), "{error}");
}

#[tokio::test]
async fn the_first_load_downloads_and_writes_the_copy() {
    let server = MockServer::start().await;
    serve(&server, document("\"v1\"")).await;
    let state = tempfile::tempdir().expect("state directory");
    let loader = loader(&server, state.path());

    let index = loader.load().await.expect("first load");
    assert_eq!(index.len(), 6);
    assert_eq!(
        loader.copy_path(),
        state.path().join("anime-lists").join(FILE_NAME)
    );
    assert_eq!(
        std::fs::read(loader.copy_path()).expect("copy").as_slice(),
        FIXTURE
    );
    assert_eq!(
        std::fs::read_to_string(etag_file(state.path())).expect("etag"),
        "\"v1\""
    );

    let requests = server.received_requests().await.expect("requests");
    assert_eq!(requests.len(), 1);
    assert!(requests[0].headers.get("if-none-match").is_none());
    assert_eq!(
        requests[0]
            .headers
            .get("accept")
            .and_then(|value| value.to_str().ok()),
        Some("application/json")
    );
}

#[tokio::test]
async fn a_second_load_revalidates_with_the_stored_etag() {
    let server = MockServer::start().await;
    serve(&server, document("\"v1\"")).await;
    let state = tempfile::tempdir().expect("state directory");
    let loader = loader(&server, state.path());
    loader.load().await.expect("first load");

    server.reset().await;
    Mock::given(method("GET"))
        .and(path(DATASET_PATH))
        .and(header("if-none-match", "\"v1\""))
        .respond_with(ResponseTemplate::new(304))
        .mount(&server)
        .await;

    let index = loader.load().await.expect("304 load");
    assert_eq!(index.len(), 6);
    assert_eq!(
        std::fs::read_to_string(etag_file(state.path())).expect("etag"),
        "\"v1\"",
        "a 304 keeps the validator"
    );
    let requests = server.received_requests().await.expect("requests");
    assert_eq!(requests.len(), 1);
    assert_eq!(
        requests[0]
            .headers
            .get("if-none-match")
            .and_then(|value| value.to_str().ok()),
        Some("\"v1\"")
    );
}

#[tokio::test]
async fn a_changed_dataset_replaces_the_copy_and_its_etag() {
    let server = MockServer::start().await;
    serve(&server, document("\"v1\"")).await;
    let state = tempfile::tempdir().expect("state directory");
    let loader = loader(&server, state.path());
    loader.load().await.expect("first load");

    server.reset().await;
    let updated = br#"[{"anilist_id":16498,"themoviedb_id":{"tv":1429}}]"#;
    Mock::given(method("GET"))
        .and(path(DATASET_PATH))
        .and(header("if-none-match", "\"v1\""))
        .respond_with(
            ResponseTemplate::new(200)
                .set_body_bytes(updated.to_vec())
                .insert_header("etag", "\"v2\""),
        )
        .mount(&server)
        .await;

    let index = loader.load().await.expect("updated load");
    assert_eq!(index.len(), 1);
    assert_eq!(index.get(16498).expect("entry").tmdb_tv, Some(1429));
    assert_eq!(
        std::fs::read(loader.copy_path()).expect("copy").as_slice(),
        updated
    );
    assert_eq!(
        std::fs::read_to_string(etag_file(state.path())).expect("etag"),
        "\"v2\""
    );
}

#[tokio::test]
async fn a_server_error_keeps_the_previous_copy() {
    let server = MockServer::start().await;
    serve(&server, document("\"v1\"")).await;
    let state = tempfile::tempdir().expect("state directory");
    let loader = loader(&server, state.path());
    loader.load().await.expect("first load");

    server.reset().await;
    serve(
        &server,
        ResponseTemplate::new(500).set_body_string("upstream down"),
    )
    .await;

    let index = loader.load().await.expect("fallback load");
    assert_eq!(index.len(), 6);
    assert_eq!(
        std::fs::read_to_string(etag_file(state.path())).expect("etag"),
        "\"v1\"",
        "a failed load does not touch the copy"
    );
}

#[tokio::test]
async fn a_malformed_download_keeps_the_previous_copy() {
    let server = MockServer::start().await;
    serve(&server, document("\"v1\"")).await;
    let state = tempfile::tempdir().expect("state directory");
    let loader = loader(&server, state.path());
    loader.load().await.expect("first load");

    server.reset().await;
    serve(
        &server,
        ResponseTemplate::new(200)
            .set_body_string("<html>maintenance</html>")
            .insert_header("etag", "\"broken\""),
    )
    .await;

    let index = loader.load().await.expect("fallback load");
    assert_eq!(index.len(), 6);
    assert_eq!(
        std::fs::read(loader.copy_path()).expect("copy").as_slice(),
        FIXTURE,
        "the invalid body never reaches the disk"
    );
    assert_eq!(
        std::fs::read_to_string(etag_file(state.path())).expect("etag"),
        "\"v1\""
    );
}

#[tokio::test]
async fn a_failed_first_download_is_an_error() {
    let server = MockServer::start().await;
    serve(
        &server,
        ResponseTemplate::new(503).set_body_string("unavailable"),
    )
    .await;
    let state = tempfile::tempdir().expect("state directory");
    let loader = loader(&server, state.path());

    let error = loader.load().await.expect_err("no copy to fall back to");
    assert!(
        matches!(error, CrosswalkError::Http { status: 503, .. }),
        "{error}"
    );
    assert!(!loader.copy_path().exists());
}

#[tokio::test]
async fn a_304_without_a_copy_is_an_error() {
    let server = MockServer::start().await;
    serve(&server, ResponseTemplate::new(304)).await;
    let state = tempfile::tempdir().expect("state directory");
    let loader = loader(&server, state.path());

    let error = loader.load().await.expect_err("nothing to reuse");
    assert!(
        matches!(error, CrosswalkError::UnchangedWithoutCopy),
        "{error}"
    );
}

#[tokio::test]
async fn a_response_without_an_etag_drops_the_stale_validator() {
    let server = MockServer::start().await;
    serve(&server, document("\"v1\"")).await;
    let state = tempfile::tempdir().expect("state directory");
    let loader = loader(&server, state.path());
    loader.load().await.expect("first load");

    server.reset().await;
    serve(
        &server,
        ResponseTemplate::new(200).set_body_bytes(FIXTURE.to_vec()),
    )
    .await;
    loader.load().await.expect("second load");
    assert!(
        !etag_file(state.path()).exists(),
        "the old ETag would never validate the new body"
    );

    server.reset().await;
    serve(
        &server,
        ResponseTemplate::new(200).set_body_bytes(FIXTURE.to_vec()),
    )
    .await;
    loader.load().await.expect("third load");
    let requests = server.received_requests().await.expect("requests");
    assert_eq!(requests.len(), 1);
    assert!(requests[0].headers.get("if-none-match").is_none());
}

#[tokio::test]
async fn the_download_goes_through_the_configured_proxy() {
    let proxy = MockServer::start().await;
    Mock::given(any())
        .respond_with(document("\"proxy\""))
        .mount(&proxy)
        .await;

    let mut settings = settings();
    settings.retries = 0;
    settings.proxy = Some(proxy.uri());
    let state = tempfile::tempdir().expect("state directory");
    let loader = CrosswalkLoader::new(&factory(settings), state.path())
        .expect("crosswalk loader")
        .with_url("http://anime-lists.invalid/anime-list-full.json");

    let index = loader.load().await.expect("load through the proxy");
    assert_eq!(index.len(), 6);
    let requests = proxy.received_requests().await.expect("proxy requests");
    assert_eq!(requests.len(), 1);
    assert_eq!(requests[0].url.path(), DATASET_PATH);
    assert!(
        requests[0]
            .url
            .host_str()
            .is_some_and(|host| host.ends_with(".invalid")),
        "not an absolute-form request: {}",
        requests[0].url
    );
}
