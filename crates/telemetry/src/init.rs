//! `tracing` subscriber installation.

use tracing_subscriber::EnvFilter;

/// Parse a log directive as a `tracing` `EnvFilter`, falling back to `info`
/// on syntax errors: a bad filter must not stop the service from starting.
#[must_use]
pub fn parse_log_filter(directive: &str) -> EnvFilter {
    let directive = directive.trim();
    let directive = if directive.is_empty() {
        "info"
    } else {
        directive
    };
    directive.parse().unwrap_or_else(|_| "info".into())
}

/// Install the fmt subscriber with `directive`. The return value of
/// `try_init` is ignored on purpose: when a subscriber is already installed
/// (a second call, or a harness that set its own), the existing one stays.
pub(crate) fn install(directive: &str) {
    let _ = tracing_subscriber::fmt()
        .with_env_filter(parse_log_filter(directive))
        .try_init();
}
