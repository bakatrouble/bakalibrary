//! Releases and the files they hold.
//!
//! A release is a top-level folder, or a loose video at the root together with
//! the loose sidecars that share its stem. [`Release::has_video`] counts an
//! extra video as present so a folder holding only creditless OP/EDs is not
//! offered for cleanup, while [`Release::main_videos`] leaves extras out for
//! sidecar association.

use std::collections::BTreeMap;
use std::path::Path;

use bakalibrary_schema::FileRole;

use crate::classify::FolderClass;
use crate::snapshot::Snapshot;

/// How a release is stored in the source tree.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ReleaseKind {
    /// A top-level folder under the source root.
    Directory,
    /// A loose video at the root, with its loose sidecars.
    Loose,
}

/// One file inside a release.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ScannedFile {
    /// Path relative to the source root.
    pub rel_path: String,
    /// What the file is, after the ignore globs and folder rules.
    pub role: FileRole,
    /// The class of its folder inside the release.
    pub folder: FolderClass,
    /// Size, mtime and inode at this scan.
    pub snapshot: Snapshot,
}

/// One release and every file found in it, ignored files included so the web
/// UI can show why a file was skipped.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Release {
    /// Folder path relative to the source root, or the loose video's path.
    pub rel_path: String,
    /// Folder release or loose video.
    pub kind: ReleaseKind,
    /// Files sorted by [`ScannedFile::rel_path`].
    pub files: Vec<ScannedFile>,
}

impl Release {
    /// True when the release holds any video, extras included. Cleanup uses
    /// this, so an `NC`-only folder is not listed as video-less.
    #[must_use]
    pub fn has_video(&self) -> bool {
        self.files
            .iter()
            .any(|file| matches!(file.role, FileRole::Video | FileRole::Extra))
    }

    /// The videos sidecar association may claim: extras are not counted.
    pub fn main_videos(&self) -> impl Iterator<Item = &ScannedFile> {
        self.files
            .iter()
            .filter(|file| file.role == FileRole::Video)
    }

    /// The file with this root-relative path, if the release holds it.
    #[must_use]
    pub fn file(&self, rel_path: &str) -> Option<&ScannedFile> {
        self.files.iter().find(|file| file.rel_path == rel_path)
    }
}

/// The result of scanning one source root.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct SourceScan {
    /// Folder releases and loose releases, sorted by path.
    pub releases: Vec<Release>,
    /// Root-level files that belong to no release: incomplete downloads,
    /// stray keys and orphaned subtitles.
    pub loose: Vec<ScannedFile>,
}

/// Group root-level files into loose releases.
///
/// Every video anchors one release. A non-video file joins the video with the
/// longest stem that prefixes its own stem at a word boundary; anything left
/// is returned as a loose file.
pub(crate) fn group_loose(files: Vec<ScannedFile>) -> (Vec<Release>, Vec<ScannedFile>) {
    let mut videos: Vec<(String, String)> = files
        .iter()
        .filter(|file| file.role == FileRole::Video)
        .filter_map(|file| Some((file_stem(&file.rel_path)?.to_owned(), file.rel_path.clone())))
        .collect();
    videos.sort();

    let mut releases: BTreeMap<String, Release> = BTreeMap::new();
    for (_, rel_path) in &videos {
        releases.insert(
            rel_path.clone(),
            Release {
                rel_path: rel_path.clone(),
                kind: ReleaseKind::Loose,
                files: Vec::new(),
            },
        );
    }

    let mut loose = Vec::new();
    for file in files {
        if file.role == FileRole::Video {
            if let Some(release) = releases.get_mut(&file.rel_path) {
                release.files.push(file);
            }
            continue;
        }
        let owner = file_stem(&file.rel_path).and_then(|stem| longest_owner(&videos, stem));
        match owner.and_then(|owner| releases.get_mut(owner)) {
            Some(release) => release.files.push(file),
            None => loose.push(file),
        }
    }

    let mut releases: Vec<Release> = releases.into_values().collect();
    for release in &mut releases {
        release
            .files
            .sort_by(|left, right| left.rel_path.cmp(&right.rel_path));
    }
    loose.sort_by(|left, right| left.rel_path.cmp(&right.rel_path));
    (releases, loose)
}

fn file_stem(rel_path: &str) -> Option<&str> {
    Path::new(rel_path)
        .file_stem()
        .and_then(|stem| stem.to_str())
}

fn longest_owner<'a>(videos: &'a [(String, String)], sidecar_stem: &str) -> Option<&'a str> {
    videos
        .iter()
        .filter(|(stem, _)| shares_stem(stem, sidecar_stem))
        .max_by_key(|(stem, _)| stem.len())
        .map(|(_, rel_path)| rel_path.as_str())
}

/// True when `sidecar_stem` is `video_stem` or extends it at a word boundary,
/// so `Movie.rus` belongs to `Movie` but `MovieNight` does not.
pub(crate) fn shares_stem(video_stem: &str, sidecar_stem: &str) -> bool {
    let Some(rest) = sidecar_stem.strip_prefix(video_stem) else {
        return false;
    };
    rest.is_empty() || matches!(rest.chars().next(), Some('.' | ' ' | '_' | '-' | '[' | '('))
}
