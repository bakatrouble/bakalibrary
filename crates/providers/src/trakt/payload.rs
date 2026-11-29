//! The parts of Trakt's answers the matcher reads.

use serde::Deserialize;

/// One hit of `/search/{movie|show}`.
#[derive(Clone, Debug, PartialEq, Deserialize)]
pub struct SearchHit {
    /// `movie` or `show`, as the endpoint answers.
    #[serde(rename = "type")]
    pub kind: String,
    /// Trakt's own relevance score; the order of the hits already carries it.
    #[serde(default)]
    pub score: f64,
    /// The movie, when the hit is one.
    #[serde(default)]
    pub movie: Option<TraktItem>,
    /// The show, when the hit is one.
    #[serde(default)]
    pub show: Option<TraktItem>,
}

impl SearchHit {
    /// The movie or show the hit names.
    #[must_use]
    pub fn item(&self) -> Option<&TraktItem> {
        self.movie.as_ref().or(self.show.as_ref())
    }
}

/// A movie or show as Trakt names it.
#[derive(Clone, Debug, PartialEq, Deserialize)]
pub struct TraktItem {
    /// The primary title, in the language Trakt has for it.
    pub title: String,
    /// Release year, when known.
    #[serde(default)]
    pub year: Option<i32>,
    /// The ids Trakt knows the title by.
    pub ids: Ids,
}

/// The external ids of one title. Each may be absent.
#[derive(Clone, Debug, Default, PartialEq, Eq, Deserialize)]
pub struct Ids {
    /// Trakt's own id.
    #[serde(default)]
    pub trakt: Option<u64>,
    /// The TMDB id: the one bakalibrary links by.
    #[serde(default)]
    pub tmdb: Option<u64>,
    /// The IMDb id, `tt` plus digits.
    #[serde(default)]
    pub imdb: Option<String>,
}

/// One entry of `/{movies|shows}/{id}/aliases`.
#[derive(Clone, Debug, PartialEq, Eq, Deserialize)]
pub struct Alias {
    /// The title under this name.
    pub title: String,
    /// Two-letter country code the name is used in, when Trakt has one.
    #[serde(default)]
    pub country: Option<String>,
}
