//! The daemon against a real inotify stream in a temporary tree.

use std::time::Duration;

use bakalibrary_engine::queue::ReleaseKey;
use bakalibrary_schema::{FileRole, MediaKind};
use bakalibrary_store::records::{
    FileRecord, MatchMethod, MatchRecord, ReleaseRecord, ReleaseState,
};
use bakalibrary_store::test_helpers;
use bakalibrary_watch::mapping::SourceRoot;
use bakalibrary_watch::{Daemon, Settings};
use serde_json::json;
use tokio::task::JoinHandle;

use crate::support::Scratch;

fn daemon(scratch: &Scratch, settings: Settings) -> JoinHandle<()> {
    let daemon = Daemon::new(
        scratch.store.clone(),
        scratch.queue.clone(),
        scratch.events.clone(),
        vec![SourceRoot::new(1, scratch.root.clone())],
        settings,
    )
    .expect("daemon");
    tokio::spawn(async move {
        daemon.run().await.expect("watcher runs");
    })
}

async fn wait_for_startup(scratch: &Scratch) {
    for _ in 0..200 {
        let events = scratch.store.events.recent(50).await.unwrap();
        if events.iter().any(|event| event.kind == "watch.rescan") {
            return;
        }
        tokio::time::sleep(Duration::from_millis(25)).await;
    }
    panic!("the startup rescan never published its event");
}

fn drain(scratch: &Scratch) {
    let _ = scratch
        .queue
        .take_ready(time::OffsetDateTime::now_utc(), time::Duration::ZERO);
}

/// Whether `key` is queued, with a settle window so short that any mark is
/// already due.
fn queued(scratch: &Scratch, key: &ReleaseKey) -> bool {
    scratch
        .queue
        .ready(time::OffsetDateTime::now_utc(), time::Duration::ZERO)
        .contains(key)
}

/// Whether `key` is queued with a settle window long enough that only a
/// close-after-write makes it due.
fn finished(scratch: &Scratch, key: &ReleaseKey) -> bool {
    scratch
        .queue
        .ready(time::OffsetDateTime::now_utc(), time::Duration::hours(1))
        .contains(key)
}

async fn wait_until(mut check: impl FnMut() -> bool) -> bool {
    for _ in 0..240 {
        if check() {
            return true;
        }
        tokio::time::sleep(Duration::from_millis(25)).await;
    }
    false
}

async fn seed_matched_release(scratch: &Scratch, old_file: &std::path::Path) {
    test_helpers::seed_release(
        &scratch.store,
        &ReleaseRecord {
            id: 10,
            root_id: 1,
            rel_path: "Old".to_owned(),
            state: ReleaseState::Matched,
            parsed: json!({}),
            last_scan_at: test_helpers::instant(0),
        },
    )
    .await
    .unwrap();
    let metadata = std::fs::metadata(old_file).unwrap();
    #[cfg(unix)]
    let inode = {
        use std::os::unix::fs::MetadataExt as _;
        i64::try_from(metadata.ino()).unwrap()
    };
    #[cfg(not(unix))]
    let inode = 0;
    test_helpers::seed_file(
        &scratch.store,
        &FileRecord {
            id: 100,
            release_id: 10,
            rel_path: "Old/Episode 1.mkv".to_owned(),
            inode,
            size: i64::try_from(metadata.len()).unwrap(),
            mtime: time::OffsetDateTime::from(metadata.modified().unwrap()),
            role: FileRole::Video,
            parsed: json!({}),
            video_id: None,
            episode_key: None,
            sidecar_name: None,
        },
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
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn a_write_followed_by_close_marks_the_release_finished() {
    let scratch = Scratch::new().await;
    scratch.touch("Show/Episode 1.mkv");
    let handle = daemon(&scratch, Scratch::settings());
    wait_for_startup(&scratch).await;
    drain(&scratch);

    std::fs::write(
        scratch.root.join("Show/Episode 1.mkv"),
        b"a finished episode",
    )
    .unwrap();

    let key = Scratch::key("Show");
    let due = wait_until(|| finished(&scratch, &key)).await;
    handle.abort();
    assert!(
        due,
        "a close-after-write must make the release due without the settle window"
    );
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn a_renamed_release_folder_keeps_its_match_and_is_queued() {
    let scratch = Scratch::new().await;
    let old_file = scratch.touch("Old/Episode 1.mkv");
    seed_matched_release(&scratch, &old_file).await;

    let handle = daemon(&scratch, Scratch::settings());
    wait_for_startup(&scratch).await;
    drain(&scratch);

    std::fs::rename(scratch.root.join("Old"), scratch.root.join("New")).unwrap();
    let mut moved = false;
    for _ in 0..240 {
        if scratch
            .store
            .releases
            .find(1, "New")
            .await
            .unwrap()
            .is_some()
        {
            moved = true;
            break;
        }
        tokio::time::sleep(Duration::from_millis(25)).await;
    }
    let queued_new = wait_until(|| queued(&scratch, &Scratch::key("New"))).await;
    handle.abort();

    assert!(moved, "the release row must follow the folder name");
    let release = scratch
        .store
        .releases
        .find(1, "New")
        .await
        .unwrap()
        .expect("moved release");
    assert_eq!(release.id, 10);
    assert!(scratch.store.matches.get(10).await.unwrap().is_some());
    let files = scratch.store.files.list(10).await.unwrap();
    assert_eq!(files[0].rel_path, "New/Episode 1.mkv");
    assert!(queued_new, "the new path must be queued for a scan");
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn a_new_empty_folder_is_queued() {
    let scratch = Scratch::new().await;
    let handle = daemon(&scratch, Scratch::settings());
    wait_for_startup(&scratch).await;
    drain(&scratch);

    std::fs::create_dir(scratch.root.join("Empty Show")).unwrap();
    let key = Scratch::key("Empty Show");
    let seen = wait_until(|| queued(&scratch, &key)).await;
    handle.abort();
    assert!(seen, "a folder create event must queue its release");
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn a_file_written_right_after_mkdir_is_still_found() {
    let scratch = Scratch::new().await;
    let handle = daemon(&scratch, Scratch::settings());
    wait_for_startup(&scratch).await;
    drain(&scratch);

    let folder = scratch.root.join("New Show");
    std::fs::create_dir(&folder).unwrap();
    std::fs::write(folder.join("Episode 1.mkv"), b"video").unwrap();

    let key = Scratch::key("New Show");
    let seen = wait_until(|| queued(&scratch, &key)).await;
    handle.abort();
    assert!(
        seen,
        "the create event of the folder must queue the release, \
         even when the file event races the new watch"
    );
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn the_periodic_timer_marks_a_release_the_store_knows_and_the_tree_lost() {
    let scratch = Scratch::new().await;
    let settings = Settings {
        debounce: Duration::from_millis(120),
        rescan_every: Some(Duration::from_millis(300)),
    };
    let handle = daemon(&scratch, settings);
    wait_for_startup(&scratch).await;
    drain(&scratch);

    test_helpers::seed_release(
        &scratch.store,
        &ReleaseRecord {
            id: 20,
            root_id: 1,
            rel_path: "Ghost".to_owned(),
            state: ReleaseState::Matched,
            parsed: json!({}),
            last_scan_at: test_helpers::instant(0),
        },
    )
    .await
    .unwrap();

    let key = Scratch::key("Ghost");
    let seen = wait_until(|| queued(&scratch, &key)).await;
    handle.abort();
    assert!(
        seen,
        "the periodic full rescan must compare the store with the tree"
    );
}
