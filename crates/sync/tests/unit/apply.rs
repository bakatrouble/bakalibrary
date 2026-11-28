//! Writing a plan to disk and updating the manifest.

use std::fs;
use std::os::unix::fs::symlink;

use bakalibrary_schema::{DesiredContent, DesiredEntry};
use bakalibrary_store::records::{ManifestEntry, ManifestEntryKind};
use bakalibrary_sync::{Action, ConflictReason, Contribution, Plan, apply, content_hash};

use crate::support::{Artwork, planned, scratch};

const POSTER: &str = "https://img.example/poster.jpg";

fn show(title: &str, target: &str) -> Vec<DesiredEntry> {
    let folder = format!("Shows/{title} [tmdbid-1]");
    vec![
        DesiredEntry::directory("Shows"),
        DesiredEntry::directory(&folder),
        DesiredEntry::nfo(
            format!("{folder}/tvshow.nfo"),
            format!("<title>{title}</title>"),
        ),
        DesiredEntry::symlink(format!("{folder}/{title} S01E01.mkv"), target),
    ]
}

fn with_poster(entries: &mut Vec<DesiredEntry>, folder: &str) {
    entries.push(DesiredEntry {
        path: format!("{folder}/poster.jpg"),
        content: DesiredContent::Image {
            url: POSTER.to_owned(),
        },
    });
}

async fn build(scratch: &crate::support::Scratch, contributions: &[Contribution]) -> Plan {
    let manifest = scratch.store.manifest.list().await.unwrap();
    Plan::build(
        &scratch.root,
        contributions,
        &manifest,
        &planned(&[10, 11]),
        &Artwork::one(POSTER, b"poster"),
    )
    .await
    .unwrap()
}

/// No temporary symlink or `NamedTempFile` is left next to the output.
fn assert_no_temporary_files(root: &std::path::Path) {
    let mut stack = vec![root.to_path_buf()];
    while let Some(path) = stack.pop() {
        let Ok(entries) = fs::read_dir(&path) else {
            continue;
        };
        for entry in entries {
            let entry = entry.unwrap();
            let name = entry.file_name();
            let name = name.to_string_lossy();
            assert!(
                !name.starts_with(".bakalibrary-link-") && !name.starts_with(".tmp"),
                "left behind {name}"
            );
            if entry.file_type().unwrap().is_dir() {
                stack.push(entry.path());
            }
        }
    }
}

#[tokio::test]
async fn apply_writes_links_nfos_images_and_manifest_rows() {
    let scratch = scratch().await;
    let mut entries = show("Show", "/data/media/Shows/Show/Show S01E01.mkv");
    with_poster(&mut entries, "Shows/Show [tmdbid-1]");
    let plan = build(&scratch, &[Contribution::release(10, entries)]).await;
    let applied = apply(&plan, &scratch.root, &scratch.store.manifest)
        .await
        .unwrap();

    assert_eq!(applied.written, 5);
    assert_eq!(applied.removed, 0);
    assert!(applied.conflicts.is_empty());
    let folder = scratch.root.join("Shows/Show [tmdbid-1]");
    assert_eq!(
        fs::read_link(folder.join("Show S01E01.mkv")).unwrap(),
        std::path::Path::new("/data/media/Shows/Show/Show S01E01.mkv")
    );
    assert_eq!(
        fs::read_to_string(folder.join("tvshow.nfo")).unwrap(),
        "<title>Show</title>"
    );
    assert_eq!(fs::read(folder.join("poster.jpg")).unwrap(), b"poster");

    let rows = scratch.store.manifest.list().await.unwrap();
    let paths: Vec<&str> = rows.iter().map(|row| row.path.as_str()).collect();
    assert_eq!(
        paths,
        [
            "Shows",
            "Shows/Show [tmdbid-1]",
            "Shows/Show [tmdbid-1]/Show S01E01.mkv",
            "Shows/Show [tmdbid-1]/poster.jpg",
            "Shows/Show [tmdbid-1]/tvshow.nfo",
        ]
    );
    assert!(rows.iter().all(|row| row.release_id == Some(10)));
    assert_no_temporary_files(&scratch.root);
}

#[tokio::test]
async fn a_second_plan_after_apply_is_empty() {
    let scratch = scratch().await;
    let entries = show("Show", "/data/media/Shows/Show/Show S01E01.mkv");
    let plan = build(&scratch, &[Contribution::release(10, entries.clone())]).await;
    apply(&plan, &scratch.root, &scratch.store.manifest)
        .await
        .unwrap();

    let second = build(&scratch, &[Contribution::release(10, entries)]).await;
    assert!(second.is_empty(), "{}", second.render());
    assert!(second.conflicts().is_empty());
}

