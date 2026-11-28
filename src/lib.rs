//! bakalibrary root library: the CLI shape, the config layers and the
//! binary's wiring.
//!
//! The pipeline crates are separate members of the workspace; this crate owns
//! only what the binary needs before a stage runs. `inspect` renders the
//! offline report and reads no config. `review`, `pin` and `overrides
//! export|import` open the SQLite store at `state_dir` and read or write the
//! review queue and the override rules. Every other subcommand is a stub.

pub mod cli;
pub mod config;
pub mod error;
pub mod inspect;
pub mod library;
pub mod overrides;

use std::future::Future;
use std::io::Write as _;

use bakalibrary_store::Store;
use cli::{Cli, Command, OverridesCommand};
use error::Error;

/// Load the config, install logging, and dispatch one command.
///
/// `inspect` is handled first: it needs no configuration and no network, so a
/// missing or unreadable config file does not block the report.
///
/// # Errors
///
/// The report could not be built ([`Error::Inspect`]), the config failed to
/// load or validate, a command failed on the store
/// ([`Error::Overrides`], [`Error::Store`]), the runtime could not start, or
/// the command is still a stub ([`Error::NotImplemented`]).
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

    run_command(&command, &loaded.config)
}

fn run_command(command: &Command, config: &config::Config) -> Result<(), Error> {
    match command {
        Command::Review => {
            let url = database_url(config)?;
            let text = blocking(async move {
                let store = Store::connect(&url).await?;
                Ok::<_, Error>(overrides::ReviewReport::load(&store).await?.render())
            })?;
            write_stdout(&text)
        }
        Command::Pin { release, reference } => {
            let url = database_url(config)?;
            let decided_at = time::OffsetDateTime::now_utc();
            let text = blocking(async move {
                let store = Store::connect(&url).await?;
                Ok::<_, Error>(
                    overrides::pin(&store, release, reference, decided_at)
                        .await?
                        .render(),
                )
            })?;
            write_stdout(&text)
        }
        Command::Plan | Command::Apply => {
            let url = database_url(config)?;
            let apply = matches!(command, Command::Apply);
            let text =
                blocking(async move { Ok::<_, Error>(library::run(&url, config, apply).await?) })?;
            write_stdout(&text)
        }
        Command::Overrides { cmd } => {
            let url = database_url(config)?;
            match cmd {
                OverridesCommand::Export { path } => {
                    let text = blocking(async move {
                        let store = Store::connect(&url).await?;
                        let count = overrides::export(&store, path).await?;
                        Ok::<_, Error>(format!(
                            "exported {count} {}\n",
                            overrides::plural(count, "override", "overrides")
                        ))
                    })?;
                    write_stdout(&text)
                }
                OverridesCommand::Import { path } => {
                    let updated_at = time::OffsetDateTime::now_utc();
                    let text = blocking(async move {
                        let store = Store::connect(&url).await?;
                        let count = overrides::import(&store, path, updated_at).await?;
                        Ok::<_, Error>(format!(
                            "imported {count} {}\n",
                            overrides::plural(count, "override", "overrides")
                        ))
                    })?;
                    write_stdout(&text)
                }
            }
        }
        command => Err(Error::NotImplemented {
            command: command.name(),
            phase: command.phase(),
        }),
    }
}

/// The SQLite URL for the store folder: `sqlite://<absolute state_dir>/bakalibrary.db`.
fn database_url(config: &config::Config) -> Result<String, Error> {
    let dir = std::path::absolute(&config.state_dir).map_err(|source| Error::StateDir {
        path: config.state_dir.clone(),
        source,
    })?;
    Ok(format!("sqlite://{}", dir.join("bakalibrary.db").display()))
}

/// Run one future on the multi-threaded runtime the store needs.
fn blocking<F, T>(future: F) -> Result<T, Error>
where
    F: Future<Output = Result<T, Error>>,
{
    let runtime = tokio::runtime::Builder::new_multi_thread()
        .enable_all()
        .build()
        .map_err(Error::Runtime)?;
    runtime.block_on(future)
}

fn write_stdout(text: &str) -> Result<(), Error> {
    let stdout = std::io::stdout();
    stdout
        .lock()
        .write_all(text.as_bytes())
        .map_err(Error::from)
}
