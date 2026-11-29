//! The cached preview: reused while nothing is written, rebuilt after a write.

use std::sync::Arc;

use bakalibrary_store::records::OverridePayload;

use crate::catalog::Answer;
use crate::pipeline_helpers::engine;
use crate::support::{release, scratch};

#[tokio::test]
async fn a_preview_is_reused_until_a_write_ends() {
    let scratch = scratch().await;
    release(&scratch.store, 10, "Anime/Show").await;
    let (engine, _) = engine(&scratch, Answer::None);

    let first = engine.preview().await.expect("preview");
    let second = engine.preview().await.expect("preview");
    assert!(
        Arc::ptr_eq(&first, &second),
        "the second call is served from the cache"
    );

    engine
        .write_override(
            10,
            OverridePayload {
                ignore: true,
                ..OverridePayload::default()
            },
            None,
            bakalibrary_store::test_helpers::instant(1),
        )
        .await
        .expect("override");

    let third = engine.preview().await.expect("preview");
    assert!(
        !Arc::ptr_eq(&first, &third),
        "a write ends the cached preview"
    );
}

#[tokio::test]
async fn a_failed_write_still_ends_the_cached_preview() {
    let scratch = scratch().await;
    let (engine, _) = engine(&scratch, Answer::None);
    let first = engine.preview().await.expect("preview");

    let refused = engine
        .clear_override(99, None, bakalibrary_store::test_helpers::instant(1))
        .await;
    assert!(refused.is_err());

    let second = engine.preview().await.expect("preview");
    assert!(
        !Arc::ptr_eq(&first, &second),
        "the guard invalidates on every path"
    );
}
