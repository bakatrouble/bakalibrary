//! The `ManifestRepo` and `SourceRootRepo`: owned output paths and the roots a
//! release's relative paths start from.

use bakalibrary_store::records::{ManifestEntry, ManifestEntryKind, ReleaseRecord, ReleaseState};
use bakalibrary_store::test_helpers;
use serde_json::json;

use crate::fixtures::source_root;
use crate::support::scratch;

fn entry(path: &str, release_id: Option<i64>) -> ManifestEntry {
    ManifestEntry {
        path: path.to_owned(),
        entry_kind: ManifestEntryKind::Symlink,
        target_or_hash: Some(format!("/data/media/{path}")),
        release_id,
    }
}

fn release(id: i64, rel_path: &str) -> ReleaseRecord {
    ReleaseRecord {
        id,
        root_id: 1,
        rel_path: rel_path.to_owned(),
        state: ReleaseState::Matched,
        parsed: json!({"titles": [rel_path]}),
        last_scan_at: test_helpers::instant(1),
    }
}

async fn seeded() -> crate::support::Scratch {
    let scratch = scratch().await;
    test_helpers::seed_source_root(&scratch.store, &source_root(1))
        .await
        .unwrap();
    for (id, path) in [(10, "Anime/Frieren"), (11, "Anime/Kaguya-sama")] {
        test_helpers::seed_release(&scratch.store, &release(id, path))
            .await
            .unwrap();
    }
    scratch
}

#[tokio::test]
async fn an_entry_round_trips() {
    let scratch = seeded().await;
    let manifest = entry("Shows/Show (2020) [tmdbid-1]/tvshow.nfo", Some(10));
    scratch.store.manifest.put(&manifest).await.unwrap();

    assert_eq!(
        scratch.store.manifest.get(&manifest.path).await.unwrap(),
        Some(manifest.clone())
    );
    assert_eq!(scratch.store.manifest.get("missing").await.unwrap(), None);
}

#[tokio::test]
async fn put_replaces_the_kind_target_and_owner() {
    let scratch = seeded().await;
    let old = ManifestEntry {
        path: "Movies/Film (1990) [tmdbid-9362]/poster.jpg".to_owned(),
        entry_kind: ManifestEntryKind::Image,
        target_or_hash: Some("old-hash".to_owned()),
        release_id: Some(10),
    };
    scratch.store.manifest.put(&old).await.unwrap();

    let new = ManifestEntry {
        entry_kind: ManifestEntryKind::Nfo,
        target_or_hash: Some("new-hash".to_owned()),
        release_id: Some(11),
        ..old.clone()
    };
    scratch.store.manifest.put(&new).await.unwrap();

    assert_eq!(
        scratch.store.manifest.get(&new.path).await.unwrap(),
        Some(new)
    );
    assert_eq!(
        test_helpers::count_rows(&scratch.store, "manifest")
            .await
            .unwrap(),
        1,
        "a path has one row"
    );
}

#[tokio::test]
async fn entries_are_listed_by_path_and_owner() {
    let scratch = seeded().await;
    for (path, owner) in [
        ("Shows/Zeta/tvshow.nfo", Some(10)),
        ("Shows/Alpha/tvshow.nfo", Some(10)),
        ("Shows/Alpha/Season 01/poster.jpg", Some(11)),
        (".fonts/Font-Regular-abcd.jpg", None),
    ] {
        scratch
            .store
            .manifest
            .put(&entry(path, owner))
            .await
            .unwrap();
    }

    let all: Vec<String> = scratch
        .store
        .manifest
        .list()
        .await
        .unwrap()
        .into_iter()
        .map(|row| row.path)
        .collect();
    assert_eq!(
        all,
        [
            ".fonts/Font-Regular-abcd.jpg",
            "Shows/Alpha/Season 01/poster.jpg",
            "Shows/Alpha/tvshow.nfo",
            "Shows/Zeta/tvshow.nfo",
        ]
    );

    let release: Vec<String> = scratch
        .store
        .manifest
        .list_for_release(10)
        .await
        .unwrap()
        .into_iter()
        .map(|row| row.path)
        .collect();
    assert_eq!(release, ["Shows/Alpha/tvshow.nfo", "Shows/Zeta/tvshow.nfo"]);

    let global: Vec<String> = scratch
        .store
        .manifest
        .list_global()
        .await
        .unwrap()
        .into_iter()
        .map(|row| row.path)
        .collect();
    assert_eq!(global, [".fonts/Font-Regular-abcd.jpg"]);
}

