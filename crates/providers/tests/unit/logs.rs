//! Proxy credentials never reach a log line.

use bakalibrary_providers::http::{HttpClientFactory, HttpSettings, Provider, ProviderProxy};
use tracing_test::traced_test;

#[traced_test]
#[test]
fn proxy_credentials_are_redacted_in_the_factory_log() {
    let settings = HttpSettings {
        proxy: Some("socks5h://user:hunter2@proxy.example:1080".to_owned()),
        ..HttpSettings::default()
    };
    let factory = HttpClientFactory::new(settings).expect("factory");
    factory.client(Provider::Anilist).expect("client");

    assert!(
        logs_contain("socks5h://***@proxy.example:1080"),
        "the redacted URL is expected in the log"
    );
    assert!(!logs_contain("hunter2"), "the password leaked");
    assert!(!logs_contain("user:"), "the user name leaked");
}

#[traced_test]
#[test]
fn provider_override_credentials_are_redacted_too() {
    let mut settings = HttpSettings::default();
    settings.providers.insert(
        Provider::Tmdb,
        ProviderProxy {
            proxy: Some("http://api:sekrit@tmdb-proxy.example:3128".to_owned()),
        },
    );
    let factory = HttpClientFactory::new(settings).expect("factory");
    factory.client(Provider::Tmdb).expect("client");

    assert!(
        logs_contain("http://***@tmdb-proxy.example:3128"),
        "the redacted override is expected in the log"
    );
    assert!(!logs_contain("sekrit"), "the password leaked");
    assert!(!logs_contain("api:"), "the user name leaked");
}
