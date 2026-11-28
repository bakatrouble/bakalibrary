//! Offline release report for `bakalibrary inspect`.
//!
//! The command walks one source root with the `scan` crate, parses every
//! release with `parse`, associates its sidecars with `sidecar`, and prints
//! what those stages found. Nothing reads the config or the network, so the
//! same output comes from a copy of the corpus and from the live tree.
//!
//! `path` is a source root. With `--root`, it is instead a release folder or
//! a loose file relative to that root (an absolute path inside the root also
//! works), which is how one release is inspected without walking the others.

mod render;
mod report;

pub use report::{Counts, ReleaseReport, Report};

use std::collections::BTreeMap;
use std::io::{self, Write};
use std::path::{Path, PathBuf};

use bakalibrary_parse::{KindHint, ParsedName, parse_name, parse_release};
use bakalibrary_scan::{Release, ReleaseKind, ScannedFile, Scanner};
use bakalibrary_schema::FileRole;
use bakalibrary_sidecar::{Options, associate};

/// What the positional path names.
#[derive(Clone, Debug, PartialEq, Eq)]
enum Scope {
    /// A source root: report every release in it.
    Root(PathBuf),
    /// One release folder or loose file under a source root.
    Release { root: PathBuf, rel_path: PathBuf },
}

/// A report that cannot be built.
#[derive(Debug, thiserror::Error)]
pub enum InspectError {
    /// Reading the tree failed.
    #[error(transparent)]
    Scan(#[from] bakalibrary_scan::ScanError),
    /// The given path could not be read.
    #[error("cannot read {}: {source}", path.display())]
    Path {
        /// The path that failed.
        path: PathBuf,
        /// The underlying error.
        #[source]
        source: std::io::Error,
    },
    /// An absolute path does not sit under the given root.
    #[error("{} is not under the source root", path.display())]
    OutsideRoot {
        /// The path that was given.
        path: PathBuf,
    },
    /// Writing the rendered report to stdout failed.
    #[error("writing the report: {0}")]
    Output(#[from] std::io::Error),
}

/// Build and print the report for `path`.
///
/// # Errors
///
/// The tree cannot be read ([`InspectError::Scan`]), the path does not exist
/// ([`InspectError::Path`]), an absolute path is outside `root`
/// ([`InspectError::OutsideRoot`]), or stdout cannot be written
/// ([`InspectError::Output`]).
pub fn print(path: &Path, root: Option<&Path>) -> Result<(), InspectError> {
    let report = Report::load(path, root)?;
    let stdout = io::stdout();
    stdout.lock().write_all(report.render().as_bytes())?;
    Ok(())
}

impl Report {
    /// Scan and stage `path`, without printing anything.
    ///
    /// # Errors
    ///
    /// As [`print`].
    pub fn load(path: &Path, root: Option<&Path>) -> Result<Self, InspectError> {
        match scope(path, root)? {
            Scope::Root(root) => {
                let scan = Scanner::new(&root).scan()?;
                Ok(Self::build(root, scan.releases, scan.loose))
            }
            Scope::Release { root, rel_path } => {
                let release = Scanner::new(&root).scan_release(&rel_path)?;
                Ok(Self::build(root, vec![release], Vec::new()))
            }
        }
    }

    fn build(root: PathBuf, releases: Vec<Release>, loose: Vec<ScannedFile>) -> Self {
        Self {
            releases: releases
                .into_iter()
                .map(|release| release_report(&root, release))
                .collect(),
            root,
            loose,
        }
    }
}

/// Decide whether `path` is a root or one release.
fn scope(path: &Path, root: Option<&Path>) -> Result<Scope, InspectError> {
    let Some(root) = root else {
        let metadata = std::fs::metadata(path).map_err(|source| InspectError::Path {
            path: path.to_path_buf(),
            source,
        })?;
        if metadata.is_dir() {
            return Ok(Scope::Root(path.to_path_buf()));
        }
        let parent = path
            .parent()
            .filter(|parent| !parent.as_os_str().is_empty())
            .unwrap_or(Path::new("."));
        let name = path.file_name().ok_or_else(|| InspectError::OutsideRoot {
            path: path.to_path_buf(),
        })?;
        return Ok(Scope::Release {
            root: parent.to_path_buf(),
            rel_path: PathBuf::from(name),
        });
    };
    if path.is_absolute() {
        let Ok(rel_path) = path.strip_prefix(root) else {
            return Err(InspectError::OutsideRoot {
                path: path.to_path_buf(),
            });
        };
        return Ok(release_or_root(root, rel_path));
    }
    Ok(release_or_root(root, path))
}

/// `.` and an empty path mean the root itself.
fn release_or_root(root: &Path, rel_path: &Path) -> Scope {
    if rel_path.as_os_str().is_empty() || rel_path == Path::new(".") {
        return Scope::Root(root.to_path_buf());
    }
    Scope::Release {
        root: root.to_path_buf(),
        rel_path: rel_path.to_path_buf(),
    }
}

/// Parse and associate one release.
///
/// Main videos are parsed together, as the matcher will parse them; an extra
/// video is outside that group and is parsed on its own, the way the parse
/// crate's corpus tests treat extras.
fn release_report(root: &Path, release: Release) -> ReleaseReport {
    let videos = release
        .files
        .iter()
        .filter(|file| file.role == FileRole::Video)
        .collect::<Vec<_>>();
    let names = videos
        .iter()
        .map(|file| release_relative(&release, file))
        .collect::<Vec<_>>();
    let refs = names.iter().map(String::as_str).collect::<Vec<_>>();
    let parsed = parse_release(&release.rel_path, &refs);
    let mut keys = videos
        .iter()
        .zip(parsed.files.iter())
        .map(|(file, parsed)| (file.rel_path.clone(), parsed.name.clone()))
        .collect::<BTreeMap<String, ParsedName>>();
    for file in &release.files {
        if file.role == FileRole::Extra {
            let name = parse_name(&release_relative(&release, file));
            keys.insert(file.rel_path.clone(), name);
        }
    }
    let association = associate(root, &release, &Options::default());
    ReleaseReport {
        release,
        parsed,
        keys,
        association,
    }
}

/// The path of `file` relative to its release folder; the root-relative path
/// for a loose release, where there is no folder.
fn release_relative(release: &Release, file: &ScannedFile) -> String {
    if release.kind == ReleaseKind::Loose {
        return file.rel_path.clone();
    }
    Path::new(&file.rel_path)
        .strip_prefix(&release.rel_path)
        .ok()
        .and_then(Path::to_str)
        .map_or_else(|| file.rel_path.clone(), str::to_owned)
}

/// The parsed key of a video: `s01e02`, `e48.5`, or nothing when the name
/// carries no episode number. A file without its own season takes the
/// release's season, as the matcher does for `Hannibal.S03` files.
#[must_use]
pub(crate) fn episode_key(parsed: &ParsedName, fallback_season: Option<u32>) -> Option<String> {
    let episode = parsed.episode?;
    let number = if episode.is_fractional() {
        episode.to_string()
    } else {
        format!("{:02}", episode.whole)
    };
    Some(match parsed.season.or(fallback_season) {
        Some(season) => format!("s{season:02}e{number}"),
        None => format!("e{number}"),
    })
}

/// The kind hint as the report prints it.
#[must_use]
pub(crate) fn kind_name(kind: KindHint) -> &'static str {
    match kind {
        KindHint::Movie => "movie",
        KindHint::Episode => "episode",
        KindHint::Extra => "extra",
    }
}

/// The role as the report prints it.
#[must_use]
pub(crate) fn role_name(role: FileRole) -> &'static str {
    match role {
        FileRole::Video => "video",
        FileRole::Subtitle => "subtitle",
        FileRole::Audio => "audio",
        FileRole::Font => "font",
        FileRole::Extra => "extra",
        FileRole::Image => "image",
        FileRole::Ignored => "ignored",
    }
}
