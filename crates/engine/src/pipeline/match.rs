//! The matching stage: choose a provider entry for one parsed release.
//!
//! The stage is the engine's side of the matcher. It builds the search query
//! from the parsed titles, asks the [`Catalog`] for candidates, annotates
//! anime candidates with their sequel-chain season, applies the thresholds,
//! resolves the season the release names, and returns the `match` row and the
//! release state to store (PLAN section 5.3).
//!
//! A release whose search finds nothing becomes a review without a row; a
//! scored list below the thresholds keeps its candidates as a suggestion; a
//! hint neither the chain nor the crosswalk reaches is a review even when the
//! title matched, because linking it would put the episodes in the wrong
//! season (PLAN section 5.4).

use async_trait::async_trait;
use bakalibrary_matcher::MatcherError;
use bakalibrary_matcher::candidate::Candidate;
use bakalibrary_matcher::decision::{Decision, Outcome, Thresholds};
use bakalibrary_matcher::score::ReleaseSignals;
use bakalibrary_matcher::season::{MediaSource, SeasonResolver};
use bakalibrary_parse::{KindHint, ParsedRelease};
use bakalibrary_providers::anilist::Media;
use bakalibrary_providers::crosswalk::Crosswalk;
use bakalibrary_schema::MediaKind;
use bakalibrary_store::records::{MatchRecord, ReleaseState};
use time::OffsetDateTime;

use super::catalog::{Catalog, CatalogError};
use crate::error::EngineError;

/// How many title candidates are searched before giving up.
const MAX_SEARCHES: usize = 3;

/// Which provider answers a release.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Route {
    /// An `anime` source root: AniList for films, OVAs and series alike.
    Anime,
    /// An `auto` root: TMDB, as a film or a show.
    Tmdb(MediaKind),
}

/// Route one release from its source root's kind hint and the parser.
///
/// An `anime` root always uses AniList. An `auto` root is a series when the
/// release has episode numbers and a film otherwise (PLAN section 5.2).
pub(crate) fn route(kind_hint: &str, parsed: &ParsedRelease) -> Route {
    if kind_hint.eq_ignore_ascii_case("anime") {
        return Route::Anime;
    }
    // An episode range that ends at 0 is the dotted-version misread, not an
    // episode (see the parser's kind rules).
    let numbered = parsed.episodes.is_some_and(|range| range.last.whole > 0);
    let episodic = numbered || parsed.kind == Some(KindHint::Episode);
    Route::Tmdb(if episodic {
        MediaKind::Show
    } else {
        MediaKind::Movie
    })
}

/// What the match stage decided.
#[derive(Clone, Debug)]
pub(crate) struct MatchOutcome {
    /// The row to store, or `None` when the search found nothing.
    pub record: Option<MatchRecord>,
    /// The release state the row implies.
    pub state: ReleaseState,
}

impl MatchOutcome {
    /// A review with no candidate.
    fn no_candidate() -> Self {
        Self {
            record: None,
            state: ReleaseState::Review,
        }
    }
}

/// Search, score and decide one release.
///
/// # Errors
///
/// A provider failure, a season-chain failure, or a candidate list that
/// cannot be stored as JSON.
pub(crate) async fn match_release(
    catalog: &dyn Catalog,
    route: Route,
    parsed: &ParsedRelease,
    thresholds: Thresholds,
    crosswalk: Option<&Crosswalk>,
    release_id: i64,
    decided_at: OffsetDateTime,
) -> Result<MatchOutcome, EngineError> {
    let signals = ReleaseSignals::from_parsed(parsed);
    let candidates = search(catalog, route, parsed).await?;
    if candidates.is_empty() {
        return Ok(MatchOutcome::no_candidate());
    }
    let source = CatalogMedia { catalog };
    let resolver = SeasonResolver::new(&source);
    let candidates = match route {
        Route::Anime => resolver.annotate(&candidates, crosswalk).await?,
        Route::Tmdb(_) => candidates,
    };
    let mut decision = Decision::decide(&signals, &candidates, thresholds);
    if decision.outcome == Outcome::Accepted
        && route == Route::Anime
        && let Some(winner) = decision.winner()
    {
        let id: i32 = winner.candidate.provider_id.parse().map_err(|_| {
            EngineError::Matcher(MatcherError::InvalidId(
                winner.candidate.provider_id.clone(),
            ))
        })?;
        if let Some(resolved) = resolver.resolve(id, signals.season, crosswalk).await? {
            decision.retarget_winner(resolved.candidate());
            if resolved.hint_unmet {
                // The release names a season the chain cannot reach; the
                // suggestion stays, but a person has to confirm it.
                decision.outcome = Outcome::Review;
            }
        }
    }
    let winner = decision.winner().map(|scored| scored.candidate.clone());
    let state = decision.state();
    if state == ReleaseState::Matched
        && let Some(winner) = &winner
    {
        catalog.warm(winner).await?;
    }
    let record = decision.record(release_id, &signals, decided_at)?;
    Ok(MatchOutcome { record, state })
}

/// Search with the release's title candidates until one returns hits.
async fn search(
    catalog: &dyn Catalog,
    route: Route,
    parsed: &ParsedRelease,
) -> Result<Vec<Candidate>, EngineError> {
    for title in parsed.titles.iter().take(MAX_SEARCHES) {
        let candidates = match route {
            Route::Anime => catalog.search_anilist(&title.text).await?,
            Route::Tmdb(kind) => catalog.search_tmdb(kind, &title.text, parsed.year).await?,
        };
        if !candidates.is_empty() {
            return Ok(candidates);
        }
    }
    // TMDB's search misses spellings Trakt's finds (a romanised `abler` for
    // `Æbler`); a movie or show that TMDB does not list is tried on Trakt.
    if let Route::Tmdb(kind) = route {
        for title in parsed.titles.iter().take(MAX_SEARCHES) {
            let candidates = catalog.search_trakt(kind, &title.text, parsed.year).await?;
            if !candidates.is_empty() {
                return Ok(candidates);
            }
        }
    }
    Ok(Vec::new())
}

/// The season resolver's view of the catalog.
struct CatalogMedia<'a> {
    catalog: &'a dyn Catalog,
}

#[async_trait]
impl MediaSource for CatalogMedia<'_> {
    async fn media(&self, id: i32) -> Result<Option<Media>, MatcherError> {
        self.catalog
            .anilist_media(id)
            .await
            .map_err(|error: CatalogError| MatcherError::source(error))
    }
}
