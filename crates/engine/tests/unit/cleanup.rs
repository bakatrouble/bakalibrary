//! Video-less folder cleanup: the golden corpus list, the safety checks at
//! action time, the trash round trip, the probe and the timed purge.

use std::path::{Path, PathBuf};
use std::sync::Arc;

use async_trait::async_trait;
use bakalibrary_engine::pipeline::CatalogError;
use bakalibrary_engine::{
    Catalog, CleanupError, CleanupKind, CleanupSettings, Engine, ProviderBudget,
};
use bakalibrary_matcher::candidate::Candidate;
use bakalibrary_schema::MediaKind;
use bakalibrary_store::records::{CleanupReason, OverridePayload, TrashItemRecord, TrashState};
use bakalibrary_store::test_helpers;
use serde_json::json;
use time::{Duration, OffsetDateTime};

use crate::support::{NoArtwork, root, scratch};

/// A catalog that never answers; cleanup needs no provider.
struct NoCatalog;

#[async_trait]
impl Catalog for NoCatalog {
    async fn budgets(&self) -> Vec<ProviderBudget> {
        Vec::new()
    }

    async fn search_anilist(&self, _query: &str) -> Result<Vec<Candidate>, CatalogError> {
        Err(CatalogError::Missing("no provider in this test".to_owned()))
    }

    async fn anilist_media(
        &self,
        _id: i32,
    ) -> Result<Option<bakalibrary_providers::anilist::Media>, CatalogError> {
        Ok(None)
    }

    async fn search_tmdb(
        &self,
        _kind: MediaKind,
        _query: &str,
        _year: Option<i32>,
    ) -> Result<Vec<Candidate>, CatalogError> {
        Err(CatalogError::Missing("no provider in this test".to_owned()))
    }

    async fn warm(&self, _candidate: &Candidate) -> Result<(), CatalogError> {
        Ok(())
    }
}

fn engine(scratch: &crate::support::Scratch, settings: CleanupSettings) -> Engine {
    Engine::new(
        scratch.store.clone(),
        Arc::new(NoCatalog),
        Arc::new(NoArtwork),
        crate::support::config(&scratch.output),
    )
    .with_cleanup(settings)
}

fn settings(scratch: &crate::support::Scratch, enabled: bool) -> CleanupSettings {
    let trash = scratch.torrents.parent().unwrap().join("trash");
    CleanupSettings::new(enabled, trash, Duration::ZERO, Duration::days(30))
}

fn touch(root: &Path, rel: &str) -> PathBuf {
    let path = root.join(rel);
    std::fs::create_dir_all(path.parent().unwrap()).unwrap();
    std::fs::write(&path, b"data").unwrap();
    path
}

/// Rebuild the media host corpus (paths only) under `base`.
fn build_corpus(base: &Path) {
    let fixture =
        Path::new(env!("CARGO_MANIFEST_DIR")).join("../scan/tests/fixtures/sample-tree.txt");
    let text = std::fs::read_to_string(fixture).expect("corpus fixture");
    for line in text.lines() {
        if line.is_empty() || line.starts_with('#') {
            continue;
        }
        let mut columns = line.split('\t');
        let kind = columns.next().expect("kind");
        columns.next().expect("size");
        let rel = columns.next().expect("path");
        let path = base.join(rel);
        if kind == "d" {
            std::fs::create_dir_all(path).unwrap();
        } else {
            std::fs::create_dir_all(path.parent().unwrap()).unwrap();
            std::fs::File::create(path).unwrap();
        }
    }
}

