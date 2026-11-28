//! Shared test fixtures: the recorded AniList corpus and its signals.

use std::str::FromStr;

use bakalibrary_matcher::candidate::Candidate;
use bakalibrary_matcher::decision::Outcome;
use bakalibrary_matcher::score::ReleaseSignals;
use bakalibrary_parse::{EpisodeNumber, KindHint};
use bakalibrary_providers::anilist::SearchHit;
use serde::Deserialize;

/// The corpus fixture: one recorded AniList search per release.
#[derive(Deserialize)]
pub struct Fixture {
    /// The releases, in the corpus order.
    pub queries: Vec<Query>,
}

/// One release with its signals, its recorded hits and the tuned decision.
#[derive(Deserialize)]
pub struct Query {
    /// Release path relative to its source root.
    pub release: String,
    /// What the parser knows about the release.
    pub signals: Signals,
    /// AniList search hits as the API returned them.
    pub hits: Vec<serde_json::Value>,
    /// The decision the tuned default thresholds made.
    pub expected: Expected,
}

/// The parser facts the fixture stores.
#[derive(Deserialize)]
pub struct Signals {
    /// Normalised release titles.
    pub titles: Vec<String>,
    /// Release year.
    pub year: Option<i32>,
    /// Season hint.
    pub season: Option<u32>,
    /// Highest episode as text (`48.5`), or `None` for a film.
    pub last_episode: Option<String>,
    /// Movie, episode or extra hint.
    pub kind: Option<KindHint>,
}

/// The tuned outcome for one release.
#[derive(Deserialize)]
pub struct Expected {
    /// Accepted or review.
    pub outcome: Outcome,
    /// Winner's provider id when accepted.
    pub provider_id: Option<String>,
    /// Winner's score when accepted.
    pub score: Option<f64>,
    /// True when the top candidate is a different work (four releases).
    #[serde(default)]
    pub top_is_wrong: bool,
}

/// The corpus fixture, parsed from the committed JSON.
pub fn fixture() -> Fixture {
    serde_json::from_str(include_str!("../fixtures/anilist-corpus.json"))
        .expect("the corpus fixture parses")
}

impl Signals {
    /// The matcher input this fixture row describes.
    pub fn to_signals(&self) -> ReleaseSignals {
        ReleaseSignals {
            titles: self.titles.clone(),
            year: self.year,
            season: self.season,
            last_episode: self
                .last_episode
                .as_deref()
                .map(|text| EpisodeNumber::from_str(text).expect("a valid episode number")),
            kind: self.kind,
        }
    }
}

impl Query {
    /// The candidates the recorded hits become.
    pub fn candidates(&self) -> Vec<Candidate> {
        self.hits
            .iter()
            .map(|hit| {
                let hit: SearchHit =
                    serde_json::from_value(hit.clone()).expect("a recorded search hit");
                Candidate::anilist(&hit)
            })
            .collect()
    }
}

/// The TMDB movie search answer recorded in the providers crate.
pub fn tmdb_movie_hits() -> Vec<bakalibrary_providers::tmdb::MovieShort> {
    let payload: serde_json::Value =
        serde_json::from_str(include_str!("../fixtures/tmdb-search-movie-tremors.json"))
            .expect("movie search fixture");
    serde_json::from_value(payload["results"].clone()).expect("movie search results")
}

/// The TMDB show search answer recorded in the providers crate.
pub fn tmdb_show_hits() -> Vec<bakalibrary_providers::tmdb::TvShort> {
    let payload: serde_json::Value =
        serde_json::from_str(include_str!("../fixtures/tmdb-search-tv-hannibal.json"))
            .expect("show search fixture");
    serde_json::from_value(payload["results"].clone()).expect("show search results")
}

/// The recorded hits for one release, for a test that needs a real hit.
pub fn hits_for(release: &str) -> Vec<serde_json::Value> {
    fixture()
        .queries
        .into_iter()
        .find(|query| query.release == release)
        .unwrap_or_else(|| panic!("no fixture query for {release}"))
        .hits
}
