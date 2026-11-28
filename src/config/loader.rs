//! Layered loading with `rune_config`: defaults < TOML file < environment.

use std::path::{Path, PathBuf};

use rune_config::ConfigLoader;

use crate::config::env;
use crate::config::{Config, ConfigError, Loaded, Secrets};

/// TOML file read from the working directory when no `--config` is given.
pub const DEFAULT_CONFIG_FILE: &str = "config.toml";

/// `dir/config.toml`, only when it exists as a file.
#[must_use]
pub fn default_config_file(dir: &Path) -> Option<PathBuf> {
    let path = dir.join(DEFAULT_CONFIG_FILE);
    path.is_file().then_some(path)
}

/// Load the configuration for this process: `file` (or `./config.toml` when
/// it exists) plus the process environment.
///
/// # Errors
///
/// A file that cannot be read or parsed, an environment value with the wrong
/// type, or a value [`Config::validate`] rejects.
pub fn load(file: Option<&Path>) -> Result<Loaded, ConfigError> {
    let selected = file
        .map(Path::to_path_buf)
        .or_else(|| default_config_file(Path::new(".")));
    load_with(selected.as_deref(), |name| std::env::var(name).ok())
}

/// Load from explicit inputs: tests pass a temp file and a closure over a
/// fixed set of variables, so nothing depends on the process environment.
///
/// # Errors
///
/// As [`load`].
pub fn load_with<F>(file: Option<&Path>, lookup: F) -> Result<Loaded, ConfigError>
where
    F: Fn(&str) -> Option<String>,
{
    if let Some(path) = file
        && !path.is_file()
    {
        return Err(ConfigError::MissingFile {
            path: path.to_path_buf(),
        });
    }
    let mapping = env::mapping();
    let vars: Vec<(String, String)> = env::names()
        .filter_map(|name| Some((name.to_owned(), lookup(name)?)))
        .collect();
    let mut builder = ConfigLoader::new().with_defaults_from(&Config::default());
    if let Some(path) = file {
        // Required: a file the caller named (or the discovered
        // `./config.toml`) must exist; checked above either way.
        builder = builder.with_project_file(path, true);
    }
    let loaded = builder.with_env(vars, &mapping).load()?;
    // A TOML file that sets an unknown key is accepted; `Config` has no
    // `deny_unknown_fields`, so it is dropped on deserialization, and a
    // config from a newer version still loads.
    let config: Config = loaded.deserialize()?;
    config.validate()?;
    Ok(Loaded {
        config,
        secrets: Secrets::from_lookup(&lookup),
    })
}
