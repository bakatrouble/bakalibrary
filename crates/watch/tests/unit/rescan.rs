//! The full rescan compares stored snapshots with the tree.

use std::path::Path;

use bakalibrary_scan::Scanner;
use bakalibrary_store::records::{FileRecord, ReleaseRecord, ReleaseState, SourceRootRecord};
use bakalibrary_store::test_helpers;
use bakalibrary_watch::changed_releases;
use bakalibrary_watch::mapping::SourceRoot;
use serde_json::json;

use crate::support::Scratch;

/// Seed one release row per top-level entry and one file row per scan result,
/// using the scan's own snapshots.
async fn seed_store_from_tree(scratch: &Scratch) {
    let scan = Scanner::new(&scratch.root).scan().expect("scan tree");
    let mut next_file = 100;
    for (index, release) in scan.releases.iter().enumerate() {
        let release_id = i64::try_from(index).unwrap() + 1;
        test_helpers::seed_release(
            &scratch.store,
            &ReleaseRecord {
                id: release_id,
                root_id: 1,
                rel_path: release.rel_path.clone(),
                state: ReleaseState::Matched,
                parsed: json!({}),
                last_scan_at: test_helpers::instant(0),
            },
        )
        .await
        .unwrap();
        for file in &release.files {
            test_helpers::seed_file(
                &scratch.store,
                &FileRecord {
                    id: next_file,
                    release_id,
                    rel_path: file.rel_path.clone(),
                    inode: i64::try_from(file.snapshot.inode).unwrap(),
                    size: i64::try_from(file.snapshot.size).unwrap(),
                    mtime: file.snapshot.mtime,
                    role: file.role,
                    parsed: json!({}),
                    video_id: None,
                    episode_key: None,
                    sidecar_name: None,
                },
            )
            .await
            .unwrap();
            next_file += 1;
        }
    }
}

fn root(scratch: &Scratch) -> SourceRoot {
    SourceRoot::new(1, scratch.root.clone())
}

async fn changed(scratch: &Scratch) -> Vec<String> {
    changed_releases(&scratch.store, &root(scratch))
        .await
        .unwrap()
        .into_iter()
        .map(|key| key.rel_path)
        .collect()
}

#[tokio::test]
async fn an_unchanged_tree_reports_nothing() {
    let scratch = Scratch::new().await;
    scratch.touch("Show/Episode 1.mkv");
    scratch.touch("Show/Episode 1.rus.srt");
    seed_store_from_tree(&scratch).await;
    assert!(changed(&scratch).await.is_empty());
}

#[tokio::test]
async fn a_grown_file_marks_its_release() {
    let scratch = Scratch::new().await;
    scratch.touch("Show/Episode 1.mkv");
    seed_store_from_tree(&scratch).await;
    std::fs::write(scratch.root.join("Show/Episode 1.mkv"), b"a longer video").unwrap();
    assert_eq!(changed(&scratch).await, vec!["Show".to_owned()]);
}

#[tokio::test]
async fn a_new_file_marks_its_release() {
    let scratch = Scratch::new().await;
    scratch.touch("Show/Episode 1.mkv");
    seed_store_from_tree(&scratch).await;
    scratch.touch("Show/Episode 2.mkv");
    assert_eq!(changed(&scratch).await, vec!["Show".to_owned()]);
}

#[tokio::test]
async fn a_new_release_without_a_row_is_reported() {
    let scratch = Scratch::new().await;
    seed_store_from_tree(&scratch).await;
    scratch.touch("New Show/Episode 1.mkv");
    assert_eq!(changed(&scratch).await, vec!["New Show".to_owned()]);
}

#[tokio::test]
async fn a_stored_release_whose_folder_is_gone_is_reported() {
    let scratch = Scratch::new().await;
    scratch.touch("Gone/Episode 1.mkv");
    seed_store_from_tree(&scratch).await;
    std::fs::remove_dir_all(scratch.root.join("Gone")).unwrap();
    assert_eq!(changed(&scratch).await, vec!["Gone".to_owned()]);
}

#[tokio::test]
async fn a_missing_root_keeps_its_stored_releases() {
    let scratch = Scratch::new().await;
    scratch.touch("Show/Episode 1.mkv");
    seed_store_from_tree(&scratch).await;
    std::fs::remove_dir_all(&scratch.root).unwrap();
    assert!(
        changed(&scratch).await.is_empty(),
        "a dismounted root must not empty the library"
    );
}

#[tokio::test]
async fn a_loose_video_file_change_is_reported() {
    let scratch = Scratch::new().await;
    scratch.touch("Film.mkv");
    seed_store_from_tree(&scratch).await;
    std::fs::write(scratch.root.join("Film.mkv"), b"a longer film").unwrap();
    assert_eq!(changed(&scratch).await, vec!["Film.mkv".to_owned()]);
}

#[test]
fn a_source_root_record_converts_to_a_watched_root() {
    let root = SourceRoot::from(SourceRootRecord {
        id: 3,
        path: "/data/media/Anime".to_owned(),
        kind_hint: "anime".to_owned(),
    });
    assert_eq!(root.id, 3);
    assert_eq!(root.path, Path::new("/data/media/Anime"));
}
