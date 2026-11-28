//! Telemetry settings owned by this crate and flattened into the root config.

use serde::{Deserialize, Serialize};

/// Logging settings ([`Config::telemetry`](crate::config::TelemetryConfig)).
#[derive(Debug, Clone, Deserialize, Serialize)]
#[serde(default)]
pub struct TelemetryConfig {
    /// `tracing` filter (`EnvFilter` syntax, default `info`). Verbose
    /// pipeline tracing: `info,bakalibrary=debug`.
    pub log_filter: String,
}

impl Default for TelemetryConfig {
    fn default() -> Self {
        Self {
            log_filter: "info".to_owned(),
        }
    }
}

impl TelemetryConfig {
    /// The filter as configured, trimmed, with an empty value read as `info`
    /// so a blank environment override cannot silence every log line.
    #[must_use]
    pub fn log_directive(&self) -> &str {
        let directive = self.log_filter.trim();
        if directive.is_empty() {
            "info"
        } else {
            directive
        }
    }

    /// Install the process-wide subscriber for this configuration. A second
    /// call (another test, a nested runtime) is a no-op: `tracing` keeps the
    /// first subscriber.
    pub fn init(&self) {
        crate::init::install(self.log_directive());
    }
}
