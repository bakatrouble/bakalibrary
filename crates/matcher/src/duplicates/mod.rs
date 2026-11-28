//! Duplicate releases: pick the one release that links a library slot.
//!
//! Several releases can claim the same movie or the same episode of a show: a
//! 1080p BDRip and a 720p WEB-DL of one episode, or two rips of one film. Only
//! one of them is linked (PLAN decision 3); the others are duplicates, which
//! the Problems page lists so a person can switch one in through an override.
//!
//! [`DuplicateReport::select`] groups [`ReleaseClaim`]s by their
//! [`LibrarySlot`] and orders the claims with [`Ranking`]:
//!
//! 1. a release an override marks `preferred` wins, because an override always
//!    beats automatic matching (PLAN section 5.3);
//! 2. the source's position in `naming.release_rank`, earlier is better. A
//!    source outside the list ranks after every listed one, and a release with
//!    no source token ranks after those;
//! 3. the resolution, higher pixel height is better, and an unknown one is
//!    worse than any known one;
//! 4. the release version, higher is better (`v2` over `v1`, `v1` over no
//!    version);
//! 5. the release already linked for the slot, so a rescan does not move an
//!    unchanged library to an equally ranked release;
//! 6. the release path, so the result does not depend on input order.
//!
//! The module is pure: claims come from accepted matches and the episode map,
//! the `preferred` flag from an override that the caller resolved. The root
//! config turns `naming.release_rank` into [`Ranking`].

mod quality;

pub use quality::{Ranking, canonical_source, resolution_height};

use std::cmp::Ordering;
use std::collections::BTreeMap;

use bakalibrary_parse::ParsedRelease;
use bakalibrary_schema::{EpisodeKey, ProviderRef};
use serde::{Deserialize, Serialize};

use crate::episode::EpisodeMap;

/// The place in the library a release links into: one film, or one episode of
/// one show.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case", tag = "kind")]
pub enum LibrarySlot {
    /// A film entry, keyed by its provider ref.
    Movie {
        /// The film's provider entry.
        provider: ProviderRef,
    },
    /// One episode, keyed by its show and episode.
    Episode {
        /// The show the episode belongs to.
        show: ProviderRef,
        /// The season and episode inside that show.
        key: EpisodeKey,
    },
}

impl LibrarySlot {
    /// A total order key for grouping and stable output.
    fn key(&self) -> (u8, &'static str, i64, u32, u32) {
        match self {
            Self::Movie { provider } => (0, provider.provider.as_str(), provider.id, 0, 0),
            Self::Episode { show, key } => {
                (1, show.provider.as_str(), show.id, key.season, key.episode)
            }
        }
    }
}

impl Ord for LibrarySlot {
    fn cmp(&self, other: &Self) -> Ordering {
        self.key().cmp(&other.key())
    }
}

impl PartialOrd for LibrarySlot {
    fn partial_cmp(&self, other: &Self) -> Option<Ordering> {
        Some(self.cmp(other))
    }
}

/// Everything a release can be judged by before it is linked.
///
/// One release can claim several slots (its episodes); the quality is the same
/// for all of them.
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct ReleaseQuality {
    /// The source token as the parser found it (`BDRip`, `WEB-DL`, ...).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub source: Option<String>,
    /// The resolution token as the parser found it (`1080p`, `1920x1080`).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub resolution: Option<String>,
    /// The highest release version in the release (`v2` in `01v2`).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub version: Option<u32>,
}

/// One release competing for one library slot.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct ReleaseClaim {
    /// The release path, relative to its source root.
    pub release: String,
    /// The slot the release would link into.
    pub slot: LibrarySlot,
    /// What the release is, for the ranking.
    pub quality: ReleaseQuality,
    /// True when an override says this release must be linked.
    #[serde(default, skip_serializing_if = "is_false")]
    pub preferred: bool,
    /// True when the manifest already links this release for the slot.
    #[serde(default, skip_serializing_if = "is_false")]
    pub current: bool,
}

impl ReleaseClaim {
    /// A claim with the default preference and link state.
    #[must_use]
    pub fn new(release: impl Into<String>, slot: LibrarySlot, quality: ReleaseQuality) -> Self {
        Self {
            release: release.into(),
            slot,
            quality,
            preferred: false,
            current: false,
        }
    }

    /// Mark the claim as the one an override prefers.
    #[must_use]
    pub fn preferred(mut self) -> Self {
        self.preferred = true;
        self
    }

