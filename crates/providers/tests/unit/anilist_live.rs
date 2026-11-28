//! One live AniList call, run by hand when the recordings need refreshing:
//! `cargo nextest run -p bakalibrary-providers --run-ignored only
//! live_search_finds_frieren`.

use wiremock::MockServer;

use crate::support::anilist;

#[tokio::test]
#[ignore = "live AniList call; run by hand to refresh the recordings"]
async fn live_search_finds_frieren() {
    let server = MockServer::start().await;
    let harness = anilist(&server).await;
    let client = harness
        .client
        .with_endpoint(bakalibrary_providers::anilist::ENDPOINT);

    let hits = client
        .search("Sousou no Frieren", 5)
        .await
        .expect("live search");

    assert!(hits.iter().any(|hit| hit.id == 154_587));
}