#[tokio::test]
async fn retarget_replaces_the_symlink_and_the_row() {
    let scratch = scratch().await;
    let old = show("Show", "/data/media/Shows/Show/old.mkv");
    let plan = build(&scratch, &[Contribution::release(10, old)]).await;
    apply(&plan, &scratch.root, &scratch.store.manifest)
        .await
        .unwrap();

    let new = show("Show", "/data/media/Shows/Show/new.mkv");
    let plan = build(&scratch, &[Contribution::release(10, new)]).await;
    assert_eq!(plan.count(Action::Retarget), 1);
    apply(&plan, &scratch.root, &scratch.store.manifest)
        .await
        .unwrap();

    let link = scratch.root.join("Shows/Show [tmdbid-1]/Show S01E01.mkv");
    assert_eq!(
        fs::read_link(&link).unwrap(),
        std::path::Path::new("/data/media/Shows/Show/new.mkv")
    );
    let row = scratch
        .store
        .manifest
        .get("Shows/Show [tmdbid-1]/Show S01E01.mkv")
        .await
        .unwrap()
        .unwrap();
    assert_eq!(
        row.target_or_hash.as_deref(),
        Some("/data/media/Shows/Show/new.mkv")
    );
    assert_no_temporary_files(&scratch.root);
}

#[tokio::test]
async fn changed_nfo_and_artwork_are_rewritten() {
    let scratch = scratch().await;
    let mut first = show("Show", "/data/media/Shows/Show/Show S01E01.mkv");
    with_poster(&mut first, "Shows/Show [tmdbid-1]");
    let plan = build(&scratch, &[Contribution::release(10, first.clone())]).await;
    apply(&plan, &scratch.root, &scratch.store.manifest)
        .await
        .unwrap();

    let mut second = first;
    second[2] = DesiredEntry::nfo("Shows/Show [tmdbid-1]/tvshow.nfo", "<title>Renamed</title>");
    let mut artwork = std::collections::BTreeMap::new();
    artwork.insert(POSTER.to_owned(), b"new poster".to_vec());
    let manifest = scratch.store.manifest.list().await.unwrap();
    let plan = Plan::build(
        &scratch.root,
        &[Contribution::release(10, second)],
        &manifest,
        &planned(&[10, 11]),
        &Artwork(artwork),
    )
    .await
    .unwrap();
    assert_eq!(plan.count(Action::Retarget), 2);
    apply(&plan, &scratch.root, &scratch.store.manifest)
        .await
        .unwrap();

    let folder = scratch.root.join("Shows/Show [tmdbid-1]");
    assert_eq!(
        fs::read_to_string(folder.join("tvshow.nfo")).unwrap(),
        "<title>Renamed</title>"
    );
    assert_eq!(fs::read(folder.join("poster.jpg")).unwrap(), b"new poster");
    let image = scratch
        .store
        .manifest
        .get("Shows/Show [tmdbid-1]/poster.jpg")
        .await
        .unwrap()
        .unwrap();
    assert_eq!(
        image.target_or_hash.as_deref(),
        Some(content_hash(b"new poster").as_str())
    );
}

#[tokio::test]
async fn removing_a_release_deletes_its_paths_and_prunes_its_folders() {
    let scratch = scratch().await;
    let contributions = [
        Contribution::release(10, show("One", "/data/media/Shows/One/e.mkv")),
        Contribution::release(11, show("Two", "/data/media/Shows/Two/e.mkv")),
    ];
    let plan = build(&scratch, &contributions).await;
    apply(&plan, &scratch.root, &scratch.store.manifest)
        .await
        .unwrap();
    assert!(scratch.root.join("Shows/Two [tmdbid-1]").is_dir());

    let plan = build(&scratch, &[contributions[0].clone()]).await;
    assert_eq!(
        plan.operations()
            .iter()
            .filter(|operation| operation.action == Action::Remove)
            .count(),
        3,
        "the show folder, its NFO and its link"
    );
    let applied = apply(&plan, &scratch.root, &scratch.store.manifest)
        .await
        .unwrap();

    assert_eq!(applied.removed, 3);
    assert!(!scratch.root.join("Shows/Two [tmdbid-1]").exists());
    assert!(
        scratch
            .root
            .join("Shows/One [tmdbid-1]/tvshow.nfo")
            .is_file(),
        "the kept release is untouched"
    );
    let paths: Vec<String> = scratch
        .store
        .manifest
        .list()
        .await
        .unwrap()
        .into_iter()
        .map(|row| row.path)
        .collect();
    assert!(!paths.iter().any(|path| path.contains("Two")), "{paths:?}");
}

#[tokio::test]
async fn a_foreign_file_outside_the_manifest_survives() {
    let scratch = scratch().await;
    let foreign = scratch.root.join("Movies/Not Ours/file.mkv");
    fs::create_dir_all(foreign.parent().unwrap()).unwrap();
    fs::write(&foreign, b"keep me").unwrap();

    let plan = build(
        &scratch,
        &[Contribution::release(10, show("Show", "/x.mkv"))],
    )
    .await;
    apply(&plan, &scratch.root, &scratch.store.manifest)
        .await
        .unwrap();

    assert_eq!(fs::read(&foreign).unwrap(), b"keep me");
}

