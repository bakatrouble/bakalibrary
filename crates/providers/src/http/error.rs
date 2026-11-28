//! Typed failures from the HTTP factory.
//!
//! No message repeats a proxy URL. The URL may carry a user and password,
//! and these errors reach the log and the Settings page.

/// A settings value or a client build that cannot be used.
#[derive(Debug, thiserror::Error)]
pub enum HttpError {
    /// A proxy URL has a scheme outside `http`, `https`, `socks5` and
    /// `socks5h`, has no host, or does not parse. The reason names the
    /// problem, never the URL or its credentials.
    #[error("invalid proxy for {provider}: {reason}")]
    InvalidProxy {
        /// `global`, or the provider the override belongs to.
        provider: &'static str,
        /// What is wrong with the URL.
        reason: String,
    },
    /// A non-URL setting cannot be used.
    #[error("invalid HTTP setting {key}: {reason}")]
    InvalidSetting {
        /// Dotted key as in the config file.
        key: &'static str,
        /// What is wrong with the value.
        reason: String,
    },
    /// `reqwest` rejected the assembled client. The reason is the builder
    /// error with its URL stripped, so proxy credentials cannot appear.
    #[error("failed to build the {provider} HTTP client: {reason}")]
    Build {
        /// Provider the client was built for.
        provider: &'static str,
        /// Sanitised `reqwest` error.
        reason: String,
    },
}
