//! Carrying a release, its match and its files across a folder rename.

use bakalibrary_engine::queue::ReleaseKey;
use bakalibrary_schema::{FileRole, MediaKind};
use bakalibrary_store::records::{
    FileRecord, MatchMethod, MatchRecord, ReleaseRecord, ReleaseState,
};
use bakalibrary_store::test_helpers;
use bakalibrary_watch::carry::carry_rename;
use bakalibrary_watch::mapping::SourceRoot;
use serde_json::json;
use std::os::unix::fs::MetadataExt;

use crate::support::Scratch;

async fn seed_release(scratch: &Scratch, rel_path: &str, files: &[FileRecord]) {
    test_helpers::seed_release(
        &scratch.store,
        &ReleaseRecord {
            id: 10,
            root_id: 1,
            rel_path: rel_path.to_owned(),
            state: ReleaseState::Matched,
            parsed: json!({}),
            last_scan_at: test_helpers::instant(0),
        },
    )
    .await
    .unwrap();
    for file in files {
        test_helpers::seed_file(&scratch.store, file).await.unwrap();
    }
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
}

fn file(rel_path: &str, path: &std::path::Path) -> FileRecord {
    let metadata = std::fs::metadata(path).unwrap();
    FileRecord {
        id: 100,
        release_id: 10,
        rel_path: rel_path.to_owned(),
        inode: i64::try_from(metadata.ino()).unwrap(),
        size: i64::try_from(metadata.len()).unwrap(),
        mtime: time::OffsetDateTime::from(metadata.modified().unwrap()),
        role: FileRole::Video,
        parsed: json!({}),
        video_id: None,
        episode_key: None,
        sidecar_name: None,
    }
}

fn root(scratch: &Scratch) -> Vec<SourceRoot> {
    vec![SourceRoot::new(1, scratch.root.clone())]
}

#[tokio::test]
async fn a_renamed_folder_keeps_its_release_match_and_files() {
    let scratch = Scratch::new().await;
    let old_file = scratch.touch("Old/Episode 1.mkv");
    seed_release(&scratch, "Old", &[file("Old/Episode 1.mkv", &old_file)]).await;
    std::fs::rename(scratch.root.join("Old"), scratch.root.join("New")).unwrap();

    let carried = carry_rename(
        &scratch.store,
        &root(&scratch),
        &ReleaseKey::new(1, "Old"),
        &ReleaseKey::new(1, "New"),
    )
    .await
    .unwrap();

    assert!(carried);
    let moved = scratch
        .store
        .releases
        .find(1, "New")
        .await
        .unwrap()
        .expect("the release moved");
    assert_eq!(moved.id, 10);
    assert!(scratch.store.matches.get(10).await.unwrap().is_some());
    let files = scratch.store.files.list(10).await.unwrap();
    assert_eq!(files[0].rel_path, "New/Episode 1.mkv");
    assert_eq!(
        files[0].inode,
        i64::try_from(
            std::fs::metadata(scratch.root.join("New/Episode 1.mkv"))
                .unwrap()
                .ino()
        )
        .unwrap()
    );
}

#[tokio::test]
async fn a_folder_that_replaced_the_old_one_is_not_carried() {
    let scratch = Scratch::new().await;
    let old_file = scratch.touch("Old/Episode 1.mkv");
    seed_release(&scratch, "Old", &[file("Old/Episode 1.mkv", &old_file)]).await;
    std::fs::remove_dir_all(scratch.root.join("Old")).unwrap();
    scratch.touch("New/Episode 1.mkv");

    let carried = carry_rename(
        &scratch.store,
        &root(&scratch),
        &ReleaseKey::new(1, "Old"),
        &ReleaseKey::new(1, "New"),
    )
    .await
    .unwrap();

    assert!(!carried);
    assert!(
        scratch
            .store
            .releases
            .find(1, "Old")
            .await
            .unwrap()
            .is_some()
    );
    assert!(
        scratch
            .store
            .releases
            .find(1, "New")
            .await
            .unwrap()
            .is_none()
    );
}

#[tokio::test]
async fn a_release_without_stored_files_still_carries_its_match() {
    let scratch = Scratch::new().await;
    scratch.folder("Old");
    seed_release(&scratch, "Old", &[]).await;
    std::fs::rename(scratch.root.join("Old"), scratch.root.join("New")).unwrap();

    let carried = carry_rename(
        &scratch.store,
        &root(&scratch),
        &ReleaseKey::new(1, "Old"),
        &ReleaseKey::new(1, "New"),
    )
    .await
    .unwrap();

    assert!(carried);
    assert!(scratch.store.matches.get(10).await.unwrap().is_some());
}

#[tokio::test]
async fn a_rename_across_roots_is_not_carried() {
    let scratch = Scratch::new().await;
    let old_file = scratch.touch("Old/Episode 1.mkv");
    seed_release(&scratch, "Old", &[file("Old/Episode 1.mkv", &old_file)]).await;

    let carried = carry_rename(
        &scratch.store,
        &root(&scratch),
        &ReleaseKey::new(1, "Old"),
        &ReleaseKey::new(2, "New"),
    )
    .await
    .unwrap();

    assert!(!carried);
}