#[tokio::test]
async fn the_corpus_lists_exactly_the_six_video_less_folders() {
    let scratch = scratch().await;
    build_corpus(&scratch.torrents);
    for (id, name) in [(2, "Anime"), (3, "Movies"), (4, "Series")] {
        root(&scratch.store, id, &scratch.torrents.join(name)).await;
    }
    let engine = engine(&scratch, settings(&scratch, true));

    let list = engine
        .cleanup(OffsetDateTime::now_utc())
        .await
        .expect("cleanup list");

    let folders: Vec<(&str, CleanupReason)> = list
        .rows
        .iter()
        .filter(|row| row.kind == CleanupKind::Folder)
        .map(|row| (row.rel_path.as_str(), row.reason))
        .collect();
    assert_eq!(
        folders,
        vec![
            ("Bishounen Tanteidan", CleanupReason::SidecarsOnly),
            (
                "Welcome to the NHK [DVDRip 1280x720 x264 FLAC]",
                CleanupReason::SidecarsOnly
            ),
            ("[VCB-Studio] Paprika", CleanupReason::SidecarsOnly),
            (
                "How.to.Sell.Drugs.Online.Fast.S01.1080p.WEB-DL",
                CleanupReason::SidecarsOnly
            ),
            (
                "How.to.Sell.Drugs.Online.Fast.S03.1080p.WEB-DL.Rus.Eng",
                CleanupReason::SidecarsOnly
            ),
            ("Westworld (Season 1) 1080p WEBRip", CleanupReason::Empty),
        ]
    );
    assert!(
        list.rows
            .iter()
            .all(|row| row.rel_path != "The.Boy.and.the.Heron.2023.1080p.WEB-DL.Leviafilm.srt"),
        "a loose .srt beside its loose video is not offered"
    );
    for loose in ["key.pem", "cert.pem"] {
        let row = list
            .rows
            .iter()
            .find(|row| row.rel_path == loose)
            .unwrap_or_else(|| panic!("{loose} is shown"));
        assert!(!row.selectable, "{loose} can never be selected");
    }
    let parts = list
        .rows
        .iter()
        .find(|row| {
            Path::new(&row.rel_path)
                .extension()
                .and_then(|extension| extension.to_str())
                .is_some_and(|extension| extension.eq_ignore_ascii_case("parts"))
        })
        .expect("the hidden .parts file is shown");
    assert!(!parts.selectable);
}

#[tokio::test]
async fn a_recent_folder_waits_for_the_minimum_age() {
    let scratch = scratch().await;
    touch(&scratch.torrents, "Show/Episode.srt");
    let mut slow = settings(&scratch, true);
    slow.min_age = Duration::hours(24);
    let slow_engine = engine(&scratch, slow);

    assert!(
        slow_engine
            .cleanup(OffsetDateTime::now_utc())
            .await
            .expect("list")
            .rows
            .is_empty()
    );

    let fast = settings(&scratch, true);
    let fast_engine = engine(&scratch, fast);
    assert_eq!(
        fast_engine
            .cleanup(OffsetDateTime::now_utc())
            .await
            .expect("list")
            .rows
            .len(),
        1
    );
}

#[tokio::test]
async fn a_partial_marker_hides_the_folder() {
    let scratch = scratch().await;
    touch(&scratch.torrents, "Show/Episode.srt");
    touch(&scratch.torrents, "Show/Episode.mkv.parts");
    let engine = engine(&scratch, settings(&scratch, true));

    assert!(
        engine
            .cleanup(OffsetDateTime::now_utc())
            .await
            .expect("list")
            .rows
            .is_empty()
    );
}

#[tokio::test]
async fn an_extra_video_keeps_a_folder_out_of_the_list() {
    let scratch = scratch().await;
    touch(&scratch.torrents, "Show/NC/creditless.mkv");
    let engine = engine(&scratch, settings(&scratch, true));

    assert!(
        engine
            .cleanup(OffsetDateTime::now_utc())
            .await
            .expect("list")
            .rows
            .is_empty()
    );
}

#[tokio::test]
async fn a_keep_override_hides_the_folder() {
    let scratch = scratch().await;
    touch(&scratch.torrents, "Show/Episode.srt");
    scratch
        .store
        .overrides
        .put(
            "Show",
            &OverridePayload {
                keep: true,
                ..OverridePayload::default()
            },
            OffsetDateTime::now_utc(),
        )
        .await
        .unwrap();
    let engine = engine(&scratch, settings(&scratch, true));

    assert!(
        engine
            .cleanup(OffsetDateTime::now_utc())
            .await
            .expect("list")
            .rows
            .is_empty()
    );
}

#[tokio::test]
async fn trash_and_restore_round_trip_one_folder() {
    let scratch = scratch().await;
    touch(&scratch.torrents, "Show/Episode.srt");
    let engine = engine(&scratch, settings(&scratch, true));
    let now = OffsetDateTime::now_utc();
    let list = engine.cleanup(now).await.expect("list");
    let row = list.rows.first().expect("one row").clone();

    let outcome = engine
        .trash(
            &[bakalibrary_engine::TrashRequest {
                root_id: row.root_id,
                rel_path: row.rel_path.clone(),
                fingerprint: row.fingerprint.clone(),
            }],
            Some("alice"),
            now,
        )
        .await
        .expect("trash");

    assert!(outcome.refused.is_empty());
    assert_eq!(outcome.trashed.len(), 1);
    let item = &outcome.trashed[0];
    assert!(!scratch.torrents.join("Show").exists());
    assert!(Path::new(&item.trash_path).is_dir());
    assert_eq!(item.size, 4);
    assert_eq!(item.file_count, 1);
    assert_eq!(item.state, TrashState::Trashed);

    let events = scratch.store.events.recent(10).await.unwrap();
    let event = events.iter().find(|event| event.kind == "cleanup.trashed");
    assert_eq!(event.unwrap().payload["actor"], json!("alice"));

    let restored = engine
        .restore_trash(item.id, Some("alice"), now)
        .await
        .expect("restore");
    assert_eq!(restored.state, TrashState::Restored);
    assert!(scratch.torrents.join("Show/Episode.srt").is_file());
    assert!(
        engine
            .cleanup(now)
            .await
            .unwrap()
            .rows
            .iter()
            .any(|row| row.rel_path == "Show")
    );
}

