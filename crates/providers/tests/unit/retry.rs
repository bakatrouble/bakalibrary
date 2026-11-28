//! Retry count and the middleware's status handling.

use std::time::{Duration, SystemTime};

use bakalibrary_providers::http::Provider;
use reqwest_retry::{RetryDecision, RetryPolicy};
use wiremock::matchers::any;
use wiremock::{Mock, MockServer, ResponseTemplate};

use crate::support::{direct, factory, settings};

#[tokio::test]
async fn server_errors_are_retried_the_configured_number_of_times() {
    let target = MockServer::start().await;
    Mock::given(any())
        .respond_with(ResponseTemplate::new(503))
        .up_to_n_times(2)
        .mount(&target)
        .await;
    Mock::given(any())
        .respond_with(ResponseTemplate::new(200))
        .mount(&target)
        .await;

    let mut settings = settings();
    settings.retries = 2;
    settings.retry_min = Duration::from_millis(5);
    settings.retry_max = Duration::from_millis(5);
    direct(&mut settings, Provider::Anilist);
    let factory = factory(settings);
    let response = factory
        .middleware_client(Provider::Anilist)
        .expect("client")
        .get(format!("{}/flaky", target.uri()))
        .send()
        .await
        .expect("retried request");
    assert_eq!(response.status(), 200);
    assert_eq!(target.received_requests().await.expect("requests").len(), 3);
}

#[tokio::test]
async fn client_errors_are_not_retried() {
    let target = MockServer::start().await;
    Mock::given(any())
        .respond_with(ResponseTemplate::new(404))
        .mount(&target)
        .await;

    let mut settings = settings();
    settings.retries = 2;
    settings.retry_min = Duration::from_millis(5);
    settings.retry_max = Duration::from_millis(5);
    direct(&mut settings, Provider::Anilist);
    let factory = factory(settings);
    let response = factory
        .middleware_client(Provider::Anilist)
        .expect("client")
        .get(format!("{}/missing", target.uri()))
        .send()
        .await
        .expect("request");
    assert_eq!(response.status(), 404);
    assert_eq!(target.received_requests().await.expect("requests").len(), 1);
}

#[test]
fn the_policy_stops_after_the_configured_retries() {
    let mut settings = settings();
    settings.retries = 2;
    let factory = factory(settings);
    let policy = factory.retry_policy();
    let start = SystemTime::now();
    assert!(matches!(
        policy.should_retry(start, 0),
        RetryDecision::Retry { .. }
    ));
    assert!(matches!(
        policy.should_retry(start, 1),
        RetryDecision::Retry { .. }
    ));
    assert!(matches!(
        policy.should_retry(start, 2),
        RetryDecision::DoNotRetry
    ));
}
