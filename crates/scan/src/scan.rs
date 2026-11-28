//! Reading a source root and grouping its top-level entries into releases.

use std::collections::HashSet;
use std::fs;
use std::path::{Component, Path, PathBuf};

use bakalibrary_schema::FileRole;
use tracing::warn;
use walkdir::WalkDir;

use crate::classify::{self, FolderClass};
use crate::error::ScanError;
use crate::ignore::{IgnoreGlobs, Matcher};
use crate::release::{Release, ReleaseKind, ScannedFile, SourceScan, group_loose};
use crate::snapshot::Snapshot;

/// A scanner bound to one source root.
///
/// The root is not read until [`Scanner::scan`] or [`Scanner::scan_release`]
/// is called, so a scanner can be built at startup and used when the root is
/// mounted.
#[derive(Clone, Debug)]
pub struct Scanner {
    root: PathBuf,
    ignore: IgnoreGlobs,
}

impl Scanner {
    /// A scanner for `root` with the default ignore globs.
    pub fn new(root: impl Into<PathBuf>) -> Self {
        Self {
            root: root.into(),
            ignore: IgnoreGlobs::default(),
        }
    }

    /// Replace the ignore globs. The given set replaces the defaults.
    #[must_use]
    pub fn with_ignore(mut self, ignore: IgnoreGlobs) -> Self {
        self.ignore = ignore;
        self
    }

    /// The root this scanner reads.
    #[must_use]
    pub fn root(&self) -> &Path {
        &self.root
    }

    /// Every release under the root, plus the loose files that belong to none.
    ///
    /// Top-level folders are releases even when empty, so cleanup can list an
    /// empty release. Top-level ignored folders are skipped entirely.
    pub fn scan(&self) -> Result<SourceScan, ScanError> {
        self.ensure_root()?;
        let matcher = self.ignore.compile()?;
        let (folders, root_files) = self.read_root(&matcher)?;
        let mut releases = Vec::with_capacity(folders.len());
        for folder in folders {
            releases.push(self.collect_dir(&folder, &matcher)?);
        }
        let (loose_releases, loose) = group_loose(classify_files(root_files));
        releases.extend(loose_releases);
        releases.sort_by(|left, right| left.rel_path.cmp(&right.rel_path));
        Ok(SourceScan { releases, loose })
    }

    /// Rescan one release: a top-level folder or a loose root file.
    ///
    /// A loose sidecar returns the release it belongs to. A path that is not
    /// a release under this root is [`ScanError::NotARelease`].
    pub fn scan_release(&self, rel_path: &Path) -> Result<Release, ScanError> {
        validate_release_path(rel_path)?;
        self.ensure_root()?;
        let matcher = self.ignore.compile()?;
        let absolute = self.root.join(rel_path);
        let metadata = match fs::symlink_metadata(&absolute) {
            Ok(metadata) => metadata,
            Err(error) if error.kind() == std::io::ErrorKind::NotFound => {
                return Err(ScanError::NotARelease(rel_path.display().to_string()));
            }
            Err(source) => {
                return Err(ScanError::Io {
                    path: absolute,
                    source,
                });
            }
        };
        if metadata.is_dir() {
            if rel_path.components().count() != 1 || matcher.is_ignored(rel_path) {
                return Err(ScanError::NotARelease(rel_path.display().to_string()));
            }
            self.collect_dir(&utf8(rel_path)?, &matcher)
        } else if metadata.is_file() {
            let wanted = utf8(rel_path)?;
            let (_, root_files) = self.read_root(&matcher)?;
            let (releases, _) = group_loose(classify_files(root_files));
            releases
                .into_iter()
                .find(|release| release.rel_path == wanted || release.file(&wanted).is_some())
                .ok_or(ScanError::NotARelease(wanted))
        } else {
            Err(ScanError::NotARelease(rel_path.display().to_string()))
        }
    }

    fn ensure_root(&self) -> Result<(), ScanError> {
        match fs::metadata(&self.root) {
            Ok(metadata) if metadata.is_dir() => Ok(()),
            Ok(_) => Err(ScanError::NotADirectory(self.root.clone())),
            Err(error) if error.kind() == std::io::ErrorKind::NotFound => {
                Err(ScanError::NotADirectory(self.root.clone()))
            }
            Err(source) => Err(ScanError::Io {
                path: self.root.clone(),
                source,
            }),
        }
    }

