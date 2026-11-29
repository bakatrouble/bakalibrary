//! Service configuration: the typed settings, `rune_config` loading and
//! validation.
//!
//! # Layers
//!
//! [`load`] fills [`Config`] from, lowest first:
//!
//! 1. the serde defaults in each struct's `Default` impl,
//! 2. the TOML file: `--config <path>`, or `./config.toml` when it exists,
//! 3. the environment: the `BAKALIBRARY_*` names mapped in [`env`].
//!
//! Unknown TOML keys are ignored, as in bakasync. A key the file sets and
//! the environment also sets is taken from the environment.
//!
//! The secrets ([`Secrets`]) come only from `BAKALIBRARY__TMDB_TOKEN`,
//! `BAKALIBRARY__JELLYFIN_API_KEY` and `BAKALIBRARY__TRAKT_CLIENT_ID`; they
//! never reach `rune_config`, so a TOML key with any of these names is
//! ignored. Nothing in this module logs a
//! secret: [`Config::summary`] and [`Secrets::summary`] report set/unset
//! and masked proxy URLs only.

mod env;
mod fonts;
mod http;
mod loader;
mod naming;
mod secrets;
mod source;
mod web;

use std::net::{Ipv4Addr, SocketAddr};
use std::path::PathBuf;

use bakalibrary_telemetry::config::TelemetryConfig;
use serde::{Deserialize, Serialize};

pub use fonts::FontsConfig;
pub use http::{HttpConfig, ProviderHttp};
pub use loader::{DEFAULT_CONFIG_FILE, load, load_with};
pub use naming::{AnimeAltTitle, AnimeTitle, NamingConfig, TmdbTitle};
pub use secrets::Secrets;
pub use source::{SourceConfig, SourceDefault, SourceKind};
pub use web::WebConfig;

/// Everything the service reads from its TOML file and the environment.
#[derive(Debug, Clone, Deserialize, Serialize)]
#[serde(default)]
pub struct Config {
    /// Output root of the Jellyfin libraries.
    pub output: PathBuf,
    /// SQLite database, HTTP cache and the anime-lists copy.
    pub state_dir: PathBuf,
    /// Address the web UI and the API listen on.
    pub listen: SocketAddr,
    /// Quiet period before a dirty release is processed, in seconds.
    pub settle_secs: u64,
    /// Safety-net full rescan interval, in hours.
    pub rescan_hours: u64,
    /// Video-less folder cleanup.
    pub cleanup: CleanupConfig,
    /// Outbound HTTP clients and their proxy settings.
    pub http: HttpConfig,
    /// The Jellyfin fallback-font folder.
    pub fonts: FontsConfig,
    /// Matching thresholds.
    pub matching: MatchingConfig,
    /// Output naming choices.
    pub naming: NamingConfig,
    /// Logging.
    pub telemetry: TelemetryConfig,
    /// Web UI access and the forward-auth user header.
    pub web: WebConfig,
    /// Source roots to watch (`[[source]]` in TOML).
    pub source: Vec<SourceConfig>,
}

impl Default for Config {
    fn default() -> Self {
        Self {
            output: PathBuf::from("/data/media/.library"),
            state_dir: PathBuf::from("/var/lib/bakalibrary"),
            listen: SocketAddr::from((Ipv4Addr::UNSPECIFIED, 8790)),
            settle_secs: 60,
            rescan_hours: 6,
            cleanup: CleanupConfig::default(),
            http: HttpConfig::default(),
            fonts: FontsConfig::default(),
            matching: MatchingConfig::default(),
            naming: NamingConfig::default(),
            telemetry: TelemetryConfig::default(),
            web: WebConfig::default(),
            source: Vec::new(),
        }
    }
}

/// Cleanup of video-less source folders.
#[derive(Debug, Clone, Deserialize, Serialize)]
#[serde(default)]
pub struct CleanupConfig {
    /// Whether trash actions are allowed. The list is built either way.
    pub enabled: bool,
    /// Trash root; it must be reachable from every source root by `rename`.
    pub trash_dir: PathBuf,
    /// How long a release must be quiet before it is offered, in hours.
    pub min_age_hours: u64,
    /// How long a trashed folder is kept, in days.
    pub purge_after_days: u64,
}

impl Default for CleanupConfig {
    fn default() -> Self {
        Self {
            enabled: false,
            trash_dir: PathBuf::from("/data/media/.bakalibrary-trash"),
            min_age_hours: 24,
            purge_after_days: 30,
        }
    }
}

/// Matching thresholds.
#[derive(Debug, Clone, Deserialize, Serialize)]
#[serde(default)]
pub struct MatchingConfig {
    /// Score at or above which a candidate is accepted without review.
    pub auto_threshold: f64,
    /// Lead the accepted candidate needs over the runner-up.
    pub margin: f64,
}

impl Default for MatchingConfig {
    fn default() -> Self {
        Self {
            auto_threshold: 0.85,
            margin: 0.08,
        }
    }
}

impl MatchingConfig {
    /// The matcher's acceptance thresholds.
    ///
    /// The matcher crate takes plain values so it does not depend on the
    /// binary's config; this is the one place the configured `[matching]`
    /// numbers become scoring thresholds.
    #[must_use]
    pub fn thresholds(&self) -> bakalibrary_matcher::Thresholds {
        bakalibrary_matcher::Thresholds {
            auto: self.auto_threshold,
            margin: self.margin,
        }
    }
}

