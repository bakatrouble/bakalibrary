//! Diffing the desired tree against the manifest.

use std::fs;

use bakalibrary_schema::DesiredContent;
use bakalibrary_schema::DesiredEntry;
use bakalibrary_store::records::{ManifestEntry, ManifestEntryKind};
use bakalibrary_sync::{Action, ConflictReason, Contribution, Plan, content_hash};

use crate::support::{Artwork, planned, scratch};

const POSTER: &str = "https://img.example/poster.jpg";

fn image(path: &str) -> DesiredEntry {
    DesiredEntry {
        path: path.to_owned(),
        content: DesiredContent::Image {
            url: POSTER.to_owned(),
        },
    }
}

fn nfo(path: &str, xml: &str) -> DesiredEntry {
    DesiredEntry::nfo(path, xml)
}

fn tree() -> Vec<DesiredEntry> {
    vec![
        DesiredEntry::directory("Shows"),
        DesiredEntry::directory("Shows/Film (1990) [tmdbid-9362]"),
        nfo("Shows/Film (1990) [tmdbid-9362]/movie.nfo", "<movie/>"),
        image("Shows/Film (1990) [tmdbid-9362]/poster.jpg"),
        DesiredEntry::symlink(
            "Shows/Film (1990) [tmdbid-9362]/Film (1990).mkv",
            "/data/media/Movies/Film/Film.mkv",
        ),
    ]
}

#[tokio::test]
async fn a_fresh_tree_plans_every_path_in_order() {
    let scratch = scratch().await;
    let artwork = Artwork::one(POSTER, b"poster");
    let plan = Plan::build(
        &scratch.root,
        &[Contribution::release(10, tree())],
        &[],
        &planned(&[10]),
        &artwork,
    )
    .await
    .unwrap();

    let operations: Vec<(Action, &str)> = plan
        .operations()
        .iter()
        .map(|operation| (operation.action, operation.path.as_str()))
        .collect();
    assert_eq!(
        operations,
        [
            (Action::Create, "Shows"),
            (Action::Create, "Shows/Film (1990) [tmdbid-9362]"),
            (
                Action::Create,
                "Shows/Film (1990) [tmdbid-9362]/Film (1990).mkv"
            ),
            (Action::Create, "Shows/Film (1990) [tmdbid-9362]/movie.nfo"),
            (Action::Create, "Shows/Film (1990) [tmdbid-9362]/poster.jpg"),
        ]
    );
    assert!(plan.conflicts().is_empty());
    let poster = plan
        .operations()
        .iter()
        .find(|operation| operation.path.ends_with("poster.jpg"))
        .expect("poster operation");
    assert_eq!(poster.kind, ManifestEntryKind::Image);
    assert_eq!(
        poster.target_or_hash.as_deref(),
        Some(content_hash(b"poster").as_str())
    );
}

#[tokio::test]
async fn an_unchanged_tree_plans_nothing() {
    let scratch = scratch().await;
    let entries = tree();
    let artwork = Artwork::one(POSTER, b"poster");
    let rows: Vec<ManifestEntry> = entries
        .iter()
        .map(|entry| match &entry.content {
            DesiredContent::Directory => ManifestEntry {
                path: entry.path.clone(),
                entry_kind: ManifestEntryKind::Dir,
                target_or_hash: None,
                release_id: Some(10),
            },
            DesiredContent::Symlink { target } => ManifestEntry {
                path: entry.path.clone(),
                entry_kind: ManifestEntryKind::Symlink,
                target_or_hash: Some(target.clone()),
                release_id: Some(10),
            },
            DesiredContent::Nfo { xml } => ManifestEntry {
                path: entry.path.clone(),
                entry_kind: ManifestEntryKind::Nfo,
                target_or_hash: Some(content_hash(xml.as_bytes())),
                release_id: Some(10),
            },
            DesiredContent::Image { .. } => ManifestEntry {
                path: entry.path.clone(),
                entry_kind: ManifestEntryKind::Image,
                target_or_hash: Some(content_hash(b"poster")),
                release_id: Some(10),
            },
        })
        .collect();
    for row in &rows {
        scratch.store.manifest.put(row).await.unwrap();
    }

    let plan = Plan::build(
        &scratch.root,
        &[Contribution::release(10, entries)],
        &rows,
        &planned(&[10]),
        &artwork,
    )
    .await
    .unwrap();
    assert!(plan.is_empty(), "{}", plan.render());
    assert!(plan.conflicts().is_empty());
}

