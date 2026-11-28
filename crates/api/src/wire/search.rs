//! Manual provider search for the review cards.

use serde::{Deserialize, Serialize};

/// The search query string.
/// @openapi
#[derive(Clone, Debug, Deserialize)]
pub struct SearchQuery {
    /// Title to search for; must not be blank.
    pub q: String,
    /// Release year, when the caller knows it.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub year: Option<i32>,
}

/// One provider entry the search returned.
/// @openapi
#[derive(Clone, Debug, PartialEq, Serialize)]
pub struct SearchHitView {
    /// `anilist` or `tmdb`.
    pub provider: String,
    /// The provider's own id.
    pub provider_id: String,
    /// The provider reference (`anilist:<id>`, `tmdb-tv:<id>`,
    /// `tmdb-movie:<id>`).
    pub reference: String,
    /// `anime`, `movie` or `show`.
    pub kind: String,
    /// `movie`, `tv`, `tv_short`, `ova`, `ona`, `special`, `music` or
    /// `other`.
    pub format: String,
    /// Every title the provider gave, primary ones first.
    pub titles: Vec<String>,
    /// Episode count, when the search answer carries one.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub episodes: Option<u32>,
    /// Season or release year.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub year: Option<i32>,
    /// True while the entry is still releasing.
    pub airing: bool,
    /// The library season, when the season resolver filled it in.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub season: Option<u32>,
}

/// The search result.
/// @openapi
#[derive(Clone, Debug, PartialEq, Serialize)]
pub struct SearchView {
    /// The provider path the request named (`anilist`, `tmdb-movie`,
    /// `tmdb-tv`).
    pub provider: String,
    /// The query that was sent.
    pub query: String,
    /// The hits, best first as the provider returned them.
    pub hits: Vec<SearchHitView>,
}
