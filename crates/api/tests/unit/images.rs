//! The image proxy: allowlist, caching and upstream failures.

use axum::http::header;

use crate::support::{Answers, get, scratch, scratch_with, send};

/// A provider image URL on the AniList CDN.
const ANILIST: &str = "https://s4.anilist.co/file/anilistcdn/media/anime/cover/large/bx16498.jpg";

fn encoded(url: &str) -> String {
    let value: String = url::form_urlencoded::byte_serialize(url.as_bytes()).collect();
    format!("/api/images?url={value}")
}

#[tokio::test]
async fn an_allowed_image_is_fetched_once_and_cached() {
    let scratch = scratch().await;
    let (status, headers, body) = send(scratch.router.clone(), get(&encoded(ANILIST))).await;
    assert_eq!(status, 200);
    assert_eq!(
        headers.get(header::CONTENT_TYPE).expect("type"),
        "image/png"
    );
    assert_eq!(body, b"\x89PNG\r\n\x1a\nimage");
    assert_eq!(scratch.images.calls(), 1);

    let (status, _, body) = send(scratch.router, get(&encoded(ANILIST))).await;
    assert_eq!(status, 200);
    assert_eq!(body, b"\x89PNG\r\n\x1a\nimage");
    assert_eq!(scratch.images.calls(), 1);
}

#[tokio::test]
async fn a_foreign_host_is_refused_before_any_request() {
    let scratch = scratch().await;
    for url in [
        "https://example.com/poster.jpg",
        "http://s4.anilist.co/file.jpg",
        "https://image.tmdb.org.evil.example/poster.jpg",
        "https://user:pass@s4.anilist.co/file.jpg",
    ] {
        let (status, _, body) = send(scratch.router.clone(), get(&encoded(url))).await;
        assert_eq!(status, 400, "{url}");
        assert_eq!(
            serde_json::from_slice::<serde_json::Value>(&body).expect("problem")["error"],
            "invalid_request"
        );
    }
    assert_eq!(scratch.images.calls(), 0);
}

#[tokio::test]
async fn an_upstream_failure_is_a_502() {
    let scratch = scratch_with(Answers::default(), Err("the provider is down".to_owned())).await;
    let (status, _, body) = send(scratch.router, get(&encoded(ANILIST))).await;
    assert_eq!(status, 502);
    let problem = serde_json::from_slice::<serde_json::Value>(&body).expect("problem");
    assert_eq!(problem["error"], "upstream");
    assert!(problem["detail"].as_str().expect("detail").contains("down"));
}

#[tokio::test]
async fn a_malformed_or_blank_url_is_a_400() {
    let scratch = scratch().await;
    for query in [
        "/api/images",
        "/api/images?url=not-a-url",
        "/api/images?url=",
    ] {
        let (status, _, _) = send(scratch.router.clone(), get(query)).await;
        assert_eq!(status, 400, "{query}");
    }
}
