//! The review route over a scratch store: the effective rule travels with an
//! item, because a write replaces the whole payload.

use std::collections::BTreeMap;

use bakalibrary_schema::EpisodeKey;
use bakalibrary_store::records::{OverridePayload, ReleaseState};

use crate::support::{body_json, get, release, scratch, send};

#[tokio::test]
async fn the_review_queue_carries_the_effective_override() {
    let scratch = scratch().await;
    release(&scratch.store, 10, "Anime/A", ReleaseState::Review).await;
    let mut files = BTreeMap::new();
    files.insert("Anime/A/S01E01.mkv".to_owned(), EpisodeKey::new(2, 5));
    let mut sidecars = BTreeMap::new();
    sidecars.insert(
        "Anime/A/S01E01.rus.ass".to_owned(),
        "Anime/A/S01E02.mkv".to_owned(),
    );
    scratch
        .store
        .overrides
        .put(
            "Anime/A",
            &OverridePayload {
                files,
                sidecars,
                ..OverridePayload::default()
            },
            bakalibrary_store::test_helpers::instant(2),
        )
        .await
        .expect("override");

    let (status, _, body) = send(scratch.router, get("/api/review")).await;
    assert_eq!(status, 200);
    let queue = body_json(&body);
    let overrides = &queue["items"][0]["overrides"]["payload"];
    assert_eq!(overrides["files"]["Anime/A/S01E01.mkv"]["season"], 2);
    assert_eq!(overrides["files"]["Anime/A/S01E01.mkv"]["episode"], 5);
    assert_eq!(
        overrides["sidecars"]["Anime/A/S01E01.rus.ass"],
        "Anime/A/S01E02.mkv"
    );
}
