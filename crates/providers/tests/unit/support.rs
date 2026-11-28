//! Wiremock servers and settings shared by the provider tests.

use bakalibrary_providers::http::{HttpClientFactory, HttpSettings, Provider, ProviderProxy};
use wiremock::{Mock, MockServer, ResponseTemplate, matchers::any};

/// Settings with test-sized timeouts; the proxy settings stay unset.
pub fn settings() -> HttpSettings {
    HttpSettings {
        connect_timeout_secs: 2,
        timeout_secs: 5,
        ..HttpSettings::default()
    }
}

/// Build a factory from settings, failing the test on an invalid value.
pub fn factory(settings: HttpSettings) -> HttpClientFactory {
    HttpClientFactory::new(settings).expect("valid HTTP settings")
}

/// A server that answers every request with 200.
pub async fn answering_server() -> MockServer {
    let server = MockServer::start().await;
    Mock::given(any())
        .respond_with(ResponseTemplate::new(200))
        .mount(&server)
        .await;
    server
}

/// Make `provider` bypass every proxy, including the process environment.
pub fn direct(settings: &mut HttpSettings, provider: Provider) {
    settings.providers.insert(
        provider,
        ProviderProxy {
            proxy: Some("none".to_owned()),
        },
    );
}