#[tokio::test]
async fn a_loose_orphan_subtitle_moves_and_comes_back() {
    let scratch = scratch().await;
    touch(&scratch.torrents, "orphan.srt");
    let engine = engine(&scratch, settings(&scratch, true));
    let now = OffsetDateTime::now_utc();
    let list = engine.cleanup(now).await.expect("list");
    let row = list
        .rows
        .iter()
        .find(|row| row.rel_path == "orphan.srt")
        .expect("the loose sidecar is offered");
    assert!(row.selectable);
    assert_eq!(row.kind, CleanupKind::Loose);

    let outcome = engine
        .trash(
            &[bakalibrary_engine::TrashRequest {
                root_id: row.root_id,
                rel_path: row.rel_path.clone(),
                fingerprint: row.fingerprint.clone(),
            }],
            None,
            now,
        )
        .await
        .expect("trash");
    assert_eq!(outcome.trashed.len(), 1);
    assert_eq!(outcome.trashed[0].file_count, 1);
    assert!(!scratch.torrents.join("orphan.srt").exists());

    engine
        .restore_trash(outcome.trashed[0].id, None, now)
        .await
        .expect("restore");
    assert!(scratch.torrents.join("orphan.srt").is_file());
}

#[tokio::test]
async fn a_video_added_after_listing_refuses_that_folder() {
    let scratch = scratch().await;
    touch(&scratch.torrents, "Show/Episode.srt");
    let engine = engine(&scratch, settings(&scratch, true));
    let now = OffsetDateTime::now_utc();
    let row = engine.cleanup(now).await.unwrap().rows.remove(0);
    touch(&scratch.torrents, "Show/Episode.mkv");

    let outcome = engine
        .trash(
            &[bakalibrary_engine::TrashRequest {
                root_id: row.root_id,
                rel_path: row.rel_path.clone(),
                fingerprint: row.fingerprint.clone(),
            }],
            None,
            now,
        )
        .await
        .expect("trash");

    assert!(outcome.trashed.is_empty());
    assert_eq!(outcome.refused.len(), 1);
    assert!(
        outcome.refused[0].reason.contains("video"),
        "{}",
        outcome.refused[0].reason
    );
    assert!(scratch.torrents.join("Show/Episode.mkv").is_file());
    assert!(engine.cleanup(now).await.unwrap().rows.is_empty());
}

#[tokio::test]
async fn a_changed_fingerprint_refuses_the_folder() {
    let scratch = scratch().await;
    touch(&scratch.torrents, "Show/Episode.srt");
    let engine = engine(&scratch, settings(&scratch, true));
    let now = OffsetDateTime::now_utc();
    let row = engine.cleanup(now).await.unwrap().rows.remove(0);
    touch(&scratch.torrents, "Show/Extra.srt");

    let outcome = engine
        .trash(
            &[bakalibrary_engine::TrashRequest {
                root_id: row.root_id,
                rel_path: row.rel_path,
                fingerprint: row.fingerprint,
            }],
            None,
            now,
        )
        .await
        .expect("trash");

    assert!(outcome.trashed.is_empty());
    assert!(
        outcome.refused[0].reason.contains("changed"),
        "{}",
        outcome.refused[0].reason
    );
}

#[tokio::test]
async fn paths_outside_the_root_and_symlinks_are_refused() {
    let scratch = scratch().await;
    touch(&scratch.torrents, "Show/Episode.srt");
    let outside = scratch.torrents.parent().unwrap().join("outside");
    std::fs::create_dir_all(&outside).unwrap();
    std::os::unix::fs::symlink(&outside, scratch.torrents.join("Link")).unwrap();
    let engine = engine(&scratch, settings(&scratch, true));
    let now = OffsetDateTime::now_utc();
    let row = engine.cleanup(now).await.unwrap().rows.remove(0);

    let requests = [
        ("../outside", "parent traversal"),
        ("Show/Episode.srt", "a nested path"),
        ("/etc", "an absolute path"),
        ("Link", "a symlink at the top"),
    ];
    for (rel_path, why) in requests {
        let outcome = engine
            .trash(
                &[bakalibrary_engine::TrashRequest {
                    root_id: row.root_id,
                    rel_path: rel_path.to_owned(),
                    fingerprint: row.fingerprint.clone(),
                }],
                None,
                now,
            )
            .await
            .expect("trash");
        assert!(outcome.trashed.is_empty(), "{why} must not move");
        assert_eq!(outcome.refused.len(), 1, "{why}");
    }
    assert!(outside.is_dir());
    assert!(scratch.torrents.join("Show/Episode.srt").is_file());
}

