//! The fallback-font folder Jellyfin reads for external ASS subtitles.
//!
//! Jellyfin's web player draws ASS in the browser and uses the fonts attached
//! to the video plus one server-wide fallback folder; a font folder next to
//! the `.ass` file is not read. [`FontFolder`] is that global folder (PLAN
//! section 5.12): every release contributes symlinks named
//! `<family>-<style>-<hash8>.<ext>`, identical files collapse into one entry,
//! and each entry counts the releases that still provide it so it survives
//! until the last one disappears.
//!
//! The folder is global, not part of one release's [`DesiredTree`]. The
//! engine registers and unregisters releases as they are reconciled and hands
//! [`FontFolder::desired`] to the sync stage; the manifest stores those paths
//! as global entries.
//!
//! [`DesiredTree`]: crate::DesiredTree
//!
//! Unlike the rest of the layout stage, this module reads the font files and
//! the release's `.ass`/`.ssa` text: the family name and the content hash are
//! only available from the bytes.

pub mod ass;
mod collect;
pub mod face;

use std::collections::{BTreeMap, BTreeSet};

use bakalibrary_schema::DesiredEntry;

use crate::tree::ReleaseFiles;

pub use face::FontFace;

/// The folder under the output root that Jellyfin's fallback-font path names.
pub const FONT_FOLDER: &str = ".fonts";

/// Size above which the startup log and the Dashboard warn: Jellyfin's web
/// player downloads every file in the folder on each playback.
pub const WARNING_BYTES: u64 = 100 * 1024 * 1024;

/// One linked font file in the fallback folder.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct FontLink {
    /// File name inside the folder, without the `.fonts/` prefix.
    pub name: String,
    /// The source file the link points at.
    pub target: String,
    /// The full BLAKE3 hash; [`FontFace::hash8`] is part of the name.
    pub hash: String,
    /// The source file's size in bytes.
    pub size: u64,
    /// Releases that provide this exact file.
    pub releases: BTreeSet<String>,
}

/// A font file or subtitle file the release pass could not use.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct FontIssue {
    /// The source file.
    pub path: String,
    /// What went wrong with it.
    pub problem: FontProblem,
}

impl std::fmt::Display for FontIssue {
    fn fmt(&self, formatter: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(formatter, "{} {}", self.path, self.problem)
    }
}

impl std::error::Error for FontIssue {}

/// Why a file was left out.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum FontProblem {
    /// The file could not be read.
    Unreadable(String),
    /// The bytes are not a readable font face.
    Malformed(String),
}

impl std::fmt::Display for FontProblem {
    fn fmt(&self, formatter: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            Self::Unreadable(reason) => write!(formatter, "cannot be read: {reason}"),
            Self::Malformed(reason) => write!(formatter, "is not a font: {reason}"),
        }
    }
}

impl std::error::Error for FontProblem {}

/// What one release contributed to the folder.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct FontScan {
    /// Font files whose entries were added or refreshed.
    pub linked: usize,
    /// Font files left out by `fonts.only_referenced`.
    pub skipped: usize,
    /// Font and subtitle files that could not be used.
    pub issues: Vec<FontIssue>,
}

impl FontScan {
    /// True when at least one file could not be used.
    #[must_use]
    pub fn has_issues(&self) -> bool {
        !self.issues.is_empty()
    }
}

#[derive(Clone, Debug)]
struct FontEntry {
    name: String,
    size: u64,
    /// Release key -> the source path that release provides.
    providers: BTreeMap<String, String>,
}

/// The global fallback-font folder: one entry per content hash, with the
/// releases that still provide it.
#[derive(Clone, Debug)]
pub struct FontFolder {
    only_referenced: bool,
    entries: BTreeMap<String, FontEntry>,
}

impl FontFolder {
    /// An empty folder. With `only_referenced`, a release's fonts are linked
    /// only when one of its `.ass`/`.ssa` files names the family.
    #[must_use]
    pub fn new(only_referenced: bool) -> Self {
        Self {
            only_referenced,
            entries: BTreeMap::new(),
        }
    }

