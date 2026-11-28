//! Wiremock servers, recorded fixtures and a real SQLite cache for the
//! provider tests.

use std::num::NonZeroU32;

use bakalibrary_providers::anilist::AnilistClient;
use bakalibrary_providers::http::{HttpClientFactory, HttpSettings, Provider, ProviderProxy};
use bakalibrary_providers::tmdb::TmdbClient;
use bakalibrary_store::Store;
use governor::Quota;
use tempfile::TempDir;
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

/// A v3 API key shaped like TMDB's own: 32 hexadecimal characters.
pub const TMDB_KEY: &str = "0123456789abcdef0123456789abcdef";

/// TMDB settings for a fixture server: no transport retries (unless a test
/// asks for them), a direct connection and no pacing.
pub fn tmdb_settings() -> HttpSettings {
    let mut settings = settings();
    settings.retries = 0;
    direct(&mut settings, Provider::Tmdb);
    settings
}

/// AniList settings for a fixture server: no middleware retries (the client
/// retries `429` itself), a fast limiter, and a direct connection. Recorded
/// responses carry no rate-limit headers, so the pace stays fast unless a
/// test adds one.
pub fn anilist_settings() -> HttpSettings {
    let mut settings = settings();
    settings.retries = 0;
    direct(&mut settings, Provider::Anilist);
    settings.limits.insert(
        Provider::Anilist,
        Quota::per_second(NonZeroU32::new(1000).expect("non-zero quota")),
    );
    settings
}

/// An AniList client pointed at `server`, backed by a real SQLite cache.
pub struct AnilistHarness {
    /// The client under test.
    pub client: AnilistClient,
    /// The store holding the metadata cache.
    pub store: Store,
    // Keeps the database folder alive for the whole test.
    _dir: TempDir,
}

/// Build a harness with [`anilist_settings`].
pub async fn anilist(server: &MockServer) -> AnilistHarness {
    anilist_with(server, anilist_settings()).await
}

/// Build a harness with the given settings.
pub async fn anilist_with(server: &MockServer, settings: HttpSettings) -> AnilistHarness {
    let dir = tempfile::tempdir().expect("temporary folder");
    let db = dir.path().join("bakalibrary.db");
    let store = Store::connect(&format!("sqlite://{}", db.display()))
        .await
        .expect("open scratch store");
    let client = AnilistClient::new(&factory(settings), store.meta.clone())
        .expect("AniList client")
        .with_endpoint(format!("{}/graphql", server.uri()));
    AnilistHarness {
        client,
        store,
        _dir: dir,
    }
}

/// A TMDB client pointed at `server`, backed by a real SQLite cache.
pub struct TmdbHarness {
    /// The client under test.
    pub client: TmdbClient,
    /// The store holding the metadata cache.
    pub store: Store,
    // Keeps the database folder alive for the whole test.
    _dir: TempDir,
}

/// Build a TMDB harness with [`tmdb_settings`] and `en-US` as the metadata
/// language.
pub async fn tmdb(server: &MockServer) -> TmdbHarness {
    tmdb_with(server, TMDB_KEY, "en-US", tmdb_settings()).await
}

/// Build a TMDB harness with the given token, language and settings.
pub async fn tmdb_with(
    server: &MockServer,
    token: &str,
    language: &str,
    settings: HttpSettings,
) -> TmdbHarness {
    let dir = tempfile::tempdir().expect("temporary folder");
    let db = dir.path().join("bakalibrary.db");
    let store = Store::connect(&format!("sqlite://{}", db.display()))
        .await
        .expect("open scratch store");
    let client = TmdbClient::new(&factory(settings), token, language, store.meta.clone())
        .expect("TMDB client")
        .with_base_url(server.uri());
    TmdbHarness {
        client,
        store,
        _dir: dir,
    }
}
