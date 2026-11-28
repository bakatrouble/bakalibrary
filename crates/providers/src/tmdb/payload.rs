//! The TMDB payloads kept in `meta_record`.
//!
//! Each detail call stores one payload under `(provider = "tmdb", provider
//! id, kind)`, so a refresh decodes exactly what the pipeline needs without
//! another request. The field names follow TMDB's own response, and the dates
//! are calendar dates as TMDB writes them (`2013-04-01`).
//!
//! Artwork keeps the `*_path` value together with a full URL at the size
//! bakalibrary downloads: posters at `Poster::w185`, backdrops at
//! `Backdrop::original`, stills at `Still::w300`. A textless image is one
//! without `iso_639_1`; [`Images::poster`] and [`Images::backdrop`] prefer one,
//! because Jellyfin should not show a poster with foreign text (PLAN section
//! 5.6).

use serde::{Deserialize, Serialize};
use time::{Date, OffsetDateTime};

use crate::meta;

/// A payload the TMDB client keeps in `meta_record`.
///
/// Each one knows whether it is still airing, which decides the refresh
/// window (PLAN section 5.6).
pub trait CachedPayload: Serialize {
    /// When a record fetched at `now` should be fetched again.
    #[must_use]
    fn refresh_after(&self, now: OffsetDateTime) -> OffsetDateTime;
}

/// One image TMDB offers, at the size bakalibrary downloads.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Artwork {
    /// TMDB's `*_path` value, such as `/kqjL17yufvn9OVLyXYpvtyrFfak.jpg`.
    pub path: String,
    /// The full image URL, already at the size the field it sits in uses.
    pub url: String,
    /// `iso_639_1`; `None` for textless artwork.
    pub language: Option<String>,
    /// Pixel width. Zero when TMDB sent only a `poster_path` and no image list.
    pub width: u32,
    /// Pixel height. Zero in the same case as [`Artwork::width`].
    pub height: u32,
    /// TMDB's average vote for the image.
    pub vote_average: f64,
    /// How many people voted for the image.
    pub vote_count: u32,
}

/// The poster and backdrop lists of one entry.
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
pub struct Images {
    /// Posters, each at `Poster::w185`.
    pub posters: Vec<Artwork>,
    /// Backdrops, each at `Backdrop::original`.
    pub backdrops: Vec<Artwork>,
}

impl Images {
    /// The poster to use: a textless one when TMDB has one, otherwise the
    /// best-voted.
    #[must_use]
    pub fn poster(&self) -> Option<&Artwork> {
        best(&self.posters)
    }

    /// The backdrop to use, chosen the same way as [`Self::poster`].
    #[must_use]
    pub fn backdrop(&self) -> Option<&Artwork> {
        best(&self.backdrops)
    }

    /// True when the entry has neither a poster nor a backdrop.
    #[must_use]
    pub fn is_empty(&self) -> bool {
        self.posters.is_empty() && self.backdrops.is_empty()
    }
}

/// A textless image first, the best-voted one after that.
fn best(images: &[Artwork]) -> Option<&Artwork> {
    images
        .iter()
        .filter(|image| image.language.is_none())
        .max_by(|left, right| votes(left, right))
        .or_else(|| images.iter().max_by(|left, right| votes(left, right)))
}

/// Compare by vote count, then by average: a textless poster with a handful
/// of votes still beats one without.
fn votes(left: &Artwork, right: &Artwork) -> std::cmp::Ordering {
    left.vote_count
        .cmp(&right.vote_count)
        .then(left.vote_average.total_cmp(&right.vote_average))
}

/// A `tmdb-movie` record.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct MoviePayload {
    /// TMDB movie id.
    pub id: u64,
    /// The localised title (`title`).
    pub title: String,
    /// The original title (`original_title`).
    pub original_title: String,
    /// Plot summary in the requested language.
    pub overview: String,
    /// One-line tagline.
    pub tagline: String,
    /// `release_date`.
    pub release_date: Option<Date>,
    /// TMDB's `status`, such as `Released` or `Post Production`.
    pub status: String,
    /// Runtime in minutes.
    pub runtime: Option<u32>,
    /// `original_language` as a 639-1 or 639-3 code.
    pub original_language: Option<String>,
    /// Average vote.
    pub vote_average: f64,
    /// Number of votes.
    pub vote_count: u32,
    /// Genre names in the requested language.
    pub genres: Vec<String>,
    /// IMDb id, when TMDB has one.
    pub imdb_id: Option<String>,
    /// Official site.
    pub website: String,
    /// Poster and backdrop lists.
    pub images: Images,
}

impl MoviePayload {
    /// A movie is airing until its release date has passed.
    fn is_airing(&self, today: Date) -> bool {
        !aired(self.release_date, today)
    }
}

