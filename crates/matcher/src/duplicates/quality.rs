//! The duplicate ranking: source order from the config, resolution, version.
//!
//! `naming.release_rank` is a best-first list of source names. Anitomy reports
//! sources as it finds them (`BDRip`, `BluRay`, `WEB-DL`, `WEBRip`, `HDTV`),
//! so both sides are reduced to a lowercase alphanumeric token before they are
//! compared, and a small alias table folds one family together: `BluRay`,
//! `BD`, `BDREMUX` and `REMUX` are the `bdrip` family, bare `Web` and `WebDL`
//! are `webdl`, `HDTVRip` and `TVRip` are `hdtv`, and the DVD rips are
//! `dvdrip`.

use std::cmp::Ordering;

use bakalibrary_parse::ParsedRelease;

use super::{DuplicateReason, ReleaseClaim, ReleaseQuality};

/// The best-first source order a duplicate decision uses.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Ranking {
    sources: Vec<String>,
}

impl Ranking {
    /// Build the ranking from a configured best-first source list.
    ///
    /// Every entry is canonicalised, blank entries are dropped, and a repeated
    /// source keeps its first position. An empty list ranks every source
    /// equally, which leaves the resolution and the version to decide.
    #[must_use]
    pub fn new(sources: impl IntoIterator<Item = String>) -> Self {
        let mut ranked: Vec<String> = Vec::new();
        for source in sources {
            let canonical = canonical_source(&source);
            if canonical.is_empty() || ranked.contains(&canonical) {
                continue;
            }
            ranked.push(canonical);
        }
        Self { sources: ranked }
    }

    /// Order two claims for the same slot: the better release sorts first.
    #[must_use]
    pub fn compare(&self, left: &ReleaseClaim, right: &ReleaseClaim) -> Ordering {
        right
            .preferred
            .cmp(&left.preferred)
            .then_with(|| {
                self.source_rank(left.quality.source.as_deref())
                    .cmp(&self.source_rank(right.quality.source.as_deref()))
            })
            .then_with(|| height(&right.quality).cmp(&height(&left.quality)))
            .then_with(|| version(&right.quality).cmp(&version(&left.quality)))
            .then_with(|| right.current.cmp(&left.current))
            .then_with(|| left.release.cmp(&right.release))
    }

    /// Why `duplicate` lost to `winner`.
    #[must_use]
    pub fn reason(&self, winner: &ReleaseClaim, duplicate: &ReleaseClaim) -> DuplicateReason {
        if winner.preferred != duplicate.preferred {
            return DuplicateReason::Override;
        }
        if self.source_rank(winner.quality.source.as_deref())
            < self.source_rank(duplicate.quality.source.as_deref())
        {
            return DuplicateReason::Source;
        }
        if height(&winner.quality) > height(&duplicate.quality) {
            return DuplicateReason::Resolution;
        }
        if version(&winner.quality) > version(&duplicate.quality) {
            return DuplicateReason::Version;
        }
        DuplicateReason::Tie
    }

    /// The configured position of a source; an unlisted source ranks after
    /// every listed one and a missing source after that.
    fn source_rank(&self, source: Option<&str>) -> usize {
        let Some(source) = source else {
            return self.sources.len() + 1;
        };
        let canonical = canonical_source(source);
        self.sources
            .iter()
            .position(|listed| *listed == canonical)
            .unwrap_or(self.sources.len())
    }
}

impl ReleaseQuality {
    /// The quality of a parsed release: the release-wide source and
    /// resolution, and the highest version any of its files carries.
    #[must_use]
    pub fn from_parsed(parsed: &ParsedRelease) -> Self {
        Self {
            source: parsed.source.clone(),
            resolution: parsed.resolution.clone(),
            version: parsed
                .files
                .iter()
                .filter_map(|file| file.name.release_version)
                .max(),
        }
    }
}

/// Reduce a source token to the form the ranking compares: lowercase, letters
/// and digits only, folded into its family (`BluRay` becomes `bdrip`).
#[must_use]
pub fn canonical_source(raw: &str) -> String {
    let token: String = raw
        .chars()
        .filter(char::is_ascii_alphanumeric)
        .map(|character| character.to_ascii_lowercase())
        .collect();
    source_family(&token).to_owned()
}

/// Fold the names one source is written under onto the config's spelling.
fn source_family(token: &str) -> &str {
    match token {
        "bd" | "bluray" | "bdremux" | "remux" => "bdrip",
        "web" | "webdl" => "webdl",
        "hdtvrip" | "tvrip" => "hdtv",
        "dvd" | "dvd5" | "dvd9" | "dvdrip" => "dvdrip",
        _ => token,
    }
}

/// The pixel height of a resolution token: `4K`, `1080p`, `1920x1080`, `720`.
///
/// anitomy reports `4K` as its own keyword rather than the numeric
/// `2160p`; both are the same height.
#[must_use]
pub fn resolution_height(raw: &str) -> Option<u32> {
    let trimmed = raw.trim();
    if trimmed.eq_ignore_ascii_case("4k") {
        return Some(2160);
    }
    let stripped = trimmed.trim_end_matches(['p', 'i', 'P', 'I']);
    let height = stripped
        .split_once(['x', 'X', '×'])
        .map_or(stripped, |(_, height)| height);
    height.trim().parse().ok().filter(|height| *height > 0)
}

/// A resolution as a comparable height; an unknown or missing one is zero.
fn height(quality: &ReleaseQuality) -> u32 {
    quality
        .resolution
        .as_deref()
        .and_then(resolution_height)
        .unwrap_or(0)
}

/// A release version as a comparable number; no version counts as zero.
fn version(quality: &ReleaseQuality) -> u32 {
    quality.version.unwrap_or(0)
}
