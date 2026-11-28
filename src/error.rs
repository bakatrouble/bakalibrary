//! Top-level error: config load failures, the offline report and the
//! not-yet-implemented stubs.

use thiserror::Error;

/// Error returned by [`run`](crate::run).
#[derive(Debug, Error)]
pub enum Error {
    /// Configuration failed to load or validate at startup.
    #[error(transparent)]
    Config(#[from] crate::config::ConfigError),
    /// The offline release report could not be built or printed.
    #[error(transparent)]
    Inspect(#[from] crate::inspect::InspectError),
    /// The subcommand is a stub for a later PLAN phase.
    #[error("{command} is not implemented yet (PLAN phase {phase})")]
    NotImplemented {
        /// Command name.
        command: &'static str,
        /// Phase that implements it.
        phase: u8,
    },
}