impl CachedPayload for MoviePayload {
    fn refresh_after(&self, now: OffsetDateTime) -> OffsetDateTime {
        meta::refresh_after(self.is_airing(now.date()), now)
    }
}

/// One season inside a show's details.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct SeasonSummary {
    /// `season_number`.
    pub season_number: u32,
    /// Localised season name.
    pub name: String,
    /// How many episodes TMDB lists.
    pub episode_count: u32,
    /// Season plot summary.
    pub overview: String,
    /// `air_date`.
    pub air_date: Option<Date>,
    /// Season poster at `Poster::w185`.
    pub poster: Option<Artwork>,
}

/// A `tmdb-tv` record's show details.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct ShowPayload {
    /// TMDB tv id.
    pub id: u64,
    /// The localised name (`name`).
    pub name: String,
    /// The original name (`original_name`).
    pub original_name: String,
    /// Plot summary in the requested language.
    pub overview: String,
    /// One-line tagline.
    pub tagline: String,
    /// `first_air_date`.
    pub first_air_date: Option<Date>,
    /// `last_air_date`.
    pub last_air_date: Option<Date>,
    /// TMDB's `status`, such as `Ended` or `Returning Series`.
    pub status: String,
    /// Whether TMDB says more episodes are coming.
    pub in_production: bool,
    /// Number of seasons.
    pub number_of_seasons: u32,
    /// Number of episodes.
    pub number_of_episodes: u32,
    /// `original_language` as a 639-1 or 639-3 code.
    pub original_language: Option<String>,
    /// Average vote.
    pub vote_average: f64,
    /// Number of votes.
    pub vote_count: u32,
    /// Genre names in the requested language.
    pub genres: Vec<String>,
    /// IMDb id from `external_ids`.
    pub imdb_id: Option<String>,
    /// TVDB id from `external_ids`.
    pub tvdb_id: Option<u64>,
    /// Official site.
    pub website: String,
    /// Every season TMDB lists, in its order.
    pub seasons: Vec<SeasonSummary>,
    /// Poster and backdrop lists.
    pub images: Images,
}

impl ShowPayload {
    /// A show is airing while TMDB still says it is in production, or until
    /// the last air date has passed.
    fn is_airing(&self, today: Date) -> bool {
        self.in_production || !aired(self.last_air_date, today)
    }
}

impl CachedPayload for ShowPayload {
    fn refresh_after(&self, now: OffsetDateTime) -> OffsetDateTime {
        meta::refresh_after(self.is_airing(now.date()), now)
    }
}

/// One episode in a season's episode list or an episode's own details.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct EpisodePayload {
    /// TMDB episode id.
    pub id: u64,
    /// Localised episode title.
    pub name: String,
    /// Plot summary.
    pub overview: String,
    /// `episode_number`.
    pub episode_number: u32,
    /// `season_number`.
    pub season_number: u32,
    /// Runtime in minutes.
    pub runtime: Option<u32>,
    /// Still at `Still::w300`.
    pub still: Option<Artwork>,
    /// `air_date`.
    pub air_date: Option<Date>,
    /// Average vote.
    pub vote_average: f64,
    /// Number of votes.
    pub vote_count: u32,
}

impl EpisodePayload {
    /// An episode is airing until its air date has passed.
    fn is_airing(&self, today: Date) -> bool {
        !aired(self.air_date, today)
    }
}

impl CachedPayload for EpisodePayload {
    fn refresh_after(&self, now: OffsetDateTime) -> OffsetDateTime {
        meta::refresh_after(self.is_airing(now.date()), now)
    }
}

/// A season's details with its episodes.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct SeasonPayload {
    /// TMDB season id.
    pub id: u64,
    /// `season_number`.
    pub season_number: u32,
    /// Localised season name.
    pub name: String,
    /// Season plot summary.
    pub overview: String,
    /// `air_date`.
    pub air_date: Option<Date>,
    /// Season posters, each at `Poster::w185`.
    pub images: Images,
    /// The episodes TMDB lists for the season.
    pub episodes: Vec<EpisodePayload>,
}

impl SeasonPayload {
    /// A season is airing while any episode has no air date or one in the
    /// future; an empty season counts as airing until its own air date passes,
    /// because TMDB fills it in.
    fn is_airing(&self, today: Date) -> bool {
        if self.episodes.is_empty() {
            return !aired(self.air_date, today);
        }
        self.episodes
            .iter()
            .any(|episode| !aired(episode.air_date, today))
    }
}

impl CachedPayload for SeasonPayload {
    fn refresh_after(&self, now: OffsetDateTime) -> OffsetDateTime {
        meta::refresh_after(self.is_airing(now.date()), now)
    }
}

/// Whether a date is known and not in the future.
fn aired(date: Option<Date>, today: Date) -> bool {
    date.is_some_and(|date| date <= today)
}