    /// Read the top level: release folders and the raw files beside them.
    fn read_root(&self, matcher: &Matcher) -> Result<(Vec<String>, Vec<RawEntry>), ScanError> {
        let mut folders = Vec::new();
        let mut files = Vec::new();
        for entry in read_dir(&self.root)? {
            let path = entry.path();
            let name = PathBuf::from(entry.file_name());
            let file_type = entry.file_type().map_err(io(&path))?;
            if file_type.is_dir() {
                if !matcher.is_ignored(&name) {
                    folders.push(utf8(&name)?);
                }
                continue;
            }
            if !file_type.is_file() && !file_type.is_symlink() {
                warn!(path = %path.display(), "skipping special file at the source root");
                continue;
            }
            let metadata = entry.metadata().map_err(io(&path))?;
            files.push(RawEntry {
                rel_path: utf8(&name)?,
                in_release: name.clone(),
                snapshot: Snapshot::read(&metadata, &path)?,
                folder: FolderClass::Main,
                ignored: file_type.is_symlink() || matcher.is_ignored(&name),
            });
        }
        Ok((folders, files))
    }

    /// Walk one release folder.
    fn collect_dir(&self, folder: &str, matcher: &Matcher) -> Result<Release, ScanError> {
        let base = self.root.join(folder);
        let mut raw = Vec::new();
        for entry in WalkDir::new(&base).sort_by_file_name().follow_links(false) {
            let entry = entry.map_err(|source| ScanError::Walk {
                path: base.clone(),
                source,
            })?;
            if entry.depth() == 0 {
                continue;
            }
            let path = entry.path();
            let file_type = entry.file_type();
            if file_type.is_dir() {
                continue;
            }
            if !file_type.is_file() && !file_type.is_symlink() {
                warn!(path = %path.display(), "skipping special file in a release");
                continue;
            }
            let Ok(in_release) = path.strip_prefix(&base) else {
                continue;
            };
            let root_relative = path.strip_prefix(&self.root).unwrap_or(path);
            let metadata = entry.metadata().map_err(|source| ScanError::Walk {
                path: path.to_path_buf(),
                source,
            })?;
            raw.push(RawEntry {
                rel_path: utf8(root_relative)?,
                in_release: in_release.to_path_buf(),
                snapshot: Snapshot::read(&metadata, path)?,
                folder: classify::folder_class(in_release.parent().unwrap_or(Path::new(""))),
                ignored: file_type.is_symlink() || matcher.is_ignored(in_release),
            });
        }
        Ok(Release {
            rel_path: folder.to_owned(),
            kind: ReleaseKind::Directory,
            files: classify_files(raw),
        })
    }
}

/// One entry before its role is known.
struct RawEntry {
    rel_path: String,
    /// Path relative to the release folder, or the file name for a loose file.
    in_release: PathBuf,
    snapshot: Snapshot,
    folder: FolderClass,
    ignored: bool,
}

/// Turn raw entries into files, with `.sub` roles resolved against their
/// `.idx` companions, then sort them by path.
fn classify_files(raw: Vec<RawEntry>) -> Vec<ScannedFile> {
    let idx: HashSet<PathBuf> = raw
        .iter()
        .filter(|entry| has_extension(&entry.in_release, "idx"))
        .map(|entry| entry.in_release.clone())
        .collect();
    let mut files: Vec<ScannedFile> = raw
        .into_iter()
        .map(|entry| {
            let role = if entry.ignored {
                FileRole::Ignored
            } else {
                let has_idx = has_extension(&entry.in_release, "sub")
                    && idx.contains(&entry.in_release.with_extension("idx"));
                classify::role(&entry.in_release, entry.folder, has_idx)
            };
            ScannedFile {
                rel_path: entry.rel_path,
                role,
                folder: entry.folder,
                snapshot: entry.snapshot,
            }
        })
        .collect();
    files.sort_by(|left, right| left.rel_path.cmp(&right.rel_path));
    files
}

fn has_extension(path: &Path, extension: &str) -> bool {
    path.extension()
        .and_then(|value| value.to_str())
        .is_some_and(|value| value.eq_ignore_ascii_case(extension))
}

fn read_dir(path: &Path) -> Result<Vec<fs::DirEntry>, ScanError> {
    let entries = fs::read_dir(path).map_err(io(path))?;
    let mut entries: Vec<fs::DirEntry> = entries.collect::<Result<_, _>>().map_err(io(path))?;
    entries.sort_by_key(fs::DirEntry::file_name);
    Ok(entries)
}

fn validate_release_path(rel_path: &Path) -> Result<(), ScanError> {
    if rel_path.as_os_str().is_empty()
        || rel_path
            .components()
            .any(|component| !matches!(component, Component::Normal(_)))
    {
        return Err(ScanError::InvalidReleasePath(
            rel_path.display().to_string(),
        ));
    }
    Ok(())
}

fn utf8(path: &Path) -> Result<String, ScanError> {
    path.to_str()
        .map(str::to_owned)
        .ok_or_else(|| ScanError::NonUtf8Path(path.to_path_buf()))
}

fn io(path: &Path) -> impl FnOnce(std::io::Error) -> ScanError + '_ {
    move |source| ScanError::Io {
        path: path.to_path_buf(),
        source,
    }
}