    /// Whether the referenced-family filter is on.
    #[must_use]
    pub fn only_referenced(&self) -> bool {
        self.only_referenced
    }

    /// Add (or refresh) one release's contribution.
    ///
    /// `release` is the key the engine uses for the release, normally its
    /// path; two releases with identical font bytes share one entry and each
    /// add one reference. Registering a release again replaces its previous
    /// contribution, so a rescan drops fonts it no longer has.
    pub fn register(&mut self, release: &str, files: &ReleaseFiles<'_>) -> FontScan {
        self.unregister(release);
        let mut issues = Vec::new();
        let referenced = if self.only_referenced {
            let (families, problems) = collect::referenced(files);
            issues.extend(problems);
            families
        } else {
            BTreeSet::new()
        };
        let (fonts, problems) = collect::fonts(files);
        issues.extend(problems);

        let mut scan = FontScan {
            issues,
            ..FontScan::default()
        };
        for font in fonts {
            if self.only_referenced
                && !referenced.contains(&ass::normalize_family(&font.face.family))
            {
                scan.skipped += 1;
                continue;
            }
            let name = font.face.link_name(&font.extension);
            self.entries
                .entry(font.face.hash.clone())
                .or_insert_with(|| FontEntry {
                    name,
                    size: font.size,
                    providers: BTreeMap::new(),
                })
                .providers
                .insert(release.to_owned(), font.target);
            scan.linked += 1;
        }
        scan
    }

    /// Drop one release's references; entries whose last release went away
    /// are removed. Returns the number of entries removed.
    pub fn unregister(&mut self, release: &str) -> usize {
        let mut removed = 0;
        self.entries.retain(|_, entry| {
            entry.providers.remove(release);
            let keep = !entry.providers.is_empty();
            if !keep {
                removed += 1;
            }
            keep
        });
        removed
    }

    /// The linked fonts, ordered by name.
    #[must_use]
    pub fn links(&self) -> Vec<FontLink> {
        let mut links: Vec<FontLink> = self
            .entries
            .iter()
            .map(|(hash, entry)| FontLink {
                name: entry.name.clone(),
                target: entry.providers.values().next().cloned().unwrap_or_default(),
                hash: hash.clone(),
                size: entry.size,
                releases: entry.providers.keys().cloned().collect(),
            })
            .collect();
        links.sort_by(|left, right| left.name.cmp(&right.name));
        links
    }

    /// The folder entry and one symlink per linked font. The folder is
    /// always present, even when it holds no font yet, because Jellyfin's
    /// fallback-font path names it.
    #[must_use]
    pub fn desired(&self) -> Vec<DesiredEntry> {
        let mut entries = vec![DesiredEntry::directory(FONT_FOLDER)];
        entries.extend(self.links().into_iter().map(|link| {
            DesiredEntry::symlink(format!("{FONT_FOLDER}/{}", link.name), link.target)
        }));
        entries
    }

    /// The bytes the linked fonts occupy in total.
    #[must_use]
    pub fn total_bytes(&self) -> u64 {
        self.entries
            .values()
            .fold(0_u64, |total, entry| total.saturating_add(entry.size))
    }

    /// The warning for a folder over `limit` bytes, or `None` when it fits.
    ///
    /// Jellyfin's web player downloads the whole folder when the ASS renderer
    /// starts, so the message reports the size and the file count.
    #[must_use]
    pub fn warning(&self, limit: u64) -> Option<String> {
        let total = self.total_bytes();
        if total <= limit {
            return None;
        }
        let tenths = total.saturating_mul(10) / (1024 * 1024);
        let limit_mib = limit / (1024 * 1024);
        Some(format!(
            "fallback font folder {FONT_FOLDER} holds {}.{} MiB in {} files, over the {limit_mib} MiB \
             limit; Jellyfin downloads all of it on every playback",
            tenths / 10,
            tenths % 10,
            self.entries.len()
        ))
    }
}
