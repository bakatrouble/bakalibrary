//! The score of a release against one provider candidate.
//!
//! The base is the best [`title_similarity`] over every pair of release and
//! provider titles. Four adjustments then move it (PLAN section 5.3):
//!
//! * year: up for an exact match, down for a disagreeing year — only where the
//!   compared year means the same thing on both sides (see [`Adjustment`]);
//! * format: up when a film release meets a film, or an episode release meets
//!   an episodic entry; down for the opposite;
//! * episode count: down when the release's highest episode is above the
//!   entry's count and the entry has finished airing;
//! * season: up when the release says the same season as the entry's (its
//!   crosswalk TMDB season or its position in the sequel chain).
//!
//! The constants are tuned on the corpus sample; `docs/spikes/similarity-scorer.md`
//! holds the sweep behind them.

use bakalibrary_parse::{EpisodeNumber, KindHint, ParsedRelease};
use serde::{Deserialize, Serialize};

use crate::candidate::Candidate;
use crate::similarity::title_similarity;

/// Added for an exact year match.
pub const YEAR_MATCH: f64 = 0.04;
/// Subtracted for a year that disagrees.
pub const YEAR_MISMATCH: f64 = 0.10;
/// Added when the release's kind fits the entry's format.
pub const FORMAT_FIT: f64 = 0.03;
/// Subtracted when a film release meets an episodic entry or the reverse.
pub const FORMAT_MISMATCH: f64 = 0.05;
/// Subtracted when the release has episodes the finished entry cannot hold.
pub const EPISODE_OVERFLOW: f64 = 0.10;
/// Added when the release's season hint matches the entry's season.
pub const SEASON_MATCH: f64 = 0.05;

/// What the matcher knows about a release before a candidate list exists.
///
/// The titles are the parser's normalised forms; the rest mirrors the fields
/// the score adjusts for.
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct ReleaseSignals {
    /// Normalised title candidates, most specific first.
    pub titles: Vec<String>,
    /// The release's year, when the parser found one.
    pub year: Option<i32>,
    /// The season the release says it is.
    pub season: Option<u32>,
    /// The release's highest episode number.
    pub last_episode: Option<EpisodeNumber>,
    /// The movie, episode or extra hint.
    pub kind: Option<KindHint>,
}

impl ReleaseSignals {
    /// The signals of a parsed release.
    #[must_use]
    pub fn from_parsed(parsed: &ParsedRelease) -> Self {
        Self {
            titles: parsed
                .titles
                .iter()
                .map(|title| title.normalized.clone())
                .filter(|title| !title.is_empty())
                .collect(),
            year: parsed.year,
            season: parsed.season,
            last_episode: parsed.episodes.map(|range| range.last),
            kind: parsed.kind,
        }
    }
}

/// The signed adjustments applied on top of the title similarity.
///
/// The year is compared only when both sides mean the same thing: a film's
/// release year against a film entry, or an AniList entry's own season year.
/// A TMDB show search hit carries the show's *first* air year, so a release
/// such as `Taxi.Driver.S02.2023` would always disagree with a 2021 show; for
/// shows the year contributes nothing.
#[derive(Clone, Copy, Debug, Default, PartialEq, Serialize, Deserialize)]
pub struct Adjustment {
    /// Year match or disagreement.
    pub year: f64,
    /// Kind against format.
    pub format: f64,
    /// Episode-count overflow.
    pub episodes: f64,
    /// Season hint against the entry's season.
    pub season: f64,
}

impl Adjustment {
    /// The sum of the four parts.
    #[must_use]
    pub fn total(&self) -> f64 {
        self.year + self.format + self.episodes + self.season
    }
}

/// One candidate with the numbers that produced its place in the list.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct ScoredCandidate {
    /// The provider entry.
    pub candidate: Candidate,
    /// Best normalised title similarity, before adjustments.
    pub similarity: f64,
    /// The four adjustments.
    pub adjustment: Adjustment,
    /// Final score: similarity plus adjustments, clamped to `[0, 1]`.
    pub score: f64,
}

/// Score one candidate against the release.
#[must_use]
pub fn score(signals: &ReleaseSignals, candidate: &Candidate) -> ScoredCandidate {
    let similarity = best_similarity(&signals.titles, &candidate.titles);
    let adjustment = Adjustment {
        year: year_adjustment(signals, candidate),
        format: format_adjustment(signals.kind, candidate),
        episodes: episode_adjustment(signals.last_episode, candidate),
        season: season_adjustment(signals.season, candidate.season),
    };
    ScoredCandidate {
        candidate: candidate.clone(),
        similarity,
        adjustment,
        score: (similarity + adjustment.total()).clamp(0.0, 1.0),
    }
}

/// The best title similarity over every release/provider title pair.
fn best_similarity(release_titles: &[String], provider_titles: &[String]) -> f64 {
    let mut best: f64 = 0.0;
    for release_title in release_titles {
        for provider_title in provider_titles {
            let normalized = bakalibrary_parse::normalize(provider_title);
            best = best.max(title_similarity(release_title, &normalized));
        }
    }
    best
}

/// The year adjustment, or zero when the years are not comparable.
fn year_adjustment(signals: &ReleaseSignals, candidate: &Candidate) -> f64 {
    let Some(release_year) = signals.year else {
        return 0.0;
    };
    // A TMDB show's search date is its first air date, not the season's.
    if candidate.kind == bakalibrary_schema::MediaKind::Show {
        return 0.0;
    }
    let Some(entry_year) = candidate.year else {
        return 0.0;
    };
    if release_year == entry_year {
        YEAR_MATCH
    } else {
        -YEAR_MISMATCH
    }
}

/// The format adjustment for the parser's kind hint.
fn format_adjustment(kind: Option<KindHint>, candidate: &Candidate) -> f64 {
    match kind {
        Some(KindHint::Movie) if candidate.format.film() => FORMAT_FIT,
        Some(KindHint::Movie) if candidate.format.episodic() => -FORMAT_MISMATCH,
        Some(KindHint::Episode) if candidate.format.episodic() => FORMAT_FIT,
        Some(KindHint::Episode) if candidate.format.film() => -FORMAT_MISMATCH,
        _ => 0.0,
    }
}

/// The penalty for episodes a finished entry cannot hold.
fn episode_adjustment(last_episode: Option<EpisodeNumber>, candidate: &Candidate) -> f64 {
    let (Some(last), Some(episodes)) = (last_episode, candidate.episodes) else {
        return 0.0;
    };
    let entry_keys = u64::from(episodes) * 100;
    if last.key() > entry_keys && !candidate.airing {
        -EPISODE_OVERFLOW
    } else {
        0.0
    }
}

/// The bonus for a season hint equal to the entry's season.
fn season_adjustment(hint: Option<u32>, position: Option<u32>) -> f64 {
    if hint.is_some() && hint == position {
        SEASON_MATCH
    } else {
        0.0
    }
}
