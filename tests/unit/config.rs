use std::path::{Path, PathBuf};

use bakalibrary::config::{
    self, AnimeTitle, Config, ConfigError, MatchingConfig, SourceKind, TmdbTitle,
};
use bakalibrary_providers::http::{Provider, ProxySetting};

fn load_toml(toml: &str) -> config::Loaded {
    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join("config.toml");
    std::fs::write(&path, toml).unwrap();
    config::load_with(Some(&path), |_| None).unwrap()
}

fn load_vars(vars: &[(&str, &str)]) -> Result<config::Loaded, ConfigError> {
    config::load_with(None, |name| {
        vars.iter()
            .find(|(var, _)| *var == name)
            .map(|(_, value)| (*value).to_owned())
    })
}

#[test]
fn defaults_match_the_plan() {
    let config = Config::default();
    assert_eq!(config.output, PathBuf::from("/data/media/.library"));
    assert_eq!(config.listen.to_string(), "0.0.0.0:8790");
    assert_eq!(config.settle_secs, 60);
    assert_eq!(config.rescan_hours, 6);
    assert_eq!(config.http.connect_timeout_secs, 10);
    assert_eq!(config.http.timeout_secs, 30);
    assert_eq!(config.http.retries, 2);
    assert!(config.http.user_agent.starts_with("bakalibrary/"));
    assert!((config.matching.auto_threshold - 0.85).abs() < 1e-12);
    assert!((config.matching.margin - 0.08).abs() < 1e-12);
    assert!(config.fonts.only_referenced);
    assert!(config.source.is_empty());
    assert!(config.validate().is_ok());
}

#[test]
fn the_matching_thresholds_reach_the_matcher() {
    let mut config = Config::default();
    config.matching.auto_threshold = 0.9;
    config.matching.margin = 0.05;

    let thresholds = config.matching.thresholds();

    assert!((thresholds.auto - 0.9).abs() < 1e-12);
    assert!((thresholds.margin - 0.05).abs() < 1e-12);
}

#[test]
fn the_fonts_config_builds_the_folder() {
    let mut config = Config::default();
    assert!(config.fonts.folder().only_referenced());

    config.fonts.only_referenced = false;
    assert!(!config.fonts.folder().only_referenced());
}

#[test]
fn defaults_cleanup_and_naming() {
    let config = Config::default();
    assert!(!config.cleanup.enabled);
    assert_eq!(config.cleanup.min_age_hours, 24);
    assert_eq!(config.cleanup.purge_after_days, 30);
    assert_eq!(config.naming.anime_title, AnimeTitle::Romaji);
    assert_eq!(config.naming.tmdb_title, TmdbTitle::Original);
    assert_eq!(config.naming.metadata_language, "en-US");
}

#[test]
fn validate_rejects_enabled_cleanup_without_a_trash_folder() {
    let mut config = Config::default();
    config.cleanup.trash_dir = PathBuf::new();
    assert!(
        config.validate().is_ok(),
        "off cleanup needs no trash folder"
    );

    config.cleanup.enabled = true;
    let error = config.validate().unwrap_err();
    assert!(
        matches!(
            error,
            ConfigError::Invalid {
                key: "cleanup.trash_dir",
                ..
            }
        ),
        "{error}"
    );
}

#[test]
fn toml_file_overrides_defaults() {
    let loaded = load_toml(
        r#"
output = "/tmp/library"
state_dir = "/tmp/state"
listen = "127.0.0.1:9000"
settle_secs = 5

[cleanup]
enabled = true

[http]
proxy = "socks5h://proxy.example:1080"
no_proxy = ["localhost"]


[http.tmdb]
proxy = "none"

[matching]
auto_threshold = 0.9

[fonts]
only_referenced = false

[naming]
anime_title = "english"

[[source]]
path = "/data/media/Anime"
kind = "anime"

[[source]]
path = "/data/media/Movies"
kind = "auto"
default = "movie"
"#,
    );
    let config = loaded.config;
    assert_eq!(config.output, PathBuf::from("/tmp/library"));
    assert_eq!(config.state_dir, PathBuf::from("/tmp/state"));
    assert_eq!(config.listen.to_string(), "127.0.0.1:9000");
    assert_eq!(config.settle_secs, 5);
    assert!(config.cleanup.enabled);
    assert_eq!(
        config.http.proxy.as_deref(),
        Some("socks5h://proxy.example:1080")
    );
    assert_eq!(config.http.no_proxy, vec!["localhost".to_owned()]);
    assert_eq!(config.http.tmdb.proxy.as_deref(), Some("none"));
    assert!((config.matching.auto_threshold - 0.9).abs() < 1e-12);
    assert!(!config.fonts.only_referenced);
    assert_eq!(config.naming.anime_title, AnimeTitle::English);
    assert_eq!(config.source.len(), 2);
    assert_eq!(config.source[0].kind, SourceKind::Anime);
    assert_eq!(config.source[1].kind, SourceKind::Auto);
}

