//! bakalibrary root library: the CLI shape, the config layers and the
//! binary's wiring.
//!
//! The pipeline crates are separate members of the workspace; this crate owns
//! only what the binary needs before a stage runs. At this stage every
//! subcommand is a stub, so [`run`] loads and validates the config, installs
//! telemetry, then reports the phase that implements the command.

pub mod cli;
pub mod config;
pub mod error;

use cli::Cli;
use error::Error;

/// Load the config, install logging, and dispatch one command.
///
/// # Errors
///
/// The config failed to load or validate, or the command is still a stub
/// ([`Error::NotImplemented`]).
pub fn run(cli: &Cli) -> Result<(), Error> {
    let loaded = config::load(cli.config.as_deref())?;
    // Installed once, before the first log line; the filter comes from the
    // merged config, so the environment can turn tracing up.
    loaded.config.telemetry.init();
    tracing::debug!("config: {}", loaded.config.summary());
    tracing::debug!("secrets: {}", loaded.secrets.summary());

    let command = cli.command.clone().unwrap_or_default();
    Err(Error::NotImplemented {
        command: command.name(),
        phase: command.phase(),
    })
}
