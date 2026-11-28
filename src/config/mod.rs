//! Service configuration: the typed settings, figment loading and validation.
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
//! The two secrets ([`Secrets`]) come only from `BAKALIBRARY_TMDB_TOKEN` and
//! `BAKALIBRARY_JELLYFIN_API_KEY`; a TOML key with either name is ignored.
//! Nothing in this module logs a secret: [`Config::summary`] and
//! [`Secrets::summary`] report set/unset and masked proxy URLs only.

mod env;
mod loader;
mod naming;
mod secrets;
mod source;

use std::net::{Ipv4Addr, SocketAddr};
use std::path::PathBuf;

use bakalibrary_telemetry::config::TelemetryConfig;
use bakalibrary_telemetry::redact::redact_url;
use serde::{Deserialize, Serialize};

pub use loader::{DEFAULT_CONFIG_FILE, load, load_with};
pub use naming::{AnimeAltTitle, AnimeTitle, NamingConfig, TmdbTitle};
pub use secrets::Secrets;
pub use source::{SourceConfig, SourceDefault, SourceKind};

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
    /// Matching thresholds.
    pub matching: MatchingConfig,
    /// Output naming choices.
    pub naming: NamingConfig,
    /// Logging.
    pub telemetry: TelemetryConfig,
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
            matching: MatchingConfig::default(),
            naming: NamingConfig::default(),
            telemetry: TelemetryConfig::default(),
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

/// Outbound HTTP: one global proxy plus a per-provider override.
#[derive(Debug, Clone, Deserialize, Serialize)]
#[serde(default)]
pub struct HttpConfig {
    /// Proxy URL used for every scheme.
    pub proxy: Option<String>,
    /// Hosts and domains that skip the proxy.
    pub no_proxy: Vec<String>,
    /// Connect and request timeout, in seconds.
    pub timeout_secs: u64,
    /// AniList override (`[http.anilist]`).
    pub anilist: ProviderHttp,
    /// TMDB override (`[http.tmdb]`).
    pub tmdb: ProviderHttp,
    /// Jellyfin override (`[http.jellyfin]`).
    pub jellyfin: ProviderHttp,
}

impl Default for HttpConfig {
    fn default() -> Self {
        Self {
            proxy: None,
            no_proxy: vec![
                "localhost".to_owned(),
                "127.0.0.1".to_owned(),
                "::1".to_owned(),
            ],
            timeout_secs: 30,
            anilist: ProviderHttp::default(),
            tmdb: ProviderHttp::default(),
            jellyfin: ProviderHttp::default(),
        }
    }
}

/// One provider's proxy override. `proxy = "none"` forces a direct
/// connection; an unset value uses the global proxy.
#[derive(Debug, Clone, Default, Deserialize, Serialize)]
#[serde(default)]
pub struct ProviderHttp {
    /// Proxy URL for this provider only.
    pub proxy: Option<String>,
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
    /// A layer failed to read or deserialize (the figment message names the
    /// file or environment variable). Boxed because figment's own error type
    /// is large and every helper in this module returns this enum.
    #[error(transparent)]
    Figment(Box<figment::Error>),
    /// An environment value does not have the type of its key.
    #[error("invalid value for {name}: {value:?} ({reason})")]
    Env {
        /// Environment variable name.
        name: &'static str,
        /// Offending value.
        value: String,
        /// What is wrong with it.
        reason: String,
    },
    /// A setting is present but cannot be used.
    #[error("invalid configuration: {key}: {reason}")]
    Invalid {
        /// TOML-style key.
        key: &'static str,
        /// What is wrong with it.
        reason: String,
    },
}

impl From<figment::Error> for ConfigError {
    fn from(err: figment::Error) -> Self {
        Self::Figment(Box::new(err))
    }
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
        require_at_least_one("http.timeout_secs", self.http.timeout_secs)?;
        require_range("matching.auto_threshold", self.matching.auto_threshold)?;
        require_range("matching.margin", self.matching.margin)?;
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
        let proxy = self
            .http
            .proxy
            .as_deref()
            .map_or_else(|| "unset".to_owned(), redact_url);
        format!(
            "output={} state_dir={} listen={} settle_secs={} rescan_hours={} sources={} \
             cleanup={{enabled:{}, min_age_hours:{}, purge_after_days:{}}} \
             http={{proxy:{}, no_proxy:{:?}, timeout_secs:{}}} \
             matching={{auto_threshold:{}, margin:{}}} log_filter={:?}",
            self.output.display(),
            self.state_dir.display(),
            self.listen,
            self.settle_secs,
            self.rescan_hours,
            self.source.len(),
            self.cleanup.enabled,
            self.cleanup.min_age_hours,
            self.cleanup.purge_after_days,
            proxy,
            self.http.no_proxy,
            self.http.timeout_secs,
            self.matching.auto_threshold,
            self.matching.margin,
            self.telemetry.log_directive(),
        )
    }
}
