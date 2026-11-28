//! Foreign-key lifecycle: cascades remove what the release owned, and the
//! manifest and activity history stay behind with a null release.

use bakalibrary_store::records::{CleanupReason, TrashItemRecord, TrashState};
use bakalibrary_store::test_helpers;

use crate::fixtures::{matched, source_root};
use crate::support::scratch;

#[tokio::test]
async fn deleting_a_source_root_cascades_to_releases_files_and_matches() {
    let scratch = scratch().await;
    matched(&scratch.store).await;

    test_helpers::delete_source_root(&scratch.store, 1)
        .await
        .unwrap();

    assert_eq!(
        test_helpers::count_rows(&scratch.store, "release")
            .await
            .unwrap(),
        0
    );
    assert_eq!(
        test_helpers::count_rows(&scratch.store, "file")
            .await
            .unwrap(),
        0
    );
    assert_eq!(
        test_helpers::count_rows(&scratch.store, "match")
            .await
            .unwrap(),
        0
    );

    let path = "Shows/Westworld/Season 01/Westworld S01E01.mkv";
    let manifest = test_helpers::load_manifest_entry(&scratch.store, path)
        .await
        .unwrap()
        .unwrap();
    assert_eq!(
        manifest.release_id, None,
        "the manifest row survives for reconcile to remove"
    );
    let event = test_helpers::load_event(&scratch.store, 70)
        .await
        .unwrap()
        .unwrap();
    assert_eq!(event.release_id, None, "activity history survives");
}

#[tokio::test]
async fn deleting_a_video_orphans_its_sidecars() {
    let scratch = scratch().await;
    matched(&scratch.store).await;

    test_helpers::delete_file(&scratch.store, 100)
        .await
        .unwrap();

    let sidecar = test_helpers::load_file(&scratch.store, 101)
        .await
        .unwrap()
        .unwrap();
    assert_eq!(sidecar.video_id, None);
    assert_eq!(
        test_helpers::count_rows(&scratch.store, "file")
            .await
            .unwrap(),
        1
    );
}

#[tokio::test]
async fn deleting_a_release_keeps_manifest_and_history() {
    let scratch = scratch().await;
    matched(&scratch.store).await;

    test_helpers::delete_release(&scratch.store, 10)
        .await
        .unwrap();

    assert_eq!(
        test_helpers::count_rows(&scratch.store, "file")
            .await
            .unwrap(),
        0
    );
    assert_eq!(
        test_helpers::count_rows(&scratch.store, "release")
            .await
            .unwrap(),
        0
    );
    assert_eq!(
        test_helpers::count_rows(&scratch.store, "manifest")
            .await
            .unwrap(),
        1
    );
    assert_eq!(
        test_helpers::count_rows(&scratch.store, "event")
            .await
            .unwrap(),
        1
    );
    assert_eq!(
        test_helpers::count_rows(&scratch.store, "source_root")
            .await
            .unwrap(),
        1
    );
}

#[tokio::test]
async fn a_source_root_with_trash_history_cannot_be_deleted() {
    let scratch = scratch().await;
    test_helpers::seed_source_root(&scratch.store, &source_root(1))
        .await
        .unwrap();
    test_helpers::seed_trash_item(
        &scratch.store,
        &TrashItemRecord {
            id: 1,
            source_root_id: 1,
            original_rel_path: "Empty".to_owned(),
            trash_path: ".bakalibrary-trash/Empty".to_owned(),
            size: 0,
            file_count: 0,
            reason: CleanupReason::Empty,
            trashed_at: test_helpers::instant(6),
            purge_after: test_helpers::instant(6 + 30 * 24 * 3600),
            state: TrashState::Trashed,
        },
    )
    .await
    .unwrap();

    let err = test_helpers::delete_source_root(&scratch.store, 1)
        .await
        .expect_err("the trash item restricts the delete");

    assert!(err.to_string().contains("FOREIGN KEY"), "{err}");
    assert_eq!(
        test_helpers::count_rows(&scratch.store, "source_root")
            .await
            .unwrap(),
        1
    );
}