#[tokio::test]
async fn put_many_upserts_every_entry() {
    let scratch = seeded().await;
    let first = entry("Shows/A/tvshow.nfo", Some(10));
    scratch
        .store
        .manifest
        .put_many(&[first.clone(), entry("Shows/B/tvshow.nfo", Some(10))])
        .await
        .unwrap();

    let changed = ManifestEntry {
        entry_kind: ManifestEntryKind::Nfo,
        ..first
    };
    scratch
        .store
        .manifest
        .put_many(&[changed.clone(), entry("Shows/C/tvshow.nfo", Some(11))])
        .await
        .unwrap();

    assert_eq!(
        scratch.store.manifest.get(&changed.path).await.unwrap(),
        Some(changed)
    );
    assert_eq!(
        test_helpers::count_rows(&scratch.store, "manifest")
            .await
            .unwrap(),
        3
    );
}

#[tokio::test]
async fn put_many_accepts_an_empty_list() {
    let scratch = seeded().await;
    scratch.store.manifest.put_many(&[]).await.unwrap();
    assert_eq!(
        test_helpers::count_rows(&scratch.store, "manifest")
            .await
            .unwrap(),
        0
    );
}

#[tokio::test]
async fn delete_removes_only_the_named_paths() {
    let scratch = seeded().await;
    let a = entry("Shows/A/tvshow.nfo", Some(10));
    let b = entry("Shows/B/tvshow.nfo", Some(10));
    scratch
        .store
        .manifest
        .put_many(&[a.clone(), b.clone()])
        .await
        .unwrap();

    let deleted = scratch
        .store
        .manifest
        .delete(&[a.path.clone(), "not-there".to_owned()])
        .await
        .unwrap();
    assert_eq!(deleted, 1);
    assert_eq!(scratch.store.manifest.list().await.unwrap(), [b]);
    assert_eq!(scratch.store.manifest.delete(&[]).await.unwrap(), 0);
}

#[tokio::test]
async fn delete_for_release_keeps_the_other_rows() {
    let scratch = seeded().await;
    scratch
        .store
        .manifest
        .put_many(&[
            entry("Shows/A/tvshow.nfo", Some(10)),
            entry("Shows/B/tvshow.nfo", Some(11)),
            entry(".fonts/Font.jpg", None),
        ])
        .await
        .unwrap();

    assert_eq!(
        scratch.store.manifest.delete_for_release(10).await.unwrap(),
        1
    );
    let remaining: Vec<String> = scratch
        .store
        .manifest
        .list()
        .await
        .unwrap()
        .into_iter()
        .map(|row| row.path)
        .collect();
    assert_eq!(remaining, [".fonts/Font.jpg", "Shows/B/tvshow.nfo"]);
}

#[tokio::test]
async fn a_release_deletion_leaves_its_manifest_rows_unowned() {
    let scratch = seeded().await;
    scratch
        .store
        .manifest
        .put(&entry("Shows/A/tvshow.nfo", Some(10)))
        .await
        .unwrap();

    test_helpers::delete_release(&scratch.store, 10)
        .await
        .unwrap();

    let row = scratch.store.manifest.list().await.unwrap();
    assert_eq!(row.len(), 1, "the orphan row is kept for reconcile");
    assert_eq!(row[0].release_id, None);
}

#[tokio::test]
async fn source_roots_are_read_by_id_and_path_order() {
    let scratch = seeded().await;
    test_helpers::seed_source_root(&scratch.store, &source_root(2))
        .await
        .unwrap();

    assert_eq!(
        scratch.store.sources.get(1).await.unwrap(),
        Some(source_root(1))
    );
    assert_eq!(scratch.store.sources.get(99).await.unwrap(), None);
    let paths: Vec<String> = scratch
        .store
        .sources
        .list()
        .await
        .unwrap()
        .into_iter()
        .map(|row| row.path)
        .collect();
    assert_eq!(
        paths,
        ["/data/media/source-1", "/data/media/source-2"]
    );
}