#[test]
fn environment_overrides_the_file() {
    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join("config.toml");
    std::fs::write(&path, "settle_secs = 5\n[cleanup]\nenabled = false\n").unwrap();
    let loaded = config::load_with(Some(&path), |name| match name {
        "BAKALIBRARY_SETTLE_SECS" => Some("7".to_owned()),
        "BAKALIBRARY_CLEANUP_ENABLED" => Some("yes".to_owned()),
        "BAKALIBRARY_FONTS_ONLY_REFERENCED" => Some("false".to_owned()),
        "BAKALIBRARY_NAMING_ANIME_TITLE" => Some("english".to_owned()),
        "BAKALIBRARY_HTTP_NO_PROXY" => Some("localhost, 127.0.0.1".to_owned()),
        "BAKALIBRARY_HTTP_CONNECT_TIMEOUT_SECS" => Some("4".to_owned()),
        "BAKALIBRARY_HTTP_USER_AGENT" => Some("env-agent/2".to_owned()),
        "BAKALIBRARY_HTTP_RETRIES" => Some("5".to_owned()),
        _ => None,
    })
    .unwrap();
    assert_eq!(loaded.config.settle_secs, 7);
    assert!(loaded.config.cleanup.enabled);
    assert!(!loaded.config.fonts.only_referenced);
    assert_eq!(loaded.config.naming.anime_title, AnimeTitle::English);
    assert_eq!(loaded.config.http.connect_timeout_secs, 4);
    assert_eq!(loaded.config.http.user_agent, "env-agent/2");
    assert_eq!(loaded.config.http.retries, 5);
    assert_eq!(
        loaded.config.http.no_proxy,
        vec!["localhost".to_owned(), "127.0.0.1".to_owned()]
    );
}

#[test]
fn unknown_toml_keys_are_ignored() {
    let loaded = load_toml("not_a_setting = true\nsettle_secs = 11\n");
    assert_eq!(loaded.config.settle_secs, 11);
}

#[test]
fn bad_environment_value_names_the_variable() {
    let err = load_vars(&[("BAKALIBRARY_SETTLE_SECS", "soon")]).unwrap_err();
    let ConfigError::Load(errors) = &err else {
        panic!("expected a load error, got {err}");
    };
    let [issue] = errors.issues() else {
        panic!("expected one issue, got {err}");
    };
    assert_eq!(
        issue.source,
        rune_config::Source::Env("BAKALIBRARY_SETTLE_SECS".to_owned())
    );
    assert!(issue.message.contains("soon"), "{}", issue.message);
}

#[test]
fn bad_toml_type_is_a_load_error() {
    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join("config.toml");
    std::fs::write(&path, "settle_secs = \"soon\"\n").unwrap();
    let err = config::load_with(Some(&path), |_| None).unwrap_err();
    assert!(matches!(err, ConfigError::Load(_)), "{err}");
}

#[test]
fn missing_file_is_an_error() {
    let err = config::load_with(Some(Path::new("/nonexistent/bakalibrary/x.toml")), |_| None)
        .unwrap_err();
    assert!(matches!(err, ConfigError::MissingFile { .. }), "{err}");
}

