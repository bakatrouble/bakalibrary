//! bakalibrary root library: the CLI shape, the config layers and the
//! binary's wiring.
//!
//! The pipeline crates are separate members of the workspace; this crate owns
//! only what the binary needs before a stage runs. `inspect` renders the
//! offline report and reads no config; every other subcommand is a stub, so
//! [`run`] loads and validates the config, installs telemetry, then reports
//! the phase that implements the command.

pub mod cli;
pub mod config;
pub mod error;
pub mod inspect;

use cli::{Cli, Command};
use error::Error;

/// Load the config, install logging, and dispatch one command.
///
/// `inspect` is handled first: it needs no configuration and no network, so a
/// missing or unreadable config file does not block the report.
///
/// # Errors
///
/// The report could not be built ([`Error::Inspect`]), the config failed to
/// load or validate, or the command is still a stub
/// ([`Error::NotImplemented`]).
pub fn run(cli: &Cli) -> Result<(), Error> {
    let command = cli.command.clone().unwrap_or_default();
    if let Command::Inspect { path, root } = &command {
        return inspect::print(path, root.as_deref()).map_err(Error::from);
    }
    let loaded = config::load(cli.config.as_deref())?;
    // Installed once, before the first log line; the filter comes from the
    // merged config, so the environment can turn tracing up.
    loaded.config.telemetry.init();
    tracing::debug!("config: {}", loaded.config.summary());
    tracing::debug!("secrets: {}", loaded.secrets.summary());

    Err(Error::NotImplemented {
        command: command.name(),
        phase: command.phase(),
    })
}
