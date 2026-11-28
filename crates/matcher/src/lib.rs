//! Score provider candidates, decide with the thresholds, and shape the review
//! queue's stored candidates (PLAN section 5.3).
//!
//! The crate is pure: no provider calls live here yet, only the provider
//! *answers* — [`candidate::Candidate`] values built from AniList and TMDB
//! search hits. [`similarity`] compares normalised titles,
//! [`score::score`] adds the year, format, episode-count and season
//! adjustments, and [`decision::Decision`] applies `auto_threshold` and
//! `margin`. A candidate list accepted by the thresholds becomes a `match`
//! row; a reviewed one keeps the scored list so the queue and the web UI can
//! show what the search found.
//!
//! ```
//! use bakalibrary_matcher::candidate::{Candidate, Format, Provider};
//! use bakalibrary_matcher::decision::{Decision, Thresholds};
//! use bakalibrary_matcher::score::ReleaseSignals;
//! use bakalibrary_schema::MediaKind;
//!
//! let signals = ReleaseSignals {
//!     titles: vec!["sousou no frieren".to_owned()],
//!     ..ReleaseSignals::default()
//! };
//! let candidate = Candidate {
//!     provider: Provider::Anilist,
//!     provider_id: "154587".to_owned(),
//!     kind: MediaKind::Anime,
//!     format: Format::Tv,
//!     titles: vec!["Sousou no Frieren".to_owned()],
//!     episodes: Some(28),
//!     year: Some(2023),
//!     airing: false,
//!     season: None,
//! };
//! let decision = Decision::decide(&signals, &[candidate], Thresholds::default());
//! assert_eq!(decision.winner().map(|winner| winner.score), Some(1.0));
//! ```

pub mod candidate;
pub mod decision;
pub mod score;
pub mod similarity;

use thiserror::Error;

/// A matcher failure.
#[derive(Debug, Error)]
pub enum MatcherError {
    /// The scored candidate list could not be written as JSON.
    #[error("cannot write the candidate list: {0}")]
    Candidates(#[from] serde_json::Error),
}

pub use candidate::{Candidate, Format, Provider};
pub use decision::{Decision, Outcome, Thresholds};
pub use score::{Adjustment, ReleaseSignals, ScoredCandidate, score};
pub use similarity::{title_similarity, token_set_jaro_winkler};
