//! Season 0 numbering, version dedupe and assignment ordering.
//!
//! The mapper decides one place per video; this module turns those places
//! into the final list. A regular episode keeps its key. A season 0 candidate
//! is numbered in parsed-episode order (a candidate without a number sorts
//! last, by path), skipping numbers a regular episode in season 0 already
//! took. Two files that are versions of the same episode
//! collapse to the higher version; the other is kept and marked superseded so
//! the UI can show it without linking it.

use std::collections::{BTreeSet, HashMap};
use std::path::Path;
use std::sync::LazyLock;

use bakalibrary_parse::ParsedFile;
use bakalibrary_schema::{EpisodeKey, ProviderRef};
use regex::Regex;

use super::{EpisodeAssignment, EpisodeOrigin};

/// One video before its season or episode number is decided.
pub(super) struct Draft {
    pub(super) rel_path: String,
    pub(super) version: Option<u32>,
    pub(super) show: ProviderRef,
    pub(super) placement: Placement,
    pub(super) superseded: bool,
}

/// What the mapper knows about one video's place.
#[derive(Clone, Copy)]
pub(super) enum Placement {
    /// A regular episode of a named show.
    Regular {
        /// The season and episode.
        key: EpisodeKey,
        /// Which rule placed it.
        origin: EpisodeOrigin,
        /// The show it belongs to.
        show: ProviderRef,
    },
    /// A season 0 candidate, with the parsed episode key for ordering.
    Special(Option<u64>),
}

impl Placement {
    /// The show the video is linked under; a special takes the release's.
    pub(super) fn show(self, fallback: ProviderRef) -> ProviderRef {
        match self {
            Self::Regular { show, .. } => show,
            Self::Special(_) => fallback,
        }
    }
}

impl Draft {
    /// A draft for one parsed video.
    pub(super) fn new(file: &ParsedFile, show: ProviderRef, placement: Placement) -> Self {
        Self {
            rel_path: file.rel_path.clone(),
            version: file.name.release_version,
            show,
            placement,
            superseded: false,
        }
    }

    /// The version to compare; a file without a version tag is version 1.
    fn rank(&self) -> u32 {
        self.version.unwrap_or(1)
    }

    fn assignment(&self, key: EpisodeKey) -> EpisodeAssignment {
        let origin = match self.placement {
            Placement::Regular { origin, .. } => origin,
            Placement::Special(_) => EpisodeOrigin::Special,
        };
        EpisodeAssignment {
            rel_path: self.rel_path.clone(),
            show: self.show,
            key,
            origin,
            version: self.version,
            superseded: self.superseded,
        }
    }

    /// The parsed episode key a special is ordered by; videos without one go
    /// last, in path order.
    fn special_order(&self) -> u64 {
        match self.placement {
            Placement::Special(order) => order.unwrap_or(u64::MAX),
            Placement::Regular { .. } => u64::MAX,
        }
    }
}

/// Mark every draft but the highest version of its identity as superseded.
pub(super) fn keep_higher_versions(drafts: &mut [Draft], identity: impl Fn(&Draft) -> String) {
    let mut best: HashMap<String, usize> = HashMap::new();
    for index in 0..drafts.len() {
        let key = identity(&drafts[index]);
        match best.get(&key).copied() {
            None => {
                best.insert(key, index);
            }
            Some(current) if drafts[index].rank() > drafts[current].rank() => {
                drafts[current].superseded = true;
                best.insert(key, index);
            }
            Some(_) => drafts[index].superseded = true,
        }
    }
}

/// The season 0 numbers the regular episodes of `show` already took.
pub(super) fn used_specials(drafts: &[Draft], show: ProviderRef) -> BTreeSet<u32> {
    drafts
        .iter()
        .filter(|draft| draft.show == show)
        .filter_map(|draft| match draft.placement {
            Placement::Regular { key, .. } if key.is_special() => Some(key.episode),
            _ => None,
        })
        .collect()
}

/// The regular episodes as assignments, superseded versions included.
pub(super) fn assign_regular(drafts: &[Draft]) -> Vec<EpisodeAssignment> {
    drafts
        .iter()
        .filter_map(|draft| match draft.placement {
            Placement::Regular { key, .. } => Some(draft.assignment(key)),
            Placement::Special(_) => None,
        })
        .collect()
}

/// Number the season 0 pool in order, skipping numbers regular specials use.
pub(super) fn assign_specials(
    drafts: &mut [Draft],
    used: &mut BTreeSet<u32>,
) -> Vec<EpisodeAssignment> {
    keep_higher_versions(drafts, |draft| without_version(&draft.rel_path));
    let mut winners: Vec<usize> = (0..drafts.len())
        .filter(|index| !drafts[*index].superseded)
        .collect();
    winners.sort_by_key(|index| {
        (
            drafts[*index].special_order(),
            drafts[*index].rel_path.clone(),
        )
    });
    let mut assignments = Vec::new();
    let mut next = 1_u32;
    for index in winners {
        while used.contains(&next) {
            next += 1;
        }
        let key = EpisodeKey::special(next);
        used.insert(next);
        let identity = without_version(&drafts[index].rel_path);
        for draft in drafts.iter() {
            if without_version(&draft.rel_path) == identity {
                assignments.push(draft.assignment(key));
            }
        }
        next += 1;
    }
    assignments
}

/// Order the assignments by show, season, episode, winner and path.
pub(super) fn sort_assignments(episodes: &mut [EpisodeAssignment]) {
    episodes.sort_by(|left, right| {
        (
            left.show.to_string(),
            left.key.season,
            left.key.episode,
            left.superseded,
            &left.rel_path,
        )
            .cmp(&(
                right.show.to_string(),
                right.key.season,
                right.key.episode,
                right.superseded,
                &right.rel_path,
            ))
    });
}

/// A file name without its `v2`-style version token, for the season 0 dedupe.
fn without_version(rel_path: &str) -> String {
    static VERSION: LazyLock<Regex> = LazyLock::new(|| {
        #[allow(
            clippy::expect_used,
            reason = "the pattern is a literal, covered by the name tests"
        )]
        let regex = Regex::new(r"(?i)v\d{1,2}").expect("literal version pattern compiles");
        regex
    });
    let stem = Path::new(rel_path)
        .file_stem()
        .and_then(|stem| stem.to_str())
        .unwrap_or(rel_path);
    VERSION
        .replace_all(stem, "")
        .split_whitespace()
        .collect::<Vec<_>>()
        .join(" ")
        .to_lowercase()
}
