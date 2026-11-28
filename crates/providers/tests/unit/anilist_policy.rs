//! Rate limit and cache policy: the `429` wait, the pacing ceiling and the
//! metadata refresh windows.

use std::num::NonZeroU32;
use std::time::Duration;

use bakalibrary_providers::anilist::{MediaStatus, RateLimitHeaders, refresh_after};
use bakalibrary_providers::http::Provider;
use bakalibrary_providers::meta::{AIRING_REFRESH, FINISHED_REFRESH};
use governor::Quota;
use time::OffsetDateTime;
use wiremock::matchers::{method, path};
use wiremock::{Mock, MockServer, ResponseTemplate};

use crate::support::{anilist_settings, anilist_with};

const SEARCH_FRIEREN: &str = include_str!("../fixtures/anilist/search-frieren.json");

fn now() -> OffsetDateTime {
    OffsetDateTime::now_utc()
}

#[test]
fn retry_after_wins_over_the_reset_header() {
    let headers = RateLimitHeaders {
        retry_after_secs: Some(7),
        reset_epoch_secs: Some(1_000),
        ..RateLimitHeaders::default()
    };
    assert_eq!(headers.retry_delay(0), Duration::from_secs(7));
}

#[test]
fn the_reset_header_gives_the_remaining_time() {
    let headers = RateLimitHeaders {
        reset_epoch_secs: Some(1_000),
        ..RateLimitHeaders::default()
    };
    assert_eq!(headers.retry_delay(940), Duration::from_secs(60));
    assert_eq!(headers.retry_delay(1_000), Duration::from_secs(1));
    assert_eq!(headers.retry_delay(9_999), Duration::from_secs(1));
}

#[test]
fn without_headers_the_wait_is_a_minute() {
    assert_eq!(
        RateLimitHeaders::default().retry_delay(10),
        Duration::from_secs(60)
    );
}

#[test]
fn an_airing_entry_refreshes_after_a_day() {
    let at = now();
    assert_eq!(
        refresh_after(Some(MediaStatus::Releasing), at),
        at + AIRING_REFRESH
    );
    assert_eq!(
        refresh_after(Some(MediaStatus::NotYetReleased), at),
        at + AIRING_REFRESH
    );
}

#[test]
fn a_finished_entry_refreshes_after_a_fortnight() {
    let at = now();
    assert_eq!(
        refresh_after(Some(MediaStatus::Finished), at),
        at + FINISHED_REFRESH
    );
    assert_eq!(refresh_after(None, at), at + FINISHED_REFRESH);
}

#[tokio::test]
async fn a_configured_quota_caps_the_reported_limit() {
    let server = MockServer::start().await;
    Mock::given(method("POST"))
        .and(path("/graphql"))
        .respond_with(
            ResponseTemplate::new(200)
                .set_body_raw(SEARCH_FRIEREN, "application/json")
                .insert_header("x-ratelimit-limit", "60"),
        )
        .mount(&server)
        .await;
    let mut settings = anilist_settings();
    settings.limits.insert(
        Provider::Anilist,
        Quota::per_minute(NonZeroU32::new(20).expect("non-zero quota")),
    );
    let harness = anilist_with(&server, settings).await;

    harness
        .client
        .search("Sousou no Frieren", 5)
        .await
        .expect("search");

    assert_eq!(harness.client.limit_per_minute().await, 20);
}

#[tokio::test]
async fn lowering_the_reported_limit_does_not_grant_a_burst() {
    let server = MockServer::start().await;
    Mock::given(method("POST"))
        .and(path("/graphql"))
        .respond_with(
            ResponseTemplate::new(200)
                .set_body_raw(SEARCH_FRIEREN, "application/json")
                .insert_header("x-ratelimit-limit", "15"),
        )
        .mount(&server)
        .await;
    let mut settings = anilist_settings();
    settings.limits.insert(
        Provider::Anilist,
        Quota::per_minute(NonZeroU32::new(30).expect("non-zero quota"))
            .allow_burst(NonZeroU32::MIN),
    );
    let harness = anilist_with(&server, settings).await;

    harness
        .client
        .search("Sousou no Frieren", 5)
        .await
        .expect("the first search");
    let started = std::time::Instant::now();
    harness
        .client
        .search("Sousou no Frieren", 5)
        .await
        .expect("the second search");
    let waited = started.elapsed();

    assert_eq!(harness.client.limit_per_minute().await, 15);
    assert!(
        waited >= Duration::from_secs(3),
        "a reported 15/min limit must space requests by 4 s, but the second one waited only {waited:?}"
    );
}
