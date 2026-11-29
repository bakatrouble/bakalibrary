//! The Trakt client against a local server that answers in Trakt's shapes.

use bakalibrary_providers::trakt::TraktClient;
use bakalibrary_schema::MediaKind;
use wiremock::matchers::{header, method, path, query_param};
use wiremock::{Mock, MockServer, ResponseTemplate};

use crate::support::{factory, settings};

const SEARCH_ADAMS: &str = r#"[
  {"type":"movie","score":1.0,"movie":{"title":"Adam's Apples","year":2005,
    "ids":{"trakt":828,"slug":"adam-s-apples-2005","imdb":"tt0418455","tmdb":1023}}},
  {"type":"movie","score":0.5,"movie":{"title":"No Tmdb Id","year":2001,
    "ids":{"trakt":9,"slug":"no-tmdb","imdb":null,"tmdb":null}}}
]"#;

const ALIASES_ADAMS: &str = r#"[
  {"title":"Adams Aepfel","country":"de"},
  {"title":"Adams Æbler","country":"dk"}
]"#;

fn client(server: &MockServer) -> TraktClient {
    TraktClient::new(&factory(settings()), "test-client-id")
        .expect("client")
        .with_root(&server.uri())
}

#[tokio::test]
async fn a_search_sends_the_key_and_version_and_decodes_the_hits() {
    let server = MockServer::start().await;
    Mock::given(method("GET"))
        .and(path("/search/movie"))
        .and(query_param("query", "Adams abler"))
        .and(query_param("years", "2005"))
        .and(header("trakt-api-key", "test-client-id"))
        .and(header("trakt-api-version", "2"))
        .respond_with(ResponseTemplate::new(200).set_body_raw(SEARCH_ADAMS, "application/json"))
        .expect(1)
        .mount(&server)
        .await;

    let hits = client(&server)
        .search(MediaKind::Movie, "Adams abler", Some(2005))
        .await
        .expect("search");

    assert_eq!(hits.len(), 2);
    let item = hits[0].item().expect("a movie");
    assert_eq!(item.ids.tmdb, Some(1023));
    assert_eq!(item.ids.trakt, Some(828));
    assert_eq!(item.year, Some(2005));
}

#[tokio::test]
async fn aliases_carry_the_spellings_trakt_knows() {
    let server = MockServer::start().await;
    Mock::given(method("GET"))
        .and(path("/movies/828/aliases"))
        .respond_with(ResponseTemplate::new(200).set_body_raw(ALIASES_ADAMS, "application/json"))
        .expect(1)
        .mount(&server)
        .await;

    let aliases = client(&server)
        .aliases(MediaKind::Movie, 828)
        .await
        .expect("aliases");

    assert!(aliases.iter().any(|alias| alias.title == "Adams Æbler"));
}

#[tokio::test]
async fn an_error_status_is_reported_not_decoded() {
    let server = MockServer::start().await;
    Mock::given(method("GET"))
        .and(path("/search/show"))
        .respond_with(ResponseTemplate::new(401))
        .mount(&server)
        .await;

    let error = client(&server)
        .search(MediaKind::Show, "x", None)
        .await
        .expect_err("refused");

    assert!(matches!(
        error,
        bakalibrary_providers::trakt::TraktError::Status { status: 401 }
    ));
}

#[tokio::test]
async fn anime_is_not_a_trakt_kind() {
    let server = MockServer::start().await;
    let hits = client(&server)
        .search(MediaKind::Anime, "Frieren", None)
        .await
        .expect("no request");
    assert!(hits.is_empty());
}