/// The settings plus the secrets read from the environment.
#[derive(Debug, Clone)]
pub struct Loaded {
    /// Merged configuration.
    pub config: Config,
    /// Environment-only secrets.
    pub secrets: Secrets,
}

/// Typed configuration error.
#[derive(Debug, thiserror::Error)]
pub enum ConfigError {
    /// A file named on the command line does not exist.
    #[error("config file not found: {}", path.display())]
    MissingFile {
        /// The path that was selected.
        path: PathBuf,
    },
    /// A layer failed to load, or the merged configuration failed to
    /// deserialize (the message names the file or environment variable and,
    /// where known, the key).
    #[error(transparent)]
    Load(#[from] rune_config::ConfigErrors),
    /// A setting is present but cannot be used.
    #[error("invalid configuration: {key}: {reason}")]
    Invalid {
        /// TOML-style key.
        key: &'static str,
        /// What is wrong with it.
        reason: String,
    },
}

fn require_not_empty(key: &'static str, path: &std::path::Path) -> Result<(), ConfigError> {
    if path.as_os_str().is_empty() {
        return Err(ConfigError::Invalid {
            key,
            reason: "must not be empty".to_owned(),
        });
    }
    Ok(())
}

fn require_range(key: &'static str, value: f64) -> Result<(), ConfigError> {
    if (0.0..=1.0).contains(&value) {
        return Ok(());
    }
    Err(ConfigError::Invalid {
        key,
        reason: format!("must be between 0 and 1, got {value}"),
    })
}

fn require_at_least_one(key: &'static str, value: u64) -> Result<(), ConfigError> {
    if value >= 1 {
        return Ok(());
    }
    Err(ConfigError::Invalid {
        key,
        reason: "must be at least 1".to_owned(),
    })
}

impl Config {
    /// Cross-field rules and ranges, checked after loading so a value from
    /// the environment gets the same rule as one from the file.
    pub fn validate(&self) -> Result<(), ConfigError> {
        require_not_empty("output", &self.output)?;
        require_not_empty("state_dir", &self.state_dir)?;
        require_at_least_one("rescan_hours", self.rescan_hours)?;
        require_at_least_one("cleanup.purge_after_days", self.cleanup.purge_after_days)?;
        if self.cleanup.enabled {
            require_not_empty("cleanup.trash_dir", &self.cleanup.trash_dir)?;
        }
        if self.web.user_header.trim().is_empty() {
            return Err(ConfigError::Invalid {
                key: "web.user_header",
                reason: "must not be empty".to_owned(),
            });
        }
        require_at_least_one("http.connect_timeout_secs", self.http.connect_timeout_secs)?;
        require_at_least_one("http.timeout_secs", self.http.timeout_secs)?;
        if self.http.user_agent.trim().is_empty() {
            return Err(ConfigError::Invalid {
                key: "http.user_agent",
                reason: "must not be empty".to_owned(),
            });
        }
        self.http.validate_proxies()?;
        require_range("matching.auto_threshold", self.matching.auto_threshold)?;
        require_range("matching.margin", self.matching.margin)?;
        self.naming.validate()?;
        for (index, source) in self.source.iter().enumerate() {
            if source.path.as_os_str().is_empty() {
                return Err(ConfigError::Invalid {
                    key: "source.path",
                    reason: format!("source #{index} has an empty path"),
                });
            }
        }
        Ok(())
    }

    /// One-line, non-secret summary for the startup log. The proxy URL keeps
    /// its host and loses its credentials; the sources are counted.
    #[must_use]
    pub fn summary(&self) -> String {
        format!(
            "output={} state_dir={} listen={} settle_secs={} rescan_hours={} sources={} \
             cleanup={{enabled:{}, min_age_hours:{}, purge_after_days:{}}} \
             http={{{}}} fonts={{only_referenced:{}}} matching={{auto_threshold:{}, margin:{}}} \
             log_filter={:?}",
            self.output.display(),
            self.state_dir.display(),
            self.listen,
            self.settle_secs,
            self.rescan_hours,
            self.source.len(),
            self.cleanup.enabled,
            self.cleanup.min_age_hours,
            self.cleanup.purge_after_days,
            self.http.settings().summary(),
            self.fonts.only_referenced,
            self.matching.auto_threshold,
            self.matching.margin,
            self.telemetry.log_directive(),
        )
    }

    /// The configuration as the Settings page shows it.
    ///
    /// Proxy URLs keep their scheme and host but lose any credentials. The
    /// two secrets are not part of [`Config`], so they cannot leak here.
    #[must_use]
    pub fn public_view(&self) -> serde_json::Value {
        let mut value = serde_json::to_value(self).unwrap_or_else(|_| serde_json::json!({}));
        for path in [
            "http.proxy",
            "http.anilist.proxy",
            "http.tmdb.proxy",
            "http.jellyfin.proxy",
        ] {
            redact_path(&mut value, path);
        }
        value
    }
}

/// Redact one string value at a dotted path, when it is a proxy URL.
fn redact_path(value: &mut serde_json::Value, path: &str) {
    let mut segments = path.split('.');
    let Some(first) = segments.next() else {
        return;
    };
    let mut current = value.get_mut(first);
    for segment in segments {
        current = current.and_then(|value| value.get_mut(segment));
    }
    if let Some(serde_json::Value::String(text)) = current {
        *text = bakalibrary_telemetry::redact::redact_url(text);
    }
}
