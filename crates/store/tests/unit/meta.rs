//! The `MetaRepo`: a keyed upsert over the provider metadata cache.

use bakalibrary_schema::MediaKind;
use bakalibrary_store::records::MetaRecord;
use bakalibrary_store::test_helpers;
use serde_json::json;

use crate::support::scratch;

fn record(kind: MediaKind, payload: serde_json::Value, fetched_secs: i64) -> MetaRecord {
    MetaRecord {
        provider: "anilist".to_owned(),
        provider_id: "154587".to_owned(),
        kind,
        payload,
        fetched_at: test_helpers::instant(fetched_secs),
        refresh_after: test_helpers::instant(fetched_secs + 86_400),
    }
}

#[tokio::test]
async fn put_then_get_round_trips_the_record() {
    let scratch = scratch().await;
    let stored = record(MediaKind::Anime, json!({"id": 154_587}), 10);

    scratch.store.meta.put(&stored).await.unwrap();
    let loaded = scratch
        .store
        .meta
        .get("anilist", "154587", MediaKind::Anime)
        .await
        .unwrap();

    assert_eq!(loaded, Some(stored));
}

#[tokio::test]
async fn put_replaces_the_payload_and_both_timestamps() {
    let scratch = scratch().await;
    let first = record(MediaKind::Anime, json!({"episodes": 28}), 10);
    let second = record(
        MediaKind::Anime,
        json!({"episodes": 28, "status": "FINISHED"}),
        20,
    );
    scratch.store.meta.put(&first).await.unwrap();
    scratch.store.meta.put(&second).await.unwrap();

    let loaded = scratch
        .store
        .meta
        .get("anilist", "154587", MediaKind::Anime)
        .await
        .unwrap();

    assert_eq!(loaded, Some(second));
    let rows = test_helpers::count_rows(&scratch.store, "meta_record")
        .await
        .unwrap();
    assert_eq!(rows, 1, "the upsert must not add a second row");
}

#[tokio::test]
async fn the_key_includes_the_media_kind() {
    let scratch = scratch().await;
    let anime = record(MediaKind::Anime, json!({"id": 154_587}), 10);
    let movie = record(MediaKind::Movie, json!({"id": 154_587}), 10);
    scratch.store.meta.put(&anime).await.unwrap();
    scratch.store.meta.put(&movie).await.unwrap();

    assert_eq!(
        scratch
            .store
            .meta
            .get("anilist", "154587", MediaKind::Anime)
            .await
            .unwrap(),
        Some(anime)
    );
    assert_eq!(
        scratch
            .store
            .meta
            .get("anilist", "154587", MediaKind::Movie)
            .await
            .unwrap(),
        Some(movie)
    );
}

#[tokio::test]
async fn an_unknown_key_is_none() {
    let scratch = scratch().await;
    assert_eq!(
        scratch
            .store
            .meta
            .get("anilist", "1", MediaKind::Anime)
            .await
            .unwrap(),
        None
    );
}
