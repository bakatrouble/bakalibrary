//! Provider-neutral candidates and their mapping from search hits.
//!
//! A [`Candidate`] is one entry a provider offered for a release. The matcher
//! scores these values and stores the scored list in `match.candidates`, so the
//! type is `serde` data; it never holds a live provider client.
//!
//! The `season` field is the entry's position in its sequel chain, which the
//! season resolver fills in before scoring (PLAN section 5.3). A search hit
//! cannot know it, so the constructors leave it `None` until the resolver or a
//! test sets it.

use bakalibrary_providers::anilist::{MediaFormat, MediaStatus, SearchHit};
use bakalibrary_providers::tmdb::{MovieShort, TvShort};
use bakalibrary_schema::MediaKind;
use serde::{Deserialize, Serialize};

/// The provider a candidate came from.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Provider {
    /// AniList (`anilist:<id>`).
    Anilist,
    /// TMDB (`tmdb-movie:<id>` or `tmdb-tv:<id>`; the kind says which).
    Tmdb,
}

impl Provider {
    /// The provider name stored in `match.provider`.
    #[must_use]
    pub fn as_str(self) -> &'static str {
        match self {
            Self::Anilist => "anilist",
            Self::Tmdb => "tmdb",
        }
    }
}

/// The candidate's format, as far as scoring and the review queue need it.
///
/// This folds AniList's seven formats and TMDB's two kinds into the
/// distinctions the score uses: a film, an episodic entry, or something that
/// is neither (music videos, unknown formats).
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Format {
    /// A film.
    Movie,
    /// A television series.
    Tv,
    /// A short television series.
    TvShort,
    /// An original video animation.
    Ova,
    /// An original net animation.
    Ona,
    /// A special or side story.
    Special,
    /// A music video.
    Music,
    /// A format the scorer cannot place.
    Other,
}

impl Format {
    /// The format of an AniList entry.
    #[must_use]
    pub fn from_anilist(format: MediaFormat) -> Self {
        match format {
            MediaFormat::Tv => Self::Tv,
            MediaFormat::TvShort => Self::TvShort,
            MediaFormat::Movie => Self::Movie,
            MediaFormat::Special => Self::Special,
            MediaFormat::Ova => Self::Ova,
            MediaFormat::Ona => Self::Ona,
            MediaFormat::Music => Self::Music,
            MediaFormat::Unrecognized => Self::Other,
        }
    }

    /// The format of a TMDB movie.
    #[must_use]
    pub fn movie() -> Self {
        Self::Movie
    }

    /// The format of a TMDB show.
    #[must_use]
    pub fn show() -> Self {
        Self::Tv
    }

    /// True for the formats a release of episodes is expected to match
    /// (`TV`, `TV_SHORT`, `ONA`, `OVA`, as PLAN section 5.3 lists them).
    #[must_use]
    pub fn episodic(self) -> bool {
        matches!(self, Self::Tv | Self::TvShort | Self::Ova | Self::Ona)
    }

    /// True for a film.
    #[must_use]
    pub fn film(self) -> bool {
        self == Self::Movie
    }
}

/// One provider entry the matcher may choose.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Candidate {
    /// Provider the entry lives in.
    pub provider: Provider,
    /// The provider's own id, canonical decimal text.
    pub provider_id: String,
    /// What the entry is in bakalibrary's vocabulary.
    pub kind: MediaKind,
    /// The entry's format.
    pub format: Format,
    /// Every title the entry has, in provider order: the primary titles first,
    /// then synonyms. Scoring normalises each one; the review queue shows them
    /// as they are.
    pub titles: Vec<String>,
    /// Episode count, when the provider's search answer carries one.
    pub episodes: Option<u32>,
    /// The entry's year (AniList `seasonYear`, TMDB release or first air date).
    pub year: Option<i32>,
    /// True while the provider says the entry is still releasing.
    pub airing: bool,
    /// Position in the sequel chain, from the season resolver; `None` until it
    /// has run or when the entry stands alone.
    pub season: Option<u32>,
}

impl Candidate {
    /// A candidate from an AniList search hit.
    ///
    /// The hit carries all three titles and the synonyms, so every one is kept
    /// for scoring; duplicates and blanks are dropped.
    #[must_use]
    pub fn anilist(hit: &SearchHit) -> Self {
        let mut titles = Vec::new();
        if let Some(title) = &hit.title {
            titles.extend(
                [&title.romaji, &title.english, &title.native]
                    .into_iter()
                    .flatten()
                    .map(String::as_str),
            );
        }
        titles.extend(hit.synonyms.iter().flatten().flatten().map(String::as_str));
        Self {
            provider: Provider::Anilist,
            provider_id: hit.id.to_string(),
            kind: MediaKind::Anime,
            format: hit.format.map_or(Format::Other, Format::from_anilist),
            titles: clean_titles(titles),
            episodes: hit
                .episodes
                .and_then(|episodes| u32::try_from(episodes).ok())
                .filter(|episodes| *episodes > 0),
            year: hit.season_year,
            airing: hit.status == Some(MediaStatus::Releasing),
            season: None,
        }
    }

    /// A candidate from a TMDB movie search hit.
    ///
    /// TMDB answers with the localised title plus the original one; both are
    /// scored, because a Russian release name may match either.
    #[must_use]
    pub fn tmdb_movie(movie: &MovieShort) -> Self {
        Self {
            provider: Provider::Tmdb,
            provider_id: movie.id.to_string(),
            kind: MediaKind::Movie,
            format: Format::movie(),
            titles: clean_titles([movie.name.as_str(), movie.original_name.as_str()]),
            episodes: None,
            year: movie.release_date.map(time::Date::year),
            airing: false,
            season: None,
        }
    }

    /// A candidate from a TMDB show search hit.
    ///
    /// A search hit has no episode count or airing state (those need the
    /// details call), and its date is the show's first air date, so scoring
    /// does not compare it with a release's season year.
    #[must_use]
    pub fn tmdb_show(show: &TvShort) -> Self {
        Self {
            provider: Provider::Tmdb,
            provider_id: show.id.to_string(),
            kind: MediaKind::Show,
            format: Format::show(),
            titles: clean_titles([show.name.as_str(), show.original_name.as_str()]),
            episodes: None,
            year: show.release_date.map(time::Date::year),
            airing: false,
            season: None,
        }
    }

    /// The same candidate with its sequel-chain position set.
    #[must_use]
    pub fn with_season(mut self, season: Option<u32>) -> Self {
        self.season = season;
        self
    }
}

/// Trim, drop blanks and de-duplicate titles while keeping provider order.
fn clean_titles<'a>(titles: impl IntoIterator<Item = &'a str>) -> Vec<String> {
    let mut cleaned: Vec<String> = Vec::new();
    for title in titles {
        let title = title.trim();
        if title.is_empty() || cleaned.iter().any(|seen| seen == title) {
            continue;
        }
        cleaned.push(title.to_owned());
    }
    cleaned
}
