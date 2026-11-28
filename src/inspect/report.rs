//! The data behind the offline release report.
//!
//! One [`ReleaseReport`] holds a scanned release, its parse result, the parsed
//! key of every video and its sidecar association. [`Report`] adds the source
//! root, the root-level files that belong to no release, and the totals the
//! rendered text prints.

use std::collections::BTreeMap;
use std::path::PathBuf;

use bakalibrary_parse::{ParsedName, ParsedRelease};
use bakalibrary_scan::{Release, ScannedFile};
use bakalibrary_schema::FileRole;
use bakalibrary_sidecar::Association;

/// Everything one `inspect` run found.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Report {
    /// The source root the paths are relative to.
    pub root: PathBuf,
    /// Folder releases and loose releases, sorted by path.
    pub releases: Vec<ReleaseReport>,
    /// Root-level files that belong to no release.
    pub loose: Vec<ScannedFile>,
}

/// One release with the results of every offline stage.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ReleaseReport {
    /// The scanned release and its files.
    pub release: Release,
    /// The release-wide parse: titles, season, kind and episode span.
    pub parsed: ParsedRelease,
    /// The parsed name of every video, keyed by root-relative path.
    pub keys: BTreeMap<String, ParsedName>,
    /// The sidecar links and orphans.
    pub association: Association,
}

/// Totals over a whole [`Report`].
///
/// The role counts cover every file the scan returned, loose files and
/// ignored files included, so they add up to `files`.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Counts {
    /// Releases, folder and loose.
    pub releases: usize,
    /// Every file in every release and the loose files.
    pub files: usize,
    /// Files with [`FileRole::Video`].
    pub videos: usize,
    /// Files with [`FileRole::Subtitle`].
    pub subtitles: usize,
    /// Files with [`FileRole::Audio`].
    pub audio: usize,
    /// Files with [`FileRole::Font`].
    pub fonts: usize,
    /// Files with [`FileRole::Extra`].
    pub extras: usize,
    /// Files with [`FileRole::Image`].
    pub images: usize,
    /// Files with [`FileRole::Ignored`].
    pub ignored: usize,
    /// Linked sidecars.
    pub links: usize,
    /// Sidecars no rule could link.
    pub orphans: usize,
}

impl Report {
    /// Count the releases, roles, links and orphans.
    #[must_use]
    pub fn counts(&self) -> Counts {
        let mut counts = Counts {
            releases: self.releases.len(),
            ..Counts::default()
        };
        for release in &self.releases {
            for file in &release.release.files {
                counts.add(file.role);
            }
            counts.links += release.association.links.len();
            counts.orphans += release.association.orphans.len();
        }
        for file in &self.loose {
            counts.add(file.role);
        }
        counts
    }
}

impl Counts {
    fn add(&mut self, role: FileRole) {
        self.files += 1;
        match role {
            FileRole::Video => self.videos += 1,
            FileRole::Subtitle => self.subtitles += 1,
            FileRole::Audio => self.audio += 1,
            FileRole::Font => self.fonts += 1,
            FileRole::Extra => self.extras += 1,
            FileRole::Image => self.images += 1,
            FileRole::Ignored => self.ignored += 1,
        }
    }
}
