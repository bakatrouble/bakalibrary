//! The command-line surface: subcommands are stubs until they are implemented.

use std::path::PathBuf;

use clap::{Parser, Subcommand};

/// `bakalibrary` with no subcommand serves.
#[derive(Debug, Parser)]
#[command(
    name = "bakalibrary",
    version,
    about = "Build a Jellyfin library from torrent folders"
)]
pub struct Cli {
    /// TOML config file; `./config.toml` is read when this is absent.
    #[arg(long, global = true, value_name = "PATH")]
    pub config: Option<PathBuf>,

    /// Subcommand. `None` means `serve`.
    #[command(subcommand)]
    pub command: Option<Command>,
}

/// One work mode. `inspect`, `review`, `pin`, `overrides`, `plan`, `apply` and
/// `serve` are implemented; `match` and `refresh` remain stubs until their
/// milestone, which [`Command::phase`] names.
#[derive(Debug, Clone, Default, PartialEq, Eq, Subcommand)]
pub enum Command {
    /// Watch the sources and serve the web UI and API (default).
    #[default]
    Serve,

    /// Print releases, roles, parsed keys and sidecar links for a path.
    Inspect {
        /// Source root to report; with `--root`, a release or loose file.
        path: PathBuf,
        /// Source root `path` is relative to.
        ///
        /// Without it, `path` is a source root and every release in it is
        /// reported. With it, one release folder or loose file is reported:
        /// the value may be relative to the root or an absolute path inside
        /// it.
        #[arg(long, value_name = "PATH")]
        root: Option<PathBuf>,
    },

    /// Explain how one release name scores against the provider candidates.
    ///
    /// Prints the parsed fields, the matcher's signals and every scored
    /// candidate with its adjustment terms. Candidates come from the configured
    /// providers, or from a JSON file of candidates with `--candidates`, which
    /// needs no config and no network.
    Explain {
        /// Release folder name, as the source root holds it.
        name: String,
        /// JSON file of candidates to score instead of searching the providers.
        #[arg(long, value_name = "FILE")]
        candidates: Option<PathBuf>,
        /// How many scored candidates to print.
        #[arg(long, default_value_t = 10, value_name = "N")]
        limit: usize,
    },

    /// Match releases against the providers; writes nothing.
    Match {
        /// Compute the candidates without storing a decision.
        #[arg(long)]
        dry_run: bool,
    },

    /// List releases waiting for a review decision.
    Review,

    /// Pin a release to a provider ref (`anilist:12345`, `tmdb-tv:1396`).
    Pin {
        /// Release path, relative to its source root.
        release: String,
        /// Provider ref.
        #[arg(value_name = "REF")]
        reference: String,
    },

    /// Print the operations the output tree needs; writes nothing.
    Plan,

    /// Apply the planned operations to the output tree.
    Apply,

    /// Refresh metadata for one release.
    Refresh {
        /// Release path, relative to its source root.
        release: String,
    },

    /// Copy overrides to or from a TOML file.
    Overrides {
        /// `export` or `import`.
        #[command(subcommand)]
        cmd: OverridesCommand,
    },
}

/// The `overrides` subcommands.
#[derive(Debug, Clone, PartialEq, Eq, Subcommand)]
pub enum OverridesCommand {
    /// Write every override to a TOML file.
    Export {
        /// Destination file.
        path: PathBuf,
    },
    /// Read overrides from a TOML file.
    Import {
        /// Source file.
        path: PathBuf,
    },
}

impl Command {
    /// Stable command name for logs and the stub error.
    #[must_use]
    pub fn name(&self) -> &'static str {
        match self {
            Self::Serve => "serve",
            Self::Inspect { .. } => "inspect",
            Self::Explain { .. } => "explain",
            Self::Match { .. } => "match",
            Self::Review => "review",
            Self::Pin { .. } => "pin",
            Self::Plan => "plan",
            Self::Apply => "apply",
            Self::Refresh { .. } => "refresh",
            Self::Overrides { cmd } => cmd.name(),
        }
    }

    /// milestone that implements the command.
    #[must_use]
    pub fn phase(&self) -> u8 {
        match self {
            Self::Inspect { .. } | Self::Explain { .. } => 2,
            Self::Match { .. } | Self::Review | Self::Pin { .. } | Self::Overrides { .. } => 4,
            Self::Plan | Self::Apply => 5,
            Self::Refresh { .. } | Self::Serve => 6,
        }
    }
}

impl OverridesCommand {
    /// Stable subcommand name for logs and the stub error.
    #[must_use]
    pub fn name(&self) -> &'static str {
        match self {
            Self::Export { .. } => "overrides export",
            Self::Import { .. } => "overrides import",
        }
    }
}