#[tokio::test]
async fn a_foreign_file_is_never_overwritten() {
    let scratch = scratch().await;
    let foreign = scratch
        .root
        .join("Shows/Film (1990) [tmdbid-9362]/movie.nfo");
    fs::create_dir_all(foreign.parent().unwrap()).unwrap();
    fs::write(&foreign, "<other/>").unwrap();
    fs::create_dir_all(scratch.root.join("Shows")).unwrap();

    let plan = Plan::build(
        &scratch.root,
        &[Contribution::release(10, tree())],
        &[],
        &planned(&[10]),
        &Artwork::one(POSTER, b"poster"),
    )
    .await
    .unwrap();

    assert!(
        plan.operations()
            .iter()
            .all(|operation| !operation.path.ends_with("movie.nfo")),
        "the NFO is not planned"
    );
    assert!(plan.conflicts().iter().any(|conflict| {
        conflict.reason == ConflictReason::ForeignFile && conflict.path.ends_with("movie.nfo")
    }));
    assert_eq!(fs::read_to_string(&foreign).unwrap(), "<other/>");
}

#[tokio::test]
async fn a_row_of_an_unplanned_release_is_left_alone() {
    let scratch = scratch().await;
    let path = "Shows/Film (1990) [tmdbid-9362]/movie.nfo";
    let row = ManifestEntry {
        path: path.to_owned(),
        entry_kind: ManifestEntryKind::Nfo,
        target_or_hash: Some(content_hash(b"<old/>")),
        release_id: Some(11),
    };
    scratch.store.manifest.put(&row).await.unwrap();
    let gone = ManifestEntry {
        path: "Shows/Gone/tvshow.nfo".to_owned(),
        entry_kind: ManifestEntryKind::Nfo,
        target_or_hash: Some("old".to_owned()),
        release_id: Some(11),
    };
    scratch.store.manifest.put(&gone).await.unwrap();

    let plan = Plan::build(
        &scratch.root,
        &[Contribution::release(10, vec![nfo(path, "<new/>")])],
        &[row, gone.clone()],
        &planned(&[10]),
        &Artwork::empty(),
    )
    .await
    .unwrap();

    assert!(plan.operations().is_empty());
    assert!(
        plan.conflicts().iter().any(|conflict| {
            conflict.reason == ConflictReason::ForeignOwner { owner: Some(11) }
        })
    );
}

#[tokio::test]
async fn two_releases_wanting_one_path_with_different_content_block_it() {
    let scratch = scratch().await;
    let path = "Shows/Show/tvshow.nfo";
    let existing = ManifestEntry {
        path: path.to_owned(),
        entry_kind: ManifestEntryKind::Nfo,
        target_or_hash: Some(content_hash(b"<current/>")),
        release_id: Some(10),
    };
    scratch.store.manifest.put(&existing).await.unwrap();

    let plan = Plan::build(
        &scratch.root,
        &[
            Contribution::release(10, vec![nfo(path, "<one/>")]),
            Contribution::release(11, vec![nfo(path, "<two/>")]),
        ],
        std::slice::from_ref(&existing),
        &planned(&[10, 11]),
        &Artwork::empty(),
    )
    .await
    .unwrap();

    assert!(plan.operations().is_empty(), "neither copy is written");
    assert!(
        plan.conflicts()
            .iter()
            .any(|conflict| conflict.reason == ConflictReason::DuplicatePath)
    );
    assert_eq!(
        scratch.store.manifest.get(path).await.unwrap(),
        Some(existing)
    );
}

#[tokio::test]
async fn identical_shared_paths_collapse_into_one_write() {
    let scratch = scratch().await;
    let plan = Plan::build(
        &scratch.root,
        &[
            Contribution::release(10, vec![nfo("Shows/Show/tvshow.nfo", "<same/>")]),
            Contribution::release(11, vec![nfo("Shows/Show/tvshow.nfo", "<same/>")]),
        ],
        &[],
        &planned(&[10, 11]),
        &Artwork::empty(),
    )
    .await
    .unwrap();

    assert_eq!(plan.operations().len(), 1);
    assert_eq!(plan.operations()[0].owner, Some(10));
}

#[tokio::test]
async fn unsafe_paths_and_targets_are_conflicts() {
    let scratch = scratch().await;
    let entries = vec![
        DesiredEntry::directory("../escape"),
        DesiredEntry::directory("/absolute"),
        DesiredEntry::directory("Shows//double"),
        DesiredEntry::symlink("Shows/link.mkv", "relative/path.mkv"),
    ];
    let plan = Plan::build(
        &scratch.root,
        &[Contribution::release(10, entries)],
        &[],
        &planned(&[10]),
        &Artwork::empty(),
    )
    .await
    .unwrap();

    assert!(plan.operations().is_empty());
    assert_eq!(plan.conflicts().len(), 4);
    assert!(plan.conflicts().iter().any(|conflict| {
        conflict.reason == ConflictReason::UnsafeTarget && conflict.path == "Shows/link.mkv"
    }));
}

#[tokio::test]
async fn an_existing_folder_is_adopted() {
    let scratch = scratch().await;
    fs::create_dir_all(scratch.root.join("Shows")).unwrap();
    let plan = Plan::build(
        &scratch.root,
        &[Contribution::release(
            10,
            vec![DesiredEntry::directory("Shows")],
        )],
        &[],
        &planned(&[10]),
        &Artwork::empty(),
    )
    .await
    .unwrap();

    assert_eq!(
        plan.operations().len(),
        1,
        "the existing folder is recorded"
    );
}

