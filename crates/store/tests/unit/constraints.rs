//! Unique keys and foreign keys: duplicates are refused and an unknown parent
//! is refused before it can become a dangling row.

use bakalibrary_schema::{FileRole, MediaKind};
use bakalibrary_store::records::{
    FileRecord, ManifestEntry, ManifestEntryKind, MatchMethod, MatchRecord, OverrideRecord,
    ReleaseRecord, SourceRootRecord,
};
use bakalibrary_store::test_helpers;
use serde_json::json;

use crate::fixtures::{file, matched, meta_record, release, source_root};
use crate::support::scratch;

#[tokio::test]
async fn duplicate_source_root_path_is_rejected() {
    let scratch = scratch().await;
    test_helpers::seed_source_root(&scratch.store, &source_root(1))
        .await
        .unwrap();

    let err = test_helpers::seed_source_root(
        &scratch.store,
        &SourceRootRecord {
            id: 2,
            ..source_root(1)
        },
    )
    .await
    .expect_err("the path is unique");

    assert!(err.to_string().contains("UNIQUE"), "{err}");
}

#[tokio::test]
async fn duplicate_release_path_in_one_root_is_rejected() {
    let scratch = scratch().await;
    test_helpers::seed_source_root(&scratch.store, &source_root(1))
        .await
        .unwrap();
    test_helpers::seed_release(&scratch.store, &release(10))
        .await
        .unwrap();

    let err = test_helpers::seed_release(
        &scratch.store,
        &ReleaseRecord {
            id: 11,
            ..release(10)
        },
    )
    .await
    .expect_err("(root_id, rel_path) is unique");

    assert!(err.to_string().contains("UNIQUE"), "{err}");
}

#[tokio::test]
async fn duplicate_file_path_in_one_release_is_rejected() {
    let scratch = scratch().await;
    test_helpers::seed_source_root(&scratch.store, &source_root(1))
        .await
        .unwrap();
    test_helpers::seed_release(&scratch.store, &release(10))
        .await
        .unwrap();
    test_helpers::seed_file(&scratch.store, &file(100, FileRole::Video, None))
        .await
        .unwrap();

    let err = test_helpers::seed_file(
        &scratch.store,
        &FileRecord {
            id: 101,
            role: FileRole::Image,
            ..file(100, FileRole::Video, None)
        },
    )
    .await
    .expect_err("(release_id, rel_path) is unique");

    assert!(err.to_string().contains("UNIQUE"), "{err}");
}

#[tokio::test]
async fn a_file_under_an_unknown_release_is_rejected() {
    let scratch = scratch().await;

    let err = test_helpers::seed_file(&scratch.store, &file(100, FileRole::Video, None))
        .await
        .expect_err("the release foreign key fails");

    assert!(err.to_string().contains("FOREIGN KEY"), "{err}");
}

#[tokio::test]
async fn a_sidecar_under_an_unknown_video_is_rejected() {
    let scratch = scratch().await;
    test_helpers::seed_source_root(&scratch.store, &source_root(1))
        .await
        .unwrap();
    test_helpers::seed_release(&scratch.store, &release(10))
        .await
        .unwrap();

    let err = test_helpers::seed_file(&scratch.store, &file(101, FileRole::Subtitle, Some(999)))
        .await
        .expect_err("the video foreign key fails");

    assert!(err.to_string().contains("FOREIGN KEY"), "{err}");
}

#[tokio::test]
async fn a_release_has_at_most_one_match_and_one_manifest_path() {
    let scratch = scratch().await;
    matched(&scratch.store).await;

    let err = test_helpers::seed_match(
        &scratch.store,
        &MatchRecord {
            release_id: 10,
            provider: "anilist".to_owned(),
            provider_id: "1".to_owned(),
            kind: MediaKind::Anime,
            season: None,
            episode_offset: 0,
            score: None,
            method: MatchMethod::Override,
            candidates: json!([]),
            decided_at: test_helpers::instant(4),
        },
    )
    .await
    .expect_err("release_id is the primary key");
    assert!(err.to_string().contains("UNIQUE"), "{err}");

    let err = test_helpers::seed_manifest_entry(
        &scratch.store,
        &ManifestEntry {
            path: "Shows/Westworld/Season 01/Westworld S01E01.mkv".to_owned(),
            entry_kind: ManifestEntryKind::Nfo,
            target_or_hash: Some("hash".to_owned()),
            release_id: None,
        },
    )
    .await
    .expect_err("path is the primary key");
    assert!(err.to_string().contains("UNIQUE"), "{err}");
}

#[tokio::test]
async fn a_cached_provider_record_is_unique_per_provider_id_and_kind() {
    let scratch = scratch().await;
    test_helpers::seed_meta_record(&scratch.store, &meta_record(MediaKind::Show))
        .await
        .unwrap();

    let err = test_helpers::seed_meta_record(&scratch.store, &meta_record(MediaKind::Show))
        .await
        .expect_err("(provider, provider_id, kind) is the primary key");

    assert!(err.to_string().contains("UNIQUE"), "{err}");
}

#[tokio::test]
async fn an_override_key_is_unique() {
    let scratch = scratch().await;
    let record = OverrideRecord {
        id: 1,
        key: "Shows/Westworld*".to_owned(),
        payload: json!({"ignore": true}),
        updated_at: test_helpers::instant(5),
    };
    test_helpers::seed_override(&scratch.store, &record)
        .await
        .unwrap();

    let err = test_helpers::seed_override(&scratch.store, &OverrideRecord { id: 2, ..record })
        .await
        .expect_err("key is unique");

    assert!(err.to_string().contains("UNIQUE"), "{err}");
}
