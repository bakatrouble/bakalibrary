use bakalibrary_telemetry::redact::{REDACTED, is_secret_key, redact_url, redact_value};

#[test]
fn secret_keys_are_recognized() {
    for key in [
        "tmdb_token",
        "TMDB_TOKEN",
        "jellyfin_api_key",
        "JellyfinApiKey",
        "proxy_password",
        "authorization",
        "oidc_client_secret",
    ] {
        assert!(is_secret_key(key), "{key}");
    }
    for key in ["output", "listen", "proxy", "log_filter", "state_dir"] {
        assert!(!is_secret_key(key), "{key}");
    }
}

#[test]
fn secret_values_are_replaced() {
    assert_eq!(redact_value("tmdb_token", "abc123"), REDACTED);
    assert_eq!(redact_value("settle_secs", "60"), "60");
    assert_eq!(redact_value("output", "/mnt/library"), "/mnt/library");
}

#[test]
fn proxy_urls_keep_the_host_and_lose_the_credentials() {
    assert_eq!(
        redact_url("socks5h://user:hunter2@proxy.example:1080"),
        "socks5h://***@proxy.example:1080"
    );
    assert_eq!(
        redact_url("http://user@proxy.example"),
        "http://***@proxy.example"
    );
    assert_eq!(
        redact_url("https://proxy.example:3128/path?secret=1"),
        "https://proxy.example:3128"
    );
    assert_eq!(redact_url("http://example.com"), "http://example.com");
}

#[test]
fn non_urls_pass_through() {
    assert_eq!(redact_url("info"), "info");
    assert_eq!(
        redact_url("/data/media/Anime"),
        "/data/media/Anime"
    );
    assert_eq!(redact_url("file:/tmp/x"), "file:/tmp/x");
}

#[test]
fn a_broken_url_is_redacted_whole() {
    assert_eq!(redact_url("http://user:pass@[::1"), REDACTED);
}
