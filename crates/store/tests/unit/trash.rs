//! The cleanup trash repo: insert, read, list, due and state moves.

use bakalibrary_store::records::{CleanupReason, TrashItemRecord, TrashState};
use bakalibrary_store::test_helpers;

use crate::fixtures::source_root;
use crate::support::scratch;

fn item(id: i64, purge_after: time::OffsetDateTime) -> TrashItemRecord {
    TrashItemRecord {
        id,
        source_root_id: 1,
        original_rel_path: "Anime/Bishounen Tanteidan".to_owned(),
        trash_path: "/data/media/.bakalibrary-trash/1-abc".to_owned(),
        size: 1_234,
        file_count: 24,
        reason: CleanupReason::SidecarsOnly,
        trashed_at: test_helpers::instant(0),
        purge_after,
        state: TrashState::Trashed,
    }
}

#[tokio::test]
async fn an_insert_returns_the_row_with_its_id() {
    let scratch = scratch().await;
    test_helpers::seed_source_root(&scratch.store, &source_root(1))
        .await
        .unwrap();

    let stored = scratch
        .store
        .trash
        .insert(&TrashItemRecord {
            id: 99,
            ..item(99, test_helpers::instant(30 * 24 * 3600))
        })
        .await
        .expect("insert");

    assert_ne!(stored.id, 99, "the store owns the id");
    assert_eq!(stored.original_rel_path, "Anime/Bishounen Tanteidan");
    assert_eq!(stored.file_count, 24);
    assert_eq!(stored.reason, CleanupReason::SidecarsOnly);
    assert_eq!(stored.state, TrashState::Trashed);
    assert_eq!(
        scratch.store.trash.get(stored.id).await.unwrap(),
        Some(stored)
    );
}

#[tokio::test]
async fn an_item_needs_its_source_root() {
    let scratch = scratch().await;

    let error = scratch
        .store
        .trash
        .insert(&item(1, test_helpers::instant(10)))
        .await
        .expect_err("the root foreign key fails");

    assert!(error.to_string().contains("FOREIGN KEY"), "{error}");
}

#[tokio::test]
async fn the_list_is_filtered_by_state_and_ordered_by_time() {
    let scratch = scratch().await;
    test_helpers::seed_source_root(&scratch.store, &source_root(1))
        .await
        .unwrap();
    for (at, path) in [(20, "old"), (10, "new")] {
        scratch
            .store
            .trash
            .insert(&TrashItemRecord {
                original_rel_path: path.to_owned(),
                trashed_at: test_helpers::instant(at),
                ..item(0, test_helpers::instant(100))
            })
            .await
            .unwrap();
    }
    scratch
        .store
        .trash
        .insert(&TrashItemRecord {
            original_rel_path: "gone".to_owned(),
            state: TrashState::Restored,
            ..item(0, test_helpers::instant(100))
        })
        .await
        .unwrap();

    let trashed = scratch.store.trash.list(TrashState::Trashed).await.unwrap();
    assert_eq!(
        trashed
            .iter()
            .map(|item| item.original_rel_path.as_str())
            .collect::<Vec<_>>(),
        vec!["new", "old"]
    );
    let restored = scratch
        .store
        .trash
        .list(TrashState::Restored)
        .await
        .unwrap();
    assert_eq!(restored.len(), 1);
    assert_eq!(restored[0].original_rel_path, "gone");
}

#[tokio::test]
async fn only_items_past_their_date_are_due() {
    let scratch = scratch().await;
    test_helpers::seed_source_root(&scratch.store, &source_root(1))
        .await
        .unwrap();
    for (name, purge_after) in [("past", 5), ("now", 10), ("future", 11)] {
        scratch
            .store
            .trash
            .insert(&TrashItemRecord {
                original_rel_path: name.to_owned(),
                trashed_at: test_helpers::instant(0),
                purge_after: test_helpers::instant(purge_after),
                ..item(0, test_helpers::instant(purge_after))
            })
            .await
            .unwrap();
    }
    // A restored row whose date passed is history, not due.
    scratch
        .store
        .trash
        .insert(&TrashItemRecord {
            original_rel_path: "restored".to_owned(),
            state: TrashState::Restored,
            purge_after: test_helpers::instant(0),
            ..item(0, test_helpers::instant(0))
        })
        .await
        .unwrap();

    let due = scratch
        .store
        .trash
        .due(test_helpers::instant(10))
        .await
        .unwrap();

    assert_eq!(
        due.iter()
            .map(|item| item.original_rel_path.as_str())
            .collect::<Vec<_>>(),
        vec!["past", "now"]
    );
}

#[tokio::test]
async fn a_state_move_returns_the_row_and_an_unknown_id_fails() {
    let scratch = scratch().await;
    test_helpers::seed_source_root(&scratch.store, &source_root(1))
        .await
        .unwrap();
    let stored = scratch
        .store
        .trash
        .insert(&item(0, test_helpers::instant(10)))
        .await
        .unwrap();

    let restored = scratch
        .store
        .trash
        .set_state(stored.id, TrashState::Restored)
        .await
        .expect("restore");
    assert_eq!(restored.state, TrashState::Restored);
    assert_eq!(restored.id, stored.id);

    let error = scratch
        .store
        .trash
        .set_state(9_999, TrashState::Purged)
        .await
        .expect_err("no row");
    assert!(
        matches!(
            error,
            bakalibrary_store::StoreError::MissingTrashItem { id: 9_999 }
        ),
        "{error}"
    );
}

#[tokio::test]
async fn a_root_with_a_trash_item_cannot_be_deleted() {
    let scratch = scratch().await;
    test_helpers::seed_source_root(&scratch.store, &source_root(1))
        .await
        .unwrap();
    scratch
        .store
        .trash
        .insert(&item(0, test_helpers::instant(10)))
        .await
        .unwrap();

    let error = test_helpers::delete_source_root(&scratch.store, 1)
        .await
        .expect_err("the trash row restricts the delete");

    assert!(error.to_string().contains("FOREIGN KEY"), "{error}");
}
