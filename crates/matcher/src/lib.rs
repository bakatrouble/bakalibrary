//! Score provider candidates, decide with the thresholds, resolve the season
//! through the AniList relations and map episodes (PLAN sections 5.3 and 5.4).
//!
//! The crate holds provider *answers*, never a client:
//! [`candidate::Candidate`] values come from AniList and TMDB search hits,
//! [`similarity`] compares normalised titles, [`score::score`] adds the year,
//! format, episode-count and season adjustments, and [`decision::Decision`]
//! applies `auto_threshold` and `margin`. A candidate list accepted by the
//! thresholds becomes a `match` row; a reviewed one keeps the scored list so
//! the queue and the web UI can show what the search found.
//!
//! [`season::SeasonResolver`] walks the `SEQUEL`/`PREQUEL` chain through a
//! [`season::MediaSource`] and groups entries into their crosswalk TMDB show
//! and season; [`episode::map_episodes`] turns a resolved entry's parsed
//! episodes into library keys. [`duplicates`] picks one release per episode or
//! film when several releases claim it, ranked by source, resolution and
//! version.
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
pub mod duplicates;
pub mod episode;
pub mod score;
pub mod season;
pub mod similarity;

use thiserror::Error;

/// A matcher failure.
#[derive(Debug, Error)]
pub enum MatcherError {
    /// The scored candidate list could not be written as JSON.
    #[error("cannot write the candidate list: {0}")]
    Candidates(#[from] serde_json::Error),
    /// A candidate carries an id that is not an AniList id.
    #[error("{0:?} is not an AniList id")]
    InvalidId(String),
    /// A chain walk went past the longest chain the resolver follows.
    #[error("the sequel chain is longer than the resolver follows")]
    ChainTooLong,
    /// The entry source failed while the chain or the relations were read.
    #[error("the entry source failed: {0}")]
    Source(Box<dyn std::error::Error + Send + Sync>),
}

impl MatcherError {
    /// Wrap a provider failure raised while an entry is read.
    pub fn source(error: impl Into<Box<dyn std::error::Error + Send + Sync>>) -> Self {
        Self::Source(error.into())
    }
}

pub use candidate::{Candidate, Format, Provider};
pub use decision::{Decision, Outcome, Thresholds};
pub use score::{Adjustment, ReleaseSignals, ScoredCandidate, score};
pub use similarity::{title_similarity, token_set_jaro_winkler};
