//! Moving a release row when its folder is renamed.

use bakalibrary_schema::{FileRole, MediaKind};
use bakalibrary_store::records::{
    FileRecord, MatchMethod, MatchRecord, OverrideRecord, ReleaseState,
};
use bakalibrary_store::test_helpers;
use serde_json::json;

use crate::fixtures::{release, source_root};
use crate::support::scratch;

fn file(id: i64, rel_path: &str) -> FileRecord {
    FileRecord {
        id,
        release_id: 10,
        rel_path: rel_path.to_owned(),
        inode: 9000 + id,
        size: 1000,
        mtime: test_helpers::instant(1),
        role: FileRole::Video,
        parsed: json!({}),
        video_id: None,
        episode_key: None,
        sidecar_name: None,
    }
}

#[tokio::test]
async fn a_folder_move_keeps_the_release_id_match_files_and_override_key() {
    let scratch = scratch().await;
    test_helpers::seed_source_root(&scratch.store, &source_root(1))
        .await
        .unwrap();
    test_helpers::seed_release(&scratch.store, &release(10))
        .await
        .unwrap();
    test_helpers::seed_file(&scratch.store, &file(100, "Westworld.S01.1080p/S01E01.mkv"))
        .await
        .unwrap();
    test_helpers::seed_file(
        &scratch.store,
        &file(101, "Westworld.S01.1080p/S01E01.rus.srt"),
    )
    .await
    .unwrap();
    test_helpers::seed_match(
        &scratch.store,
        &MatchRecord {
            release_id: 10,
            provider: "tmdb".to_owned(),
            provider_id: "1396".to_owned(),
            kind: MediaKind::Show,
            season: Some(1),
            episode_offset: 0,
            score: Some(0.97),
            method: MatchMethod::Auto,
            candidates: json!([]),
            decided_at: test_helpers::instant(2),
        },
    )
    .await
    .unwrap();
    test_helpers::seed_override(
        &scratch.store,
        &OverrideRecord {
            id: 1,
            key: "Westworld.S01.1080p".to_owned(),
            payload: json!({"keep": true}),
            updated_at: test_helpers::instant(3),
        },
    )
    .await
    .unwrap();

    let moved = scratch
        .store
        .releases
        .move_to(1, "Westworld.S01.1080p", "Westworld/Season 1")
        .await
        .unwrap()
        .expect("the release moved");
    assert_eq!(moved.id, 10);
    assert_eq!(moved.rel_path, "Westworld/Season 1");
    assert_eq!(moved.state, ReleaseState::Matched);
    assert!(
        scratch
            .store
            .releases
            .find(1, "Westworld.S01.1080p")
            .await
            .unwrap()
            .is_none()
    );
    let files = scratch.store.files.list(10).await.unwrap();
    assert_eq!(files[0].rel_path, "Westworld/Season 1/S01E01.mkv");
    assert_eq!(files[1].rel_path, "Westworld/Season 1/S01E01.rus.srt");
    assert_eq!(files[0].inode, 9100);
    assert!(
        scratch.store.matches.get(10).await.unwrap().is_some(),
        "the match hangs off the release id, so it followed"
    );
    assert!(
        scratch
            .store
            .overrides
            .get("Westworld/Season 1")
            .await
            .unwrap()
            .is_some()
    );
    assert!(
        scratch
            .store
            .overrides
            .get("Westworld.S01.1080p")
            .await
            .unwrap()
            .is_none()
    );
}

#[tokio::test]
async fn a_move_is_refused_when_the_target_path_already_has_a_release() {
    let scratch = scratch().await;
    test_helpers::seed_source_root(&scratch.store, &source_root(1))
        .await
        .unwrap();
    test_helpers::seed_release(&scratch.store, &release(10))
        .await
        .unwrap();
    let mut other = release(11);
    other.rel_path = "Westworld/Season 1".to_owned();
    test_helpers::seed_release(&scratch.store, &other)
        .await
        .unwrap();

    let moved = scratch
        .store
        .releases
        .move_to(1, "Westworld.S01.1080p", "Westworld/Season 1")
        .await
        .unwrap();
    assert!(moved.is_none());
    assert!(
        scratch
            .store
            .releases
            .find(1, "Westworld.S01.1080p")
            .await
            .unwrap()
            .is_some()
    );
}

#[tokio::test]
async fn a_move_without_a_source_release_is_a_no_op() {
    let scratch = scratch().await;
    test_helpers::seed_source_root(&scratch.store, &source_root(1))
        .await
        .unwrap();
    let moved = scratch
        .store
        .releases
        .move_to(1, "Missing", "Renamed")
        .await
        .unwrap();
    assert!(moved.is_none());
    assert!(
        scratch
            .store
            .releases
            .find(1, "Renamed")
            .await
            .unwrap()
            .is_none()
    );
}

#[tokio::test]
async fn list_for_root_returns_only_that_roots_releases() {
    let scratch = scratch().await;
    test_helpers::seed_source_root(&scratch.store, &source_root(1))
        .await
        .unwrap();
    test_helpers::seed_source_root(&scratch.store, &source_root(2))
        .await
        .unwrap();
    test_helpers::seed_release(&scratch.store, &release(10))
        .await
        .unwrap();
    let mut second = release(11);
    second.root_id = 2;
    second.rel_path = "Other".to_owned();
    test_helpers::seed_release(&scratch.store, &second)
        .await
        .unwrap();

    let paths: Vec<String> = scratch
        .store
        .releases
        .list_for_root(1)
        .await
        .unwrap()
        .into_iter()
        .map(|release| release.rel_path)
        .collect();
    assert_eq!(paths, vec!["Westworld.S01.1080p".to_owned()]);
}
