//! Choosing a candidate with the thresholds and building the stored decision.
//!
//! The winner is accepted when its score is at or above `auto_threshold` and
//! leads the runner-up by `margin` (PLAN section 5.3). Anything else is a
//! review: the scored candidate list travels with the decision, so the review
//! queue can show the alternatives without searching again.
//!
//! A review with a suggestion stores the top candidate in `match` under
//! [`MatchMethod::Review`]; it is shown to a person and never linked. A review
//! whose search found nothing has no `match` row, only the release state.

use std::cmp::Ordering;

use bakalibrary_store::records::{MatchMethod, MatchRecord, ReleaseState};
use serde::{Deserialize, Serialize};
use time::OffsetDateTime;

use crate::MatcherError;
use crate::candidate::Candidate;
use crate::score::{ReleaseSignals, ScoredCandidate};

/// The acceptance thresholds from `[matching]`.
#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
pub struct Thresholds {
    /// Score at or above which the winner is accepted without review.
    pub auto: f64,
    /// Lead the winner must have over the runner-up.
    pub margin: f64,
}

impl Default for Thresholds {
    fn default() -> Self {
        Self {
            auto: 0.85,
            margin: 0.08,
        }
    }
}

/// Whether the winner was accepted or the release needs a person.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Outcome {
    /// The winner passed both thresholds.
    Accepted,
    /// The release goes to the review queue.
    Review,
}

/// The scored list plus what the thresholds decided.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Decision {
    /// Accepted or review.
    pub outcome: Outcome,
    /// Every scored candidate, best first.
    pub candidates: Vec<ScoredCandidate>,
}

impl Decision {
    /// Score every candidate and decide.
    #[must_use]
    pub fn decide(
        signals: &ReleaseSignals,
        candidates: &[Candidate],
        thresholds: Thresholds,
    ) -> Self {
        let mut scored: Vec<ScoredCandidate> = candidates
            .iter()
            .map(|candidate| crate::score::score(signals, candidate))
            .collect();
        sort(scored.as_mut_slice());
        let outcome = outcome(&scored, thresholds);
        Self {
            outcome,
            candidates: scored,
        }
    }

    /// The best candidate, if the search found any.
    #[must_use]
    pub fn winner(&self) -> Option<&ScoredCandidate> {
        self.candidates.first()
    }

    /// The release state this decision asks for.
    #[must_use]
    pub fn state(&self) -> ReleaseState {
        match self.outcome {
            Outcome::Accepted => ReleaseState::Matched,
            Outcome::Review => ReleaseState::Review,
        }
    }

    /// Point the stored winner at the chain entry the season hint resolved to.
    ///
    /// A release named "S2" often matches the franchise root; the chain walk
    /// finds the season entry, and the match row must name that entry. The
    /// score stays the one the search hit earned, because the thresholds
    /// decided the franchise, not the season position.
    pub fn retarget_winner(&mut self, target: Candidate) {
        if let Some(winner) = self.candidates.first_mut() {
            winner.candidate = target;
        }
    }

    /// The `match` row for this decision, or `None` when the search found no
    /// candidate.
    ///
    /// A film's season stays `None`; for an episodic entry the season is the
    /// entry's chain position when the resolver set one, otherwise the parsed
    /// season. The episode mapping stage owns that value from here on.
    ///
    /// # Errors
    ///
    /// The candidate list cannot be written as JSON (it never holds a
    /// non-finite score).
    pub fn record(
        &self,
        release_id: i64,
        signals: &ReleaseSignals,
        decided_at: OffsetDateTime,
    ) -> Result<Option<MatchRecord>, MatcherError> {
        let Some(winner) = self.winner() else {
            return Ok(None);
        };
        let season = if winner.candidate.format.film() {
            None
        } else {
            winner
                .candidate
                .season
                .or(signals.season)
                .and_then(|season| i32::try_from(season).ok())
        };
        Ok(Some(MatchRecord {
            release_id,
            provider: winner.candidate.provider.as_str().to_owned(),
            provider_id: winner.candidate.provider_id.clone(),
            kind: winner.candidate.kind,
            season,
            episode_offset: 0,
            score: Some(winner.score),
            method: match self.outcome {
                Outcome::Accepted => MatchMethod::Auto,
                Outcome::Review => MatchMethod::Review,
            },
            candidates: serde_json::to_value(&self.candidates)?,
            decided_at,
        }))
    }
}

/// Sort by the unclamped score descending, then by provider id so equal
/// scores stay in one order across runs.
fn sort(candidates: &mut [ScoredCandidate]) {
    candidates.sort_by(|left, right| {
        right
            .raw
            .partial_cmp(&left.raw)
            .unwrap_or(Ordering::Equal)
            .then_with(|| left.candidate.provider_id.cmp(&right.candidate.provider_id))
    });
}

/// Apply the two thresholds to the sorted list.
fn outcome(candidates: &[ScoredCandidate], thresholds: Thresholds) -> Outcome {
    let Some(winner) = candidates.first() else {
        return Outcome::Review;
    };
    if winner.raw < thresholds.auto {
        return Outcome::Review;
    }
    let Some(runner_up) = candidates.get(1) else {
        return Outcome::Accepted;
    };
    if winner.raw - runner_up.raw < thresholds.margin {
        Outcome::Review
    } else {
        Outcome::Accepted
    }
}
