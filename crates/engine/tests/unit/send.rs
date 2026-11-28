//! The engine futures must be `Send`, so the watcher and the API can await
//! them from a spawned task or an axum handler.

use bakalibrary_engine::link::{LinkOptions, link_library};
use bakalibrary_store::test_helpers;

use crate::catalog::Answer;
use crate::pipeline_helpers::{engine, key};
use crate::support::scratch;

fn assert_send<T: Send>(_: T) {}

fn options() -> LinkOptions<'static> {
    LinkOptions {
        naming: bakalibrary_layout::Naming::default(),
        release_rank: Vec::new(),
        default_sub_langs: Vec::new(),
        fonts_only_referenced: false,
        crosswalk: None,
    }
}

#[tokio::test]
async fn the_link_and_engine_futures_are_send() {
    let scratch = scratch().await;
    let options = options();
    assert_send(link_library(&scratch.store, &options));
    let crosswalk = bakalibrary_providers::crosswalk::Crosswalk::default();
    let with_crosswalk = LinkOptions {
        naming: bakalibrary_layout::Naming::default(),
        release_rank: Vec::new(),
        default_sub_langs: Vec::new(),
        fonts_only_referenced: false,
        crosswalk: Some(&crosswalk),
    };
    assert_send(link_library(&scratch.store, &with_crosswalk));

    let (engine, _) = engine(&scratch, Answer::Movie);
    assert_send(engine.rescan(key("Show"), test_helpers::instant(1)));
    assert_send(engine.run_due(test_helpers::instant(1)));
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn the_engine_runs_on_a_spawned_task() {
    let scratch = scratch().await;
    crate::support::source_file(&scratch.torrents, "Tremors (1990)/Tremors (1990).mkv");
    let (engine, _) = engine(&scratch, Answer::Movie);
    engine.mark_dirty(key("Tremors (1990)"), test_helpers::instant(1));
    let engine = std::sync::Arc::new(engine);
    let handle = tokio::spawn(async move { engine.run_due(test_helpers::instant(100)).await });
    let report = handle.await.unwrap().unwrap();
    assert_eq!(report.releases.len(), 1);
}
