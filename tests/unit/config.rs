use std::path::{Path, PathBuf};

use bakalibrary::config::{
    self, AnimeTitle, Config, ConfigError, MatchingConfig, SourceKind, TmdbTitle,
};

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
    assert_eq!(config.http.timeout_secs, 30);
    assert!((config.matching.auto_threshold - 0.85).abs() < 1e-12);
    assert!((config.matching.margin - 0.08).abs() < 1e-12);
    assert!(config.source.is_empty());
    assert!(config.validate().is_ok());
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
        "BAKALIBRARY_NAMING_ANIME_TITLE" => Some("english".to_owned()),
        "BAKALIBRARY_HTTP_NO_PROXY" => Some("localhost, 127.0.0.1".to_owned()),
        _ => None,
    })
    .unwrap();
    assert_eq!(loaded.config.settle_secs, 7);
    assert!(loaded.config.cleanup.enabled);
    assert_eq!(loaded.config.naming.anime_title, AnimeTitle::English);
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
        "tmdb_token=unset jellyfin_api_key=unset"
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
        "tmdb_token=set jellyfin_api_key=unset"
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