#[test]
fn secrets_come_only_from_the_environment() {
    let loaded = load_toml("tmdb_token = \"from-file\"\n");
    assert_eq!(loaded.secrets.tmdb_token, None);
    assert_eq!(loaded.secrets.jellyfin_api_key, None);
    assert_eq!(
        loaded.secrets.summary(),
        "tmdb_token=unset jellyfin_api_key=unset trakt_client_id=unset"
    );

    let loaded = load_vars(&[
        ("BAKALIBRARY__TMDB_TOKEN", "  token-value  "),
        ("BAKALIBRARY__JELLYFIN_API_KEY", " "),
    ])
    .unwrap();
    assert_eq!(loaded.secrets.tmdb_token.as_deref(), Some("token-value"));
    assert_eq!(loaded.secrets.jellyfin_api_key, None);
    assert_eq!(
        loaded.secrets.summary(),
        "tmdb_token=set jellyfin_api_key=unset trakt_client_id=unset"
    );
}

#[test]
fn summary_redacts_proxy_credentials() {
    let loaded = load_toml(
        r#"
[http]
proxy = "socks5h://user:hunter2@proxy.example:1080"
"#,
    );
    let summary = loaded.config.summary();
    assert!(
        summary.contains("socks5h://***@proxy.example:1080"),
        "{summary}"
    );
    assert!(!summary.contains("hunter2"), "{summary}");
    assert!(!summary.contains("user:"), "{summary}");
}

#[test]
fn http_settings_follow_the_config() {
    let loaded = load_toml(
        r#"
[http]
proxy = "http://global.example:3128"
no_proxy = ["localhost", ".home.example"]
connect_timeout_secs = 4
timeout_secs = 12
user_agent = "bakalibrary-test/2"
retries = 3

[http.anilist]
proxy = "socks5h://anilist.example:1080"

[http.jellyfin]
proxy = "none"
"#,
    );
    let settings = loaded.config.http.settings();
    assert_eq!(loaded.config.http.connect_timeout_secs, 4);
    assert_eq!(loaded.config.http.timeout_secs, 12);
    assert_eq!(loaded.config.http.user_agent, "bakalibrary-test/2");
    assert_eq!(loaded.config.http.retries, 3);
    assert_eq!(settings.connect_timeout_secs, 4);
    assert_eq!(settings.timeout_secs, 12);
    assert_eq!(settings.user_agent, "bakalibrary-test/2");
    assert_eq!(settings.retries, 3);
    assert_eq!(
        settings.proxy_for(Provider::Anilist),
        ProxySetting::Url("socks5h://anilist.example:1080")
    );
    assert_eq!(
        settings.proxy_for(Provider::Tmdb),
        ProxySetting::Url("http://global.example:3128")
    );
    assert_eq!(settings.proxy_for(Provider::Jellyfin), ProxySetting::Direct);
    assert_eq!(
        settings.proxy_for(Provider::Images),
        ProxySetting::Url("http://global.example:3128")
    );
}

#[test]
fn summary_redacts_provider_override_credentials() {
    let loaded = load_toml(
        r#"
[http]
proxy = "http://global.example:3128"

[http.anilist]
proxy = "http://user:hunter2@anilist-proxy.example:8080"
"#,
    );
    let summary = loaded.config.summary();
    assert!(
        summary.contains("http://***@anilist-proxy.example:8080"),
        "{summary}"
    );
    assert!(!summary.contains("hunter2"), "{summary}");
    assert!(!summary.contains("user:"), "{summary}");

    let debug = format!("{:?}", loaded.config);
    assert!(!debug.contains("hunter2"), "{debug}");
    assert!(!debug.contains("user:"), "{debug}");
}

#[test]
fn a_blank_provider_proxy_inherits_the_global_proxy_from_the_file() {
    let loaded = load_toml(
        r#"
[http]
proxy = "http://global.example:3128"

[http.tmdb]
proxy = ""
"#,
    );
    assert_eq!(
        loaded.config.http.settings().proxy_for(Provider::Tmdb),
        ProxySetting::Url("http://global.example:3128")
    );
}

#[test]
fn a_blank_provider_proxy_inherits_the_global_proxy_from_the_environment() {
    let loaded = load_vars(&[
        ("BAKALIBRARY_HTTP_PROXY", "http://global.example:3128"),
        ("BAKALIBRARY_HTTP_TMDB_PROXY", ""),
    ])
    .unwrap();
    assert_eq!(
        loaded.config.http.settings().proxy_for(Provider::Tmdb),
        ProxySetting::Url("http://global.example:3128")
    );
}

