//! Telemetry: the `tracing` subscriber setup and value redaction.
//!
//! Logging is on by default and goes to stdout. The filter comes from
//! [`config::TelemetryConfig::log_filter`] (`info` unless set), so a normal
//! run is quiet. There is no OpenTelemetry exporter: the service is a single
//! process on one host, and every secret that could reach a log line passes
//! [`redact`] first.
//!
//! The crate never reads the environment; the root crate owns configuration.

pub mod config;
pub mod init;
pub mod redact;
