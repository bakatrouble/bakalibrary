//! The `SourceRootRepo`: registering the configured roots at startup.

use crate::support::scratch;

#[tokio::test]
async fn ensure_creates_one_row_per_path_and_keeps_its_id() {
    let scratch = scratch().await;
    let first = scratch
        .store
        .sources
        .ensure("/data/media/Anime", "anime")
        .await
        .unwrap();
    let second = scratch
        .store
        .sources
        .ensure("/data/media/Anime", "auto")
        .await
        .unwrap();
    assert_eq!(first.id, second.id);
    assert_eq!(second.kind_hint, "auto");
    assert_eq!(
        scratch.store.sources.list().await.unwrap(),
        vec![second.clone()]
    );
    assert_eq!(
        scratch
            .store
            .sources
            .find_by_path("/data/media/Anime")
            .await
            .unwrap(),
        Some(second)
    );
    assert_eq!(
        scratch
            .store
            .sources
            .get(first.id)
            .await
            .unwrap()
            .map(|root| root.id),
        Some(first.id)
    );
}

#[tokio::test]
async fn a_missing_path_is_not_a_root() {
    let scratch = scratch().await;
    assert_eq!(
        scratch
            .store
            .sources
            .find_by_path("/data/media/Movies")
            .await
            .unwrap(),
        None
    );
}
