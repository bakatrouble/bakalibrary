//! Every client reaches a wiremock proxy, and the bypass rules work.

use std::time::Duration;

use bakalibrary_providers::http::{Provider, ProviderProxy};
use wiremock::matchers::any;
use wiremock::{Mock, MockServer, ResponseTemplate};

use crate::support::{answering_server, direct, factory, settings};

#[tokio::test]
async fn every_provider_client_sends_absolute_requests_to_the_proxy() {
    let proxy = answering_server().await;
    let mut settings = settings();
    settings.proxy = Some(proxy.uri());
    let factory = factory(settings);

    for provider in Provider::ALL {
        let client = factory.client(provider).expect("client");
        let response = client
            .get(format!("http://{}.invalid/probe", provider.as_str()))
            .send()
            .await
            .expect("request through the proxy");
        assert_eq!(response.status(), 200);
    }

    let requests = proxy.received_requests().await.expect("recorded requests");
    assert_eq!(requests.len(), Provider::ALL.len());
    for request in requests {
        assert_eq!(request.url.path(), "/probe");
        assert!(
            request
                .url
                .host_str()
                .is_some_and(|host| host.ends_with(".invalid")),
            "not an absolute-form request: {}",
            request.url
        );
    }
}

#[tokio::test]
async fn the_middleware_client_uses_the_proxy_too() {
    let proxy = answering_server().await;
    let mut settings = settings();
    settings.proxy = Some(proxy.uri());
    let factory = factory(settings);
    let client = factory
        .middleware_client(Provider::Anilist)
        .expect("client");
    let response = client
        .get("http://api.anilist.invalid/graphql")
        .send()
        .await
        .expect("request through the proxy");
    assert_eq!(response.status(), 200);
    assert_eq!(proxy.received_requests().await.expect("requests").len(), 1);
}

#[tokio::test]
async fn no_proxy_sends_the_request_directly() {
    let target = MockServer::start().await;
    Mock::given(any())
        .respond_with(ResponseTemplate::new(200))
        .mount(&target)
        .await;
    let proxy = answering_server().await;

    let mut settings = settings();
    settings.proxy = Some(proxy.uri());
    settings.no_proxy = vec!["127.0.0.1".to_owned()];
    let factory = factory(settings);
    let client = factory.client(Provider::Anilist).expect("client");
    let response = client
        .get(format!("{}/direct", target.uri()))
        .send()
        .await
        .expect("direct request");
    assert_eq!(response.status(), 200);

    assert_eq!(target.received_requests().await.expect("target").len(), 1);
    assert!(proxy.received_requests().await.expect("proxy").is_empty());
}

#[tokio::test]
async fn none_bypasses_a_global_proxy() {
    let target = answering_server().await;
    let proxy = answering_server().await;

    let mut settings = settings();
    settings.proxy = Some(proxy.uri());
    direct(&mut settings, Provider::Jellyfin);
    let factory = factory(settings);
    let client = factory.client(Provider::Jellyfin).expect("client");
    let response = client
        .get(format!("{}/direct", target.uri()))
        .send()
        .await
        .expect("direct request");
    assert_eq!(response.status(), 200);

    assert_eq!(target.received_requests().await.expect("target").len(), 1);
    assert!(proxy.received_requests().await.expect("proxy").is_empty());
}

#[tokio::test]
async fn a_provider_override_reaches_its_own_proxy() {
    let global = answering_server().await;
    let tmdb = answering_server().await;

    let mut settings = settings();
    settings.proxy = Some(global.uri());
    settings.providers.insert(
        Provider::Tmdb,
        ProviderProxy {
            proxy: Some(tmdb.uri()),
        },
    );
    let factory = factory(settings);

    let tmdb_client = factory.client(Provider::Tmdb).expect("tmdb client");
    let response = tmdb_client
        .get("http://api.tmdb.invalid/3/search/movie")
        .send()
        .await
        .expect("request through the tmdb proxy");
    assert_eq!(response.status(), 200);

    let anilist_client = factory.client(Provider::Anilist).expect("anilist client");
    let response = anilist_client
        .get("http://api.anilist.invalid/graphql")
        .send()
        .await
        .expect("request through the global proxy");
    assert_eq!(response.status(), 200);

    assert_eq!(tmdb.received_requests().await.expect("tmdb").len(), 1);
    let global_requests = global.received_requests().await.expect("global");
    assert_eq!(global_requests.len(), 1);
    assert_eq!(
        global_requests[0].url.host_str(),
        Some("api.anilist.invalid")
    );
}

#[tokio::test]
async fn a_client_without_redirects_does_not_reach_the_target() {
    let target = answering_server().await;
    let redirect = MockServer::start().await;
    Mock::given(any())
        .respond_with(
            ResponseTemplate::new(302).insert_header("location", format!("{}/image", target.uri())),
        )
        .mount(&redirect)
        .await;
    let mut settings = settings();
    direct(&mut settings, Provider::Images);
    let factory = factory(settings);
    let response = factory
        .client_without_redirects(Provider::Images)
        .expect("client")
        .get(format!("{}/image", redirect.uri()))
        .send()
        .await
        .expect("request");
    assert_eq!(response.status(), 302);
    assert_eq!(target.received_requests().await.expect("target").len(), 0);
}

#[tokio::test]
async fn socks_clients_build_without_connecting() {
    for scheme in ["socks5", "socks5h"] {
        let mut settings = settings();
        settings.proxy = Some(format!("{scheme}://proxy.example:1080"));
        let factory = factory(settings);
        factory
            .client(Provider::Anilist)
            .unwrap_or_else(|error| panic!("{scheme} client failed: {error}"));
    }
}

#[tokio::test]
async fn the_user_agent_is_the_configured_generic_name() {
    let target = answering_server().await;
    let mut settings = settings();
    settings.user_agent = "bakalibrary-test/1".to_owned();
    direct(&mut settings, Provider::Anilist);
    let factory = factory(settings);
    factory
        .client(Provider::Anilist)
        .expect("client")
        .get(format!("{}/agent", target.uri()))
        .send()
        .await
        .expect("request");

    let requests = target.received_requests().await.expect("requests");
    assert_eq!(requests.len(), 1);
    assert_eq!(
        requests[0]
            .headers
            .get("user-agent")
            .and_then(|value| value.to_str().ok()),
        Some("bakalibrary-test/1")
    );
}

#[tokio::test]
async fn the_request_timeout_is_enforced() {
    let target = MockServer::start().await;
    Mock::given(any())
        .respond_with(ResponseTemplate::new(200).set_delay(Duration::from_millis(1500)))
        .mount(&target)
        .await;
    let mut settings = settings();
    settings.timeout_secs = 1;
    direct(&mut settings, Provider::Tmdb);
    let factory = factory(settings);
    let error = factory
        .client(Provider::Tmdb)
        .expect("client")
        .get(format!("{}/slow", target.uri()))
        .send()
        .await
        .expect_err("the request must time out");
    assert!(error.is_timeout(), "{error}");
}