#[test]
fn an_unsupported_proxy_scheme_is_rejected_before_the_summary_is_logged() {
    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join("config.toml");
    std::fs::write(
        &path,
        "[http]\nproxy = \"ftp://user:hunter2@leaky.example:21\"\n",
    )
    .unwrap();
    let err = config::load_with(Some(&path), |_| None).unwrap_err();
    let message = err.to_string();
    assert!(message.contains("unsupported scheme"), "{message}");
    assert!(!message.contains("hunter2"), "{message}");
    assert!(!message.contains("user:"), "{message}");
}

#[test]
fn an_unsupported_proxy_scheme_is_redacted_in_a_rendered_summary() {
    let config = Config {
        http: config::HttpConfig {
            proxy: Some("ftp://user:hunter2@leaky.example:21".to_owned()),
            ..config::HttpConfig::default()
        },
        ..Config::default()
    };
    let summary = config.summary();
    assert!(summary.contains("ftp://***@leaky.example"), "{summary}");
    assert!(!summary.contains("hunter2"), "{summary}");
    assert!(!summary.contains("user:"), "{summary}");

    let debug = format!("{config:?}");
    assert!(!debug.contains("hunter2"), "{debug}");
    assert!(!debug.contains("user:"), "{debug}");
}

#[test]
fn environment_proxy_credentials_are_redacted() {
    let loaded = load_vars(&[(
        "BAKALIBRARY_HTTP_PROXY",
        "http://user:envsecret@env-proxy.example:3128",
    )])
    .unwrap();
    assert_eq!(
        loaded.config.http.proxy.as_deref(),
        Some("http://user:envsecret@env-proxy.example:3128")
    );
    let summary = loaded.config.summary();
    assert!(
        summary.contains("http://***@env-proxy.example:3128"),
        "{summary}"
    );
    assert!(!summary.contains("envsecret"), "{summary}");
    assert!(!summary.contains("user:"), "{summary}");
}

#[test]
fn validate_rejects_an_empty_user_agent() {
    let config = Config {
        http: config::HttpConfig {
            user_agent: "  ".to_owned(),
            ..config::HttpConfig::default()
        },
        ..Config::default()
    };
    let err = config.validate().unwrap_err();
    assert!(
        matches!(
            err,
            ConfigError::Invalid {
                key: "http.user_agent",
                ..
            }
        ),
        "{err}"
    );
}

#[test]
fn validate_rejects_out_of_range_thresholds() {
    let config = Config {
        matching: MatchingConfig {
            auto_threshold: 1.5,
            ..MatchingConfig::default()
        },
        ..Config::default()
    };
    let err = config.validate().unwrap_err();
    let ConfigError::Invalid { key, .. } = err else {
        panic!("expected an invalid-value error, got {err}");
    };
    assert_eq!(key, "matching.auto_threshold");
}

#[test]
fn validate_rejects_empty_output() {
    let config = Config {
        output: PathBuf::new(),
        ..Config::default()
    };
    let err = config.validate().unwrap_err();
    assert!(
        matches!(err, ConfigError::Invalid { key: "output", .. }),
        "{err}"
    );
}

#[test]
fn unknown_kind_is_rejected() {
    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join("config.toml");
    std::fs::write(&path, "[[source]]\npath = \"/mnt/x\"\nkind = \"series\"\n").unwrap();
    let err = config::load_with(Some(&path), |_| None).unwrap_err();
    assert!(matches!(err, ConfigError::Load(_)), "{err}");
}

#[test]
fn the_release_rank_reaches_the_matcher() {
    let config = Config::default();
    let ranking = config.naming.ranking();
    let expected = bakalibrary_matcher::duplicates::Ranking::new(
        ["bdrip", "web-dl", "webrip", "hdtv", "dvdrip"].map(str::to_owned),
    );
    assert_eq!(ranking, expected);
}

#[test]
fn the_environment_sets_the_release_rank() {
    let loaded = load_vars(&[("BAKALIBRARY_NAMING_RELEASE_RANK", "web-dl, hdtv")]).unwrap();
    assert_eq!(
        loaded.config.naming.release_rank,
        vec!["web-dl".to_owned(), "hdtv".to_owned()]
    );
}

