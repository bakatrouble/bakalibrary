//! The dirty queue and its settle window.

use bakalibrary_engine::queue::{DirtyQueue, Queue, ReleaseKey};
use bakalibrary_store::test_helpers;
use time::Duration;

fn key(path: &str) -> ReleaseKey {
    ReleaseKey::new(1, path)
}

#[test]
fn a_mark_is_not_ready_before_the_settle_window_ends() {
    let mut queue = DirtyQueue::new();
    queue.mark(key("Show"), test_helpers::instant(10));
    assert!(
        queue
            .ready(test_helpers::instant(69), Duration::seconds(60))
            .is_empty()
    );
    assert_eq!(
        queue.ready(test_helpers::instant(70), Duration::seconds(60)),
        vec![key("Show")]
    );
}

#[test]
fn a_new_event_restarts_the_window_and_keeps_the_first_sighting() {
    let mut queue = DirtyQueue::new();
    queue.mark(key("Show"), test_helpers::instant(10));
    queue.mark(key("Show"), test_helpers::instant(40));
    let dirty = queue.get(&key("Show")).unwrap();
    assert_eq!(dirty.first_seen, test_helpers::instant(10));
    assert_eq!(dirty.last_event, test_helpers::instant(40));
    assert!(
        queue
            .ready(test_helpers::instant(90), Duration::seconds(60))
            .is_empty()
    );
    assert_eq!(
        queue.ready(test_helpers::instant(100), Duration::seconds(60)),
        vec![key("Show")]
    );
}

#[test]
fn a_close_after_write_is_ready_at_the_next_tick() {
    let mut queue = DirtyQueue::new();
    queue.mark_finished(key("Show"), test_helpers::instant(10));
    assert_eq!(
        queue.ready(test_helpers::instant(11), Duration::seconds(60)),
        vec![key("Show")]
    );
    assert!(queue.get(&key("Show")).unwrap().finished);
}

#[test]
fn a_modify_after_close_restarts_the_settle_window() {
    let mut queue = DirtyQueue::new();
    queue.mark_finished(key("Show"), test_helpers::instant(10));
    queue.mark(key("Show"), test_helpers::instant(11));
    assert!(
        queue
            .ready(test_helpers::instant(30), Duration::seconds(60))
            .is_empty()
    );
    assert_eq!(
        queue.ready(test_helpers::instant(71), Duration::seconds(60)),
        vec![key("Show")]
    );
}

#[test]
fn take_ready_removes_only_the_due_releases_in_key_order() {
    let mut queue = DirtyQueue::new();
    queue.mark(key("Later"), test_helpers::instant(50));
    queue.mark(key("Earlier"), test_helpers::instant(1));
    let ready = queue.take_ready(test_helpers::instant(60), Duration::seconds(30));
    assert_eq!(ready, vec![key("Earlier")]);
    assert_eq!(queue.len(), 1);
    assert_eq!(
        queue.get(&key("Later")).unwrap().last_event,
        test_helpers::instant(50)
    );
    assert!(
        queue
            .take_ready(test_helpers::instant(60), Duration::seconds(30))
            .is_empty()
    );
}

#[test]
fn a_zero_settle_window_is_ready_at_once() {
    let mut queue = DirtyQueue::new();
    queue.mark(key("Show"), test_helpers::instant(5));
    assert_eq!(
        queue.take_ready(test_helpers::instant(5), Duration::ZERO),
        vec![key("Show")]
    );
}

#[test]
fn a_release_marked_during_a_run_is_dirty_again() {
    let mut queue = DirtyQueue::new();
    queue.mark(key("Show"), test_helpers::instant(1));
    assert_eq!(
        queue.take_ready(test_helpers::instant(100), Duration::seconds(60)),
        vec![key("Show")]
    );
    queue.mark(key("Show"), test_helpers::instant(101));
    assert_eq!(queue.len(), 1);
    assert!(
        queue
            .ready(test_helpers::instant(130), Duration::seconds(60))
            .is_empty()
    );
}

#[test]
fn the_shared_queue_marks_and_takes_across_threads() {
    use std::sync::Arc;
    let queue = Arc::new(Queue::new());
    let worker = Arc::clone(&queue);
    let handle = std::thread::spawn(move || worker.mark(key("Show"), test_helpers::instant(1)));
    handle.join().unwrap();
    assert_eq!(queue.len(), 1);
    assert_eq!(
        queue.take_ready(test_helpers::instant(61), Duration::seconds(60)),
        vec![key("Show")]
    );
    assert!(queue.is_empty());
}
