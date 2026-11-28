//! Figment layering: defaults < TOML file < environment.

use std::path::{Path, PathBuf};

use figment::Figment;
use figment::providers::{Format, Serialized, Toml};
use figment::{Profile, value::Dict};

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
    let mut figment = Figment::from(Serialized::defaults(Config::default()));
    if let Some(path) = file {
        if !path.is_file() {
            return Err(ConfigError::MissingFile {
                path: path.to_path_buf(),
            });
        }
        figment = figment.merge(Toml::file(path));
    }
    let overrides: Dict = env::overrides(&lookup)?;
    if !overrides.is_empty() {
        figment = figment.merge(Serialized::from(overrides, Profile::Default));
    }
    // A TOML file that sets an unknown key is accepted; figment drops it on
    // extraction, so a config from a newer version still loads.
    let config: Config = figment.extract()?;
    config.validate()?;
    Ok(Loaded {
        config,
        secrets: Secrets::from_lookup(&lookup),
    })
}
