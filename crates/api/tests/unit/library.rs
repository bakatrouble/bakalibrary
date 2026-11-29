//! The library image route: manifest images only, from the output root.

use axum::http::header;
use bakalibrary_store::records::{ManifestEntry, ManifestEntryKind};

use bakalibrary_store::records::ReleaseState;

use crate::support::{get, release, scratch, send};

/// A PNG signature followed by a little content, so the sniffer names it.
const PNG: &[u8] = b"\x89PNG\r\n\x1a\nposter";

#[tokio::test]
async fn a_manifest_image_is_served_from_the_output_root() {
    let scratch = scratch().await;
    release(&scratch.store, 1, "Movies/Tremors", ReleaseState::Matched).await;
    let folder = scratch.output.join("Movies/Tremors (1990) [tmdbid-9362]");
    std::fs::create_dir_all(&folder).expect("title folder");
    std::fs::write(folder.join("poster.png"), PNG).expect("poster");
    scratch
        .store
        .manifest
        .put(&ManifestEntry {
            path: "Movies/Tremors (1990) [tmdbid-9362]/poster.png".to_owned(),
            entry_kind: ManifestEntryKind::Image,
            target_or_hash: Some("hash".to_owned()),
            release_id: Some(1),
        })
        .await
        .expect("manifest row");

    let (status, headers, body) = send(
        scratch.router,
        get("/api/library/image?path=Movies%2FTremors%20(1990)%20%5Btmdbid-9362%5D%2Fposter.png"),
    )
    .await;
    assert_eq!(status, 200);
    assert_eq!(
        headers.get(header::CONTENT_TYPE).expect("type"),
        "image/png"
    );
    assert_eq!(body, PNG);
}

#[tokio::test]
async fn only_manifest_images_and_plain_paths_are_read() {
    let scratch = scratch().await;
    release(&scratch.store, 1, "Movies/Film", ReleaseState::Matched).await;
    std::fs::write(scratch.output.join("secret.txt"), b"not an image").expect("file");
    scratch
        .store
        .manifest
        .put(&ManifestEntry {
            path: "Movies/Film/Film.mkv".to_owned(),
            entry_kind: ManifestEntryKind::Symlink,
            target_or_hash: Some("/somewhere".to_owned()),
            release_id: Some(1),
        })
        .await
        .expect("manifest row");

    for path in ["Movies%2FFilm%2FFilm.mkv", "secret.txt"] {
        let (status, _, _) = send(
            scratch.router.clone(),
            get(&format!("/api/library/image?path={path}")),
        )
        .await;
        assert_eq!(status, 404, "{path}");
    }
    let (status, _, _) = send(
        scratch.router,
        get("/api/library/image?path=..%2F..%2Fetc%2Fpasswd"),
    )
    .await;
    assert_eq!(status, 400);
}
