//! Top-level error: config load failures, the offline report, the override
//! commands and the not-yet-implemented stubs.

use std::path::PathBuf;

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
    /// The explanation's candidates file could not be read or decoded.
    #[error(transparent)]
    Explain(#[from] crate::explain::ExplainError),
    /// An override command failed.
    #[error(transparent)]
    Overrides(#[from] crate::overrides::OverridesError),
    /// Building or applying the library plan failed.
    #[error(transparent)]
    Library(#[from] crate::library::LibraryError),
    /// The HTTP client factory or an outbound client could not be built.
    #[error(transparent)]
    Http(#[from] bakalibrary_providers::http::HttpError),
    /// The watcher could not be built or started.
    #[error(transparent)]
    Watch(#[from] bakalibrary_watch::WatchError),
    /// The service could not start or serve.
    #[error("{0}")]
    Serve(String),
    /// Opening the store or one of its calls failed.
    #[error(transparent)]
    Store(#[from] bakalibrary_store::StoreError),
    /// The state folder could not be made absolute for the SQLite URL.
    #[error("cannot resolve the state folder {}: {source}", path.display())]
    StateDir {
        /// The configured folder.
        path: PathBuf,
        /// The underlying error.
        source: std::io::Error,
    },
    /// The async runtime the command needs could not start.
    #[error("cannot start the async runtime: {0}")]
    Runtime(std::io::Error),
    /// Writing command output to stdout failed.
    #[error("writing to stdout: {0}")]
    Output(#[from] std::io::Error),
    /// The subcommand is a stub for a later PLAN phase.
    #[error("{command} is not implemented yet (PLAN phase {phase})")]
    NotImplemented {
        /// Command name.
        command: &'static str,
        /// Phase that implements it.
        phase: u8,
    },
}