#[tokio::test]
async fn a_path_changed_after_planning_is_skipped() {
    let scratch = scratch().await;
    let entries = show("Show", "/data/media/Shows/Show/Show S01E01.mkv");
    let plan = build(&scratch, &[Contribution::release(10, entries)]).await;
    apply(&plan, &scratch.root, &scratch.store.manifest)
        .await
        .unwrap();

    let plan = build(&scratch, &[Contribution::release(10, Vec::new())]).await;
    assert_eq!(plan.count(Action::Remove), 4, "folder, NFO, link, Shows");
    let link = scratch.root.join("Shows/Show [tmdbid-1]/Show S01E01.mkv");
    fs::remove_file(&link).unwrap();
    symlink("/elsewhere.mkv", &link).unwrap();

    let applied = apply(&plan, &scratch.root, &scratch.store.manifest)
        .await
        .unwrap();
    assert!(
        applied
            .conflicts
            .iter()
            .any(|conflict| conflict.reason == ConflictReason::ChangedOnDisk),
        "{:?}",
        applied.conflicts
    );
    assert_eq!(
        fs::read_link(&link).unwrap(),
        std::path::Path::new("/elsewhere.mkv"),
        "the foreign replacement stays"
    );
    assert!(
        scratch
            .store
            .manifest
            .get("Shows/Show [tmdbid-1]/Show S01E01.mkv")
            .await
            .unwrap()
            .is_some(),
        "the row is kept for the next run"
    );
}

#[tokio::test]
async fn a_foreign_file_created_after_planning_is_not_overwritten() {
    let scratch = scratch().await;
    let entries = show("Show", "/data/media/Shows/Show/Show S01E01.mkv");
    let plan = build(&scratch, &[Contribution::release(10, entries)]).await;
    let nfo = scratch.root.join("Shows/Show [tmdbid-1]/tvshow.nfo");
    fs::create_dir_all(nfo.parent().unwrap()).unwrap();
    fs::write(&nfo, "<mine/>").unwrap();

    let applied = apply(&plan, &scratch.root, &scratch.store.manifest)
        .await
        .unwrap();

    assert!(
        applied
            .conflicts
            .iter()
            .any(|conflict| conflict.reason == ConflictReason::ForeignFile),
        "{:?}",
        applied.conflicts
    );
    assert_eq!(fs::read_to_string(&nfo).unwrap(), "<mine/>");
    assert!(
        scratch
            .store
            .manifest
            .get("Shows/Show [tmdbid-1]/tvshow.nfo")
            .await
            .unwrap()
            .is_none(),
        "a skipped path records nothing"
    );
}

#[tokio::test]
async fn a_non_empty_folder_is_not_pruned() {
    let scratch = scratch().await;
    let folder = scratch.root.join("Shows/Show [tmdbid-1]");
    fs::create_dir_all(&folder).unwrap();
    fs::write(folder.join("foreign.txt"), b"mine").unwrap();
    scratch
        .store
        .manifest
        .put(&ManifestEntry {
            path: "Shows/Show [tmdbid-1]".to_owned(),
            entry_kind: ManifestEntryKind::Dir,
            target_or_hash: None,
            release_id: Some(10),
        })
        .await
        .unwrap();

    let plan = build(&scratch, &[Contribution::release(10, Vec::new())]).await;
    let applied = apply(&plan, &scratch.root, &scratch.store.manifest)
        .await
        .unwrap();

    assert!(
        applied
            .conflicts
            .iter()
            .any(|conflict| conflict.reason == ConflictReason::NotEmpty)
    );
    assert!(folder.join("foreign.txt").is_file());
    assert!(
        scratch
            .store
            .manifest
            .get("Shows/Show [tmdbid-1]")
            .await
            .unwrap()
            .is_some()
    );
}

#[tokio::test]
async fn apply_creates_a_missing_output_root() {
    let scratch = scratch().await;
    assert!(!scratch.root.exists());
    let plan = build(
        &scratch,
        &[Contribution::release(10, show("Show", "/x.mkv"))],
    )
    .await;
    apply(&plan, &scratch.root, &scratch.store.manifest)
        .await
        .unwrap();
    assert!(scratch.root.is_dir());
}

#[tokio::test]
async fn a_vanished_path_only_drops_its_row() {
    let scratch = scratch().await;
    scratch
        .store
        .manifest
        .put(&ManifestEntry {
            path: "Shows/Gone/tvshow.nfo".to_owned(),
            entry_kind: ManifestEntryKind::Nfo,
            target_or_hash: Some("gone".to_owned()),
            release_id: Some(10),
        })
        .await
        .unwrap();

    let plan = build(&scratch, &[Contribution::release(10, Vec::new())]).await;
    assert_eq!(plan.count(Action::Remove), 1);
    let applied = apply(&plan, &scratch.root, &scratch.store.manifest)
        .await
        .unwrap();
    assert_eq!(applied.removed, 1);
    assert!(scratch.store.manifest.list().await.unwrap().is_empty());
}