#[tokio::test]
async fn removals_are_deepest_first() {
    let scratch = scratch().await;
    let rows = [
        ManifestEntry {
            path: "Shows/Show".to_owned(),
            entry_kind: ManifestEntryKind::Dir,
            target_or_hash: None,
            release_id: Some(10),
        },
        ManifestEntry {
            path: "Shows/Show/Season 01".to_owned(),
            entry_kind: ManifestEntryKind::Dir,
            target_or_hash: None,
            release_id: Some(10),
        },
    ];
    let plan = Plan::build(
        &scratch.root,
        &[Contribution::release(10, Vec::new())],
        &rows,
        &planned(&[10]),
        &Artwork::empty(),
    )
    .await
    .unwrap();

    let paths: Vec<&str> = plan
        .operations()
        .iter()
        .map(|operation| operation.path.as_str())
        .collect();
    assert_eq!(paths, ["Shows/Show/Season 01", "Shows/Show"]);
    assert!(
        plan.operations()
            .iter()
            .all(|operation| operation.action == Action::Remove)
    );
}

#[tokio::test]
async fn a_file_changed_on_disk_is_not_removed() {
    let scratch = scratch().await;
    let path = "Shows/Show/tvshow.nfo";
    let abs = scratch.root.join(path);
    fs::create_dir_all(abs.parent().unwrap()).unwrap();
    fs::write(&abs, "<edited/>").unwrap();
    let row = ManifestEntry {
        path: path.to_owned(),
        entry_kind: ManifestEntryKind::Nfo,
        target_or_hash: Some(content_hash(b"<original/>")),
        release_id: Some(10),
    };

    let plan = Plan::build(
        &scratch.root,
        &[Contribution::release(10, Vec::new())],
        &[row],
        &planned(&[10]),
        &Artwork::empty(),
    )
    .await
    .unwrap();

    assert!(plan.is_empty());
    assert!(
        plan.conflicts()
            .iter()
            .any(|conflict| conflict.reason == ConflictReason::ChangedOnDisk)
    );
    assert_eq!(fs::read_to_string(&abs).unwrap(), "<edited/>");
}

#[tokio::test]
async fn an_orphan_or_global_row_is_removed_when_no_one_wants_it() {
    let scratch = scratch().await;
    let rows = [
        ManifestEntry {
            path: "Shows/Gone/tvshow.nfo".to_owned(),
            entry_kind: ManifestEntryKind::Nfo,
            target_or_hash: Some("orphan".to_owned()),
            release_id: None,
        },
        ManifestEntry {
            path: ".fonts/Unused.ttf".to_owned(),
            entry_kind: ManifestEntryKind::Symlink,
            target_or_hash: Some("/data/media/fonts/Unused.ttf".to_owned()),
            release_id: None,
        },
    ];
    let plan = Plan::build(
        &scratch.root,
        &[Contribution::release(10, Vec::new())],
        &rows,
        &planned(&[10]),
        &Artwork::empty(),
    )
    .await
    .unwrap();

    assert_eq!(plan.count(Action::Remove), 2);
}

#[tokio::test]
async fn missing_artwork_fails_the_plan() {
    let scratch = scratch().await;
    let error = Plan::build(
        &scratch.root,
        &[Contribution::release(10, vec![image("Shows/poster.jpg")])],
        &[],
        &planned(&[10]),
        &Artwork::empty(),
    )
    .await
    .unwrap_err();

    assert!(matches!(error, bakalibrary_sync::SyncError::Artwork { .. }));
}

#[tokio::test]
async fn a_relative_root_is_refused() {
    let error = Plan::build(
        std::path::Path::new("library"),
        &[],
        &[],
        &planned(&[]),
        &Artwork::empty(),
    )
    .await
    .unwrap_err();
    assert!(matches!(error, bakalibrary_sync::SyncError::Root { .. }));
}

#[tokio::test]
async fn the_dry_run_text_lists_operations_and_conflicts() {
    let scratch = scratch().await;
    fs::create_dir_all(scratch.root.join("Shows/Film (1990) [tmdbid-9362]")).unwrap();
    fs::write(
        scratch
            .root
            .join("Shows/Film (1990) [tmdbid-9362]/movie.nfo"),
        "<old/>",
    )
    .unwrap();
    let plan = Plan::build(
        &scratch.root,
        &[Contribution::release(10, tree())],
        &[],
        &planned(&[10]),
        &Artwork::one(POSTER, b"poster"),
    )
    .await
    .unwrap();

    let text = plan.render();
    assert!(text.starts_with("4 operations: 4 create, 0 retarget, 0 remove"));
    assert!(text.contains("create symlink Shows/Film (1990) [tmdbid-9362]/Film (1990).mkv -> /data/media/Movies/Film/Film.mkv"));
    assert!(text.contains("1 conflict"));
    assert!(text.contains("conflict Shows/Film (1990) [tmdbid-9362]/movie.nfo"));
}
