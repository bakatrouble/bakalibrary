//! The `FileRepo`: replacing a release's file set and linking sidecars.

use bakalibrary_schema::FileRole;
use bakalibrary_store::records::{FileScan, ReleaseRecord, ReleaseState};
use bakalibrary_store::test_helpers;
use serde_json::json;

use crate::fixtures::seed_root_and_release;
use crate::support::scratch;

fn file(rel_path: &str, role: FileRole, inode: u64) -> FileScan {
    FileScan {
        rel_path: rel_path.to_owned(),
        inode,
        size: 100,
        mtime: test_helpers::instant(1),
        role,
        parsed: json!({"name": rel_path}),
    }
}

#[tokio::test]
async fn replace_inserts_then_updates_in_place_and_drops_gone_paths() {
    let scratch = scratch().await;
    seed_root_and_release(&scratch.store, 10, "Anime/Show").await;
    let first = scratch
        .store
        .files
        .replace(
            10,
            &[
                file("Anime/Show/Show - 01.mkv", FileRole::Video, 1),
                file("Anime/Show/Show - 02.mkv", FileRole::Video, 2),
            ],
        )
        .await
        .unwrap();
    assert_eq!(first.len(), 2);
    let kept = first
        .iter()
        .find(|row| row.rel_path.ends_with("01.mkv"))
        .unwrap()
        .id;

    let second = scratch
        .store
        .files
        .replace(
            10,
            &[
                file("Anime/Show/Show - 01.mkv", FileRole::Video, 1),
                file("Anime/Show/Show - 03.mkv", FileRole::Video, 3),
            ],
        )
        .await
        .unwrap();
    assert_eq!(second.len(), 2);
    assert_eq!(
        second
            .iter()
            .find(|row| row.rel_path.ends_with("01.mkv"))
            .unwrap()
            .id,
        kept,
        "an unchanged path keeps its row id"
    );
    assert!(second.iter().all(|row| !row.rel_path.ends_with("02.mkv")));
    assert_eq!(second[1].rel_path, "Anime/Show/Show - 03.mkv");
}

#[tokio::test]
async fn link_sidecar_sets_the_video_and_jellyfin_name() {
    let scratch = scratch().await;
    seed_root_and_release(&scratch.store, 10, "Anime/Show").await;
    let rows = scratch
        .store
        .files
        .replace(
            10,
            &[
                file("Anime/Show/Show - 01.mkv", FileRole::Video, 1),
                file("Anime/Show/Show - 01.rus.ass", FileRole::Subtitle, 2),
            ],
        )
        .await
        .unwrap();
    let video = rows.iter().find(|row| row.role == FileRole::Video).unwrap();
    let sidecar = rows
        .iter()
        .find(|row| row.role == FileRole::Subtitle)
        .unwrap();
    scratch
        .store
        .files
        .link_sidecar(sidecar.id, Some(video.id), Some("Show - 01.rus.ass"))
        .await
        .unwrap();
    let stored = scratch.store.files.list(10).await.unwrap();
    let sidecar = stored
        .iter()
        .find(|row| row.role == FileRole::Subtitle)
        .unwrap();
    assert_eq!(sidecar.video_id, Some(video.id));
    assert_eq!(sidecar.sidecar_name.as_deref(), Some("Show - 01.rus.ass"));
}

#[tokio::test]
async fn replace_clears_a_previous_link() {
    let scratch = scratch().await;
    seed_root_and_release(&scratch.store, 10, "Anime/Show").await;
    let rows = scratch
        .store
        .files
        .replace(
            10,
            &[file("Anime/Show/Show - 01.rus.ass", FileRole::Subtitle, 2)],
        )
        .await
        .unwrap();
    scratch
        .store
        .files
        .link_sidecar(rows[0].id, None, Some("old"))
        .await
        .unwrap();
    let replaced = scratch
        .store
        .files
        .replace(
            10,
            &[file("Anime/Show/Show - 01.rus.ass", FileRole::Subtitle, 2)],
        )
        .await
        .unwrap();
    assert_eq!(replaced[0].id, rows[0].id);
    assert_eq!(replaced[0].video_id, None);
    assert_eq!(replaced[0].sidecar_name, None);
}

#[tokio::test]
async fn list_all_returns_every_release_in_id_order() {
    let scratch = scratch().await;
    seed_root_and_release(&scratch.store, 10, "Anime/Show").await;
    test_helpers::seed_release(
        &scratch.store,
        &ReleaseRecord {
            id: 11,
            root_id: 1,
            rel_path: "Anime/Other".to_owned(),
            state: ReleaseState::Matched,
            parsed: json!({}),
            last_scan_at: test_helpers::instant(0),
        },
    )
    .await
    .unwrap();
    scratch
        .store
        .files
        .replace(
            10,
            &[
                file("Anime/Show/Show - 01.mkv", FileRole::Video, 1),
                file("Anime/Show/Show - 01.ass", FileRole::Subtitle, 2),
            ],
        )
        .await
        .unwrap();
    scratch
        .store
        .files
        .replace(11, &[file("Anime/Other/movie.mkv", FileRole::Video, 3)])
        .await
        .unwrap();
    let rows = scratch.store.files.list_all().await.unwrap();
    assert_eq!(rows.len(), 3);
    assert_eq!(
        rows.iter().map(|row| row.release_id).collect::<Vec<_>>(),
        vec![10, 10, 11]
    );
}