    /// Mark the claim as the release the manifest links today.
    #[must_use]
    pub fn current(mut self) -> Self {
        self.current = true;
        self
    }

    /// The claims a mapped anime or show release makes: one per assignment
    /// that links, all with the release's quality.
    ///
    /// A superseded version is not claimed: the episode map already dropped
    /// it inside the release, so it never competes with another release.
    #[must_use]
    pub fn from_episode_map(release: &str, parsed: &ParsedRelease, map: &EpisodeMap) -> Vec<Self> {
        let quality = ReleaseQuality::from_parsed(parsed);
        map.episodes
            .iter()
            .filter(|assignment| !assignment.superseded)
            .map(|assignment| {
                Self::new(
                    release,
                    LibrarySlot::Episode {
                        show: assignment.show,
                        key: assignment.key,
                    },
                    quality.clone(),
                )
            })
            .collect()
    }

    /// The claim one film release makes.
    #[must_use]
    pub fn for_movie(release: &str, provider: ProviderRef, parsed: &ParsedRelease) -> Self {
        Self::new(
            release,
            LibrarySlot::Movie { provider },
            ReleaseQuality::from_parsed(parsed),
        )
    }
}

/// Why a release stayed out of the library.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum DuplicateReason {
    /// Another release for the slot is preferred by an override.
    Override,
    /// The winner's source ranks higher in `naming.release_rank`.
    Source,
    /// Same source, the winner has the higher resolution.
    Resolution,
    /// Same source and resolution, the winner has the higher version.
    Version,
    /// Equal rank; the winner was already linked, or its path sorts first.
    Tie,
}

/// One release that lost a slot.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct DuplicateRelease {
    /// The claim that was not linked.
    pub claim: ReleaseClaim,
    /// Why it lost, for the Problems page.
    pub reason: DuplicateReason,
}

/// The winner of one slot and the duplicates it left behind.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct SlotChoice {
    /// The slot being linked.
    pub slot: LibrarySlot,
    /// The release that links it.
    pub winner: ReleaseClaim,
    /// The other releases of the same slot, best first.
    pub duplicates: Vec<DuplicateRelease>,
}

/// The winners of every slot, with their duplicates.
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct DuplicateReport {
    /// One entry per slot, ordered by slot.
    pub choices: Vec<SlotChoice>,
}

impl DuplicateReport {
    /// Group the claims by slot and pick one release for each.
    ///
    /// A slot with one claim keeps it; the report only lists what a person
    /// has to decide about.
    #[must_use]
    pub fn select<I>(claims: I, ranking: &Ranking) -> Self
    where
        I: IntoIterator<Item = ReleaseClaim>,
    {
        let mut slots: BTreeMap<LibrarySlot, Vec<ReleaseClaim>> = BTreeMap::new();
        for claim in claims {
            slots.entry(claim.slot).or_default().push(claim);
        }
        let choices = slots
            .into_iter()
            .map(|(slot, mut claims)| {
                claims.sort_by(|left, right| ranking.compare(left, right));
                let winner = claims.remove(0);
                let duplicates = claims
                    .into_iter()
                    .map(|claim| DuplicateRelease {
                        reason: ranking.reason(&winner, &claim),
                        claim,
                    })
                    .collect();
                SlotChoice {
                    slot,
                    winner,
                    duplicates,
                }
            })
            .collect();
        Self { choices }
    }

    /// The release that links each slot.
    pub fn winners(&self) -> impl Iterator<Item = &ReleaseClaim> {
        self.choices.iter().map(|choice| &choice.winner)
    }

    /// Every duplicate, with the slot it lost.
    pub fn problems(&self) -> impl Iterator<Item = (&LibrarySlot, &DuplicateRelease)> {
        self.choices.iter().flat_map(|choice| {
            choice
                .duplicates
                .iter()
                .map(move |duplicate| (&choice.slot, duplicate))
        })
    }

    /// How many releases lost a slot.
    #[must_use]
    pub fn duplicate_count(&self) -> usize {
        self.choices
            .iter()
            .map(|choice| choice.duplicates.len())
            .sum()
    }
}

#[allow(
    clippy::trivially_copy_pass_by_ref,
    reason = "serde's skip_serializing_if calls this with the field by reference"
)]
fn is_false(value: &bool) -> bool {
    !*value
}