#[tokio::test]
async fn the_probe_turns_cleanup_off_when_the_trash_cannot_be_reached() {
    let scratch = scratch().await;
    std::fs::write(scratch.torrents.parent().unwrap().join("file"), b"x").unwrap();
    let unreachable = scratch.torrents.parent().unwrap().join("file/trash");

    let error = bakalibrary_engine::cleanup::probe::probe(&scratch.torrents, &unreachable)
        .expect_err("a file cannot hold the trash folder");
    assert!(error.to_string().contains("trash"), "{error}");
}

#[tokio::test]
async fn the_purge_removes_only_items_past_their_date() {
    let scratch = scratch().await;
    let trash = settings(&scratch, true).trash_dir;
    std::fs::create_dir_all(&trash).unwrap();
    let now = test_helpers::instant(1_000);
    let mut ids = Vec::new();
    for (name, purge_after) in [("past", 500), ("future", 1_500)] {
        let folder = trash.join(name);
        std::fs::create_dir_all(folder.join("inner")).unwrap();
        std::fs::write(folder.join("inner/file.srt"), b"data").unwrap();
        let item = scratch
            .store
            .trash
            .insert(&TrashItemRecord {
                id: 0,
                source_root_id: 1,
                original_rel_path: name.to_owned(),
                trash_path: folder.display().to_string(),
                size: 4,
                file_count: 1,
                reason: CleanupReason::SidecarsOnly,
                trashed_at: test_helpers::instant(0),
                purge_after: test_helpers::instant(purge_after),
                state: TrashState::Trashed,
            })
            .await
            .unwrap();
        ids.push((name, item.id, folder));
    }
    let engine = engine(&scratch, settings(&scratch, true));

    let purged = engine.purge_trash(now).await.expect("purge");
    assert_eq!(purged, 1);
    assert!(!ids[0].2.exists());
    assert!(ids[1].2.exists());
    assert_eq!(
        scratch
            .store
            .trash
            .get(ids[0].1)
            .await
            .unwrap()
            .unwrap()
            .state,
        TrashState::Purged
    );
    assert_eq!(
        scratch
            .store
            .trash
            .get(ids[1].1)
            .await
            .unwrap()
            .unwrap()
            .state,
        TrashState::Trashed
    );
}

#[tokio::test]
async fn actions_are_refused_when_cleanup_is_off() {
    let scratch = scratch().await;
    touch(&scratch.torrents, "Show/Episode.srt");
    let engine = engine(&scratch, settings(&scratch, false));
    let now = OffsetDateTime::now_utc();
    let list = engine.cleanup(now).await.expect("the list is still built");
    assert!(!list.enabled);
    let row = list.rows.first().expect("a row");

    let error = engine
        .trash(
            &[bakalibrary_engine::TrashRequest {
                root_id: row.root_id,
                rel_path: row.rel_path.clone(),
                fingerprint: row.fingerprint.clone(),
            }],
            None,
            now,
        )
        .await
        .expect_err("cleanup is off");
    assert!(matches!(
        error,
        bakalibrary_engine::EngineError::Cleanup(CleanupError::Disabled)
    ));
}

#[tokio::test]
async fn restoring_over_a_new_path_is_refused() {
    let scratch = scratch().await;
    touch(&scratch.torrents, "Show/Episode.srt");
    let engine = engine(&scratch, settings(&scratch, true));
    let now = OffsetDateTime::now_utc();
    let row = engine.cleanup(now).await.unwrap().rows.remove(0);
    let item = engine
        .trash(
            &[bakalibrary_engine::TrashRequest {
                root_id: row.root_id,
                rel_path: row.rel_path.clone(),
                fingerprint: row.fingerprint,
            }],
            None,
            now,
        )
        .await
        .unwrap()
        .trashed
        .remove(0);
    touch(&scratch.torrents, "Show/new.srt");

    let error = engine
        .restore_trash(item.id, None, now)
        .await
        .expect_err("the original path is occupied");
    assert!(
        matches!(
            error,
            bakalibrary_engine::EngineError::Cleanup(CleanupError::Occupied { .. })
        ),
        "{error}"
    );
}
