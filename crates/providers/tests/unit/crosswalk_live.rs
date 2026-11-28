//! One live anime-lists download, run by hand to prove the upstream URL and
//! the full dataset still decode:
//! `cargo nextest run -p bakalibrary-providers --run-ignored only
//! live_dataset_indexes_frieren`.

use bakalibrary_providers::crosswalk::CrosswalkLoader;

use crate::support::{factory, settings};

#[tokio::test]
#[ignore = "downloads the live anime-lists dataset"]
async fn live_dataset_indexes_frieren() {
    let mut settings = settings();
    settings.timeout_secs = 60;
    let state = tempfile::tempdir().expect("state directory");
    let loader = CrosswalkLoader::new(&factory(settings), state.path()).expect("crosswalk loader");

    let first = loader.load().await.expect("live download");
    assert!(first.len() > 10_000, "only {} entries", first.len());
    let frieren = first.get(154_587).expect("Frieren");
    assert_eq!(frieren.tmdb_tv, Some(209_867));
    assert_eq!(frieren.tmdb_season, Some(1));
    assert!(loader.copy_path().exists());

    let revalidated = loader.load().await.expect("live revalidation");
    assert_eq!(revalidated.len(), first.len());
}
