//! The artwork copies: one download per URL, read from disk afterwards.

use bakalibrary::library::ImageArtwork;
use bakalibrary_sync::ArtworkSource;
use wiremock::matchers::{method, path};
use wiremock::{Mock, MockServer, ResponseTemplate};

#[tokio::test]
async fn an_image_is_downloaded_once_and_then_read_from_its_copy() {
    let server = MockServer::start().await;
    Mock::given(method("GET"))
        .and(path("/poster.jpg"))
        .respond_with(ResponseTemplate::new(200).set_body_bytes(b"jpegbytes".to_vec()))
        .expect(1)
        .mount(&server)
        .await;
    let state = tempfile::tempdir().expect("tempdir");
    let artwork = ImageArtwork::new(reqwest::Client::new(), state.path());
    let url = format!("{}/poster.jpg", server.uri());

    let first = artwork.fetch(&url).await.expect("download");
    let second = artwork.fetch(&url).await.expect("copy");

    assert_eq!(first, b"jpegbytes");
    assert_eq!(second, first);
    let copies: Vec<_> = std::fs::read_dir(state.path().join("artwork"))
        .expect("the copy folder")
        .collect();
    assert_eq!(copies.len(), 1, "one copy, no temporary file left behind");
}

#[tokio::test]
async fn a_failed_download_is_not_copied() {
    let server = MockServer::start().await;
    Mock::given(method("GET"))
        .and(path("/missing.jpg"))
        .respond_with(ResponseTemplate::new(404))
        .mount(&server)
        .await;
    let state = tempfile::tempdir().expect("tempdir");
    let artwork = ImageArtwork::new(reqwest::Client::new(), state.path());

    let failure = artwork
        .fetch(&format!("{}/missing.jpg", server.uri()))
        .await;

    assert!(failure.is_err());
    assert!(!state.path().join("artwork").exists());
}
