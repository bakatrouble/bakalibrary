//! Event classification, without a live inotify stream.

use notify::event::{AccessKind, AccessMode, CreateKind, DataChange, Flag, ModifyKind, RenameMode};
use notify::{Event, EventKind};

use bakalibrary_watch::mapping::SourceRoot;
use bakalibrary_watch::{Mapper, RescanReason, Router, Signal};

use crate::support::{Scratch, event};

fn router(scratch: &Scratch) -> Router {
    Router::new(Mapper::new(vec![SourceRoot::new(1, scratch.root.clone())]))
}

#[test]
fn a_modify_maps_to_the_release_folder() {
    let scratch = block_on(Scratch::new());
    scratch.touch("Show/Episode 1.mkv");
    let path = scratch.root.join("Show/Episode 1.mkv");
    let signals = router(&scratch)
        .signals(&event(
            EventKind::Modify(ModifyKind::Data(DataChange::Any)),
            &path,
        ))
        .unwrap();
    assert_eq!(
        signals,
        vec![Signal::Dirty {
            key: Scratch::key("Show"),
            finished: false
        }]
    );
}

#[test]
fn a_close_after_write_marks_the_release_finished() {
    let scratch = block_on(Scratch::new());
    scratch.touch("Show/Episode 1.mkv");
    let path = scratch.root.join("Show/Episode 1.mkv");
    let signals = router(&scratch)
        .signals(&event(
            EventKind::Access(AccessKind::Close(AccessMode::Write)),
            &path,
        ))
        .unwrap();
    assert_eq!(
        signals,
        vec![Signal::Dirty {
            key: Scratch::key("Show"),
            finished: true
        }]
    );
}

#[test]
fn an_overflow_flag_requests_a_full_rescan() {
    let scratch = block_on(Scratch::new());
    let flagged = Event::new(EventKind::Other).set_flag(Flag::Rescan);
    let signals = router(&scratch).signals(&flagged).unwrap();
    assert_eq!(signals, vec![Signal::Rescan(RescanReason::Overflow)]);
}

#[test]
fn a_folder_rename_carries_the_release() {
    let scratch = block_on(Scratch::new());
    scratch.touch("Old/Episode 1.mkv");
    std::fs::rename(scratch.root.join("Old"), scratch.root.join("New")).unwrap();
    let renamed = Event::new(EventKind::Modify(ModifyKind::Name(RenameMode::Both)))
        .add_path(scratch.root.join("Old"))
        .add_path(scratch.root.join("New"));
    let signals = router(&scratch).signals(&renamed).unwrap();
    assert_eq!(
        signals,
        vec![Signal::Renamed {
            from: Scratch::key("Old"),
            to: Scratch::key("New"),
            carry: true
        }]
    );
}

#[test]
fn a_file_rename_inside_a_release_is_a_plain_change() {
    let scratch = block_on(Scratch::new());
    scratch.touch("Show/Episode 1.mkv");
    std::fs::rename(
        scratch.root.join("Show/Episode 1.mkv"),
        scratch.root.join("Show/Episode 2.mkv"),
    )
    .unwrap();
    let renamed = Event::new(EventKind::Modify(ModifyKind::Name(RenameMode::Both)))
        .add_path(scratch.root.join("Show/Episode 1.mkv"))
        .add_path(scratch.root.join("Show/Episode 2.mkv"));
    let signals = router(&scratch).signals(&renamed).unwrap();
    assert_eq!(
        signals,
        vec![Signal::Dirty {
            key: Scratch::key("Show"),
            finished: false
        }]
    );
}

#[test]
fn a_new_folder_gets_a_watch_and_a_rescan() {
    let scratch = block_on(Scratch::new());
    let folder = scratch.root.join("New Show");
    std::fs::create_dir(&folder).unwrap();
    let signals = router(&scratch)
        .signals(&event(EventKind::Create(CreateKind::Folder), &folder))
        .unwrap();
    assert_eq!(
        signals,
        vec![Signal::NewDirectory {
            path: folder,
            key: Scratch::key("New Show")
        }]
    );
}

#[test]
fn events_in_the_ignored_output_root_map_to_nothing() {
    let scratch = block_on(Scratch::new());
    scratch.touch(".library/Movies/Film.mkv");
    let path = scratch.root.join(".library/Movies/Film.mkv");
    let signals = router(&scratch)
        .signals(&event(
            EventKind::Modify(ModifyKind::Data(DataChange::Any)),
            &path,
        ))
        .unwrap();
    assert!(signals.is_empty());
}

#[test]
fn a_loose_sidecar_maps_to_its_video() {
    let scratch = block_on(Scratch::new());
    scratch.touch("Film.mkv");
    scratch.touch("Film.rus.srt");
    let path = scratch.root.join("Film.rus.srt");
    let signals = router(&scratch)
        .signals(&event(
            EventKind::Modify(ModifyKind::Data(DataChange::Any)),
            &path,
        ))
        .unwrap();
    assert_eq!(
        signals,
        vec![Signal::Dirty {
            key: Scratch::key("Film.mkv"),
            finished: false
        }]
    );
}

/// Run a future on a current-thread runtime, for the tests that only need the
/// scratch setup.
fn block_on<F: std::future::Future>(future: F) -> F::Output {
    tokio::runtime::Builder::new_current_thread()
        .enable_all()
        .build()
        .unwrap()
        .block_on(future)
}