#[test]
fn an_empty_or_repeated_release_rank_is_rejected() {
    for toml in [
        "[naming]\nrelease_rank = []\n",
        "[naming]\nrelease_rank = [\"bdrip\", \"BluRay\"]\n",
        "[naming]\nrelease_rank = [\"bdrip\", \"  \"]\n",
    ] {
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("config.toml");
        std::fs::write(&path, toml).unwrap();
        let error = config::load_with(Some(&path), |_| None).unwrap_err();
        let ConfigError::Invalid { key, .. } = error else {
            panic!("expected an invalid setting, got {error}");
        };
        assert_eq!(key, "naming.release_rank", "{toml}");
    }
}

#[test]
fn the_forward_auth_header_defaults_and_reads_from_the_environment() {
    assert_eq!(Config::default().web.user_header, "x-auth-request-user");
    let loaded = load_vars(&[("BAKALIBRARY_WEB_USER_HEADER", "x-forwarded-user")]).unwrap();
    assert_eq!(loaded.config.web.user_header, "x-forwarded-user");
    let loaded = load_toml("[web]\nuser_header = \"x-auth-request-email\"\n");
    assert_eq!(loaded.config.web.user_header, "x-auth-request-email");
    let mut config = Config::default();
    config.web.user_header = "  ".to_owned();
    let error = config.validate().unwrap_err();
    let ConfigError::Invalid { key, .. } = error else {
        panic!("expected an invalid setting");
    };
    assert_eq!(key, "web.user_header");
}

#[test]
fn the_public_view_hides_proxy_credentials() {
    let loaded = load_toml(
        r#"
[http]
proxy = "socks5h://user:secret@proxy.example:1080"
[http.anilist]
proxy = "http://user:secret@anilist.example:3128"
"#,
    );
    let view = loaded.config.public_view();
    assert_eq!(view["http"]["proxy"], "socks5h://***@proxy.example:1080");
    assert_eq!(
        view["http"]["anilist"]["proxy"],
        "http://***@anilist.example:3128"
    );
    assert!(view.get("tmdb_token").is_none());
}

fn load_example() -> Config {
    let path = Path::new(env!("CARGO_MANIFEST_DIR")).join("config.example.toml");
    config::load_with(Some(&path), |_| None).unwrap().config
}

#[test]
fn the_example_config_sets_the_paths_and_timings() {
    let config = load_example();
    let defaults = Config::default();

    assert_eq!(config.output, defaults.output);
    assert_eq!(config.state_dir, defaults.state_dir);
    assert_eq!(config.listen, defaults.listen);
    assert_eq!(config.settle_secs, defaults.settle_secs);
    assert_eq!(config.rescan_hours, defaults.rescan_hours);
}

#[test]
fn the_example_config_sets_cleanup_and_sources() {
    let config = load_example();
    let defaults = Config::default();

    assert_eq!(config.cleanup.enabled, defaults.cleanup.enabled);
    assert_eq!(config.cleanup.trash_dir, defaults.cleanup.trash_dir);
    assert_eq!(config.cleanup.min_age_hours, defaults.cleanup.min_age_hours);
    assert_eq!(
        config.cleanup.purge_after_days,
        defaults.cleanup.purge_after_days
    );
    assert_eq!(config.source.len(), 2);
    assert_eq!(config.source[0].kind, SourceKind::Anime);
}

#[test]
fn the_example_config_matches_the_http_and_matching_defaults() {
    let config = load_example();
    let defaults = Config::default();

    assert_eq!(config.http.no_proxy, defaults.http.no_proxy);
    assert_eq!(config.http.retries, defaults.http.retries);
    assert_eq!(
        config.matching.auto_threshold,
        defaults.matching.auto_threshold
    );
    assert_eq!(config.matching.margin, defaults.matching.margin);
}

#[test]
fn the_example_config_matches_the_naming_web_and_log_defaults() {
    let config = load_example();
    let defaults = Config::default();

    assert_eq!(
        config.naming.metadata_language,
        defaults.naming.metadata_language
    );
    assert_eq!(config.naming.release_rank, defaults.naming.release_rank);
    assert_eq!(
        config.naming.default_sub_langs,
        defaults.naming.default_sub_langs
    );
    assert_eq!(config.web.user_header, defaults.web.user_header);
    assert_eq!(config.telemetry.log_filter, defaults.telemetry.log_filter);
}
