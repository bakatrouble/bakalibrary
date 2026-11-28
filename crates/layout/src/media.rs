//! Provider payloads as the layout's plain metadata.
//!
//! The layout does not call a provider and does not know cynic or `tmdb-rs`:
//! it turns a decoded payload into an [`Info`] (the NFO fields), a
//! [`UniqueIds`] set and an [`Artwork`] set. The title choices are applied
//! here, so every document is built from the same selected titles.
//!
//! Provider status texts are kept for TMDB; AniList's enum is spelled out.

use bakalibrary_providers::anilist::{FuzzyDate, Media, MediaFormat, MediaStatus};
use bakalibrary_providers::crosswalk::CrosswalkEntry;
use bakalibrary_providers::tmdb::{MoviePayload, ShowPayload};
use time::{Date, Month};

use crate::artwork;
use crate::nfo::{Info, UniqueIds};
use crate::text;
use crate::titles::{Naming, Titles};

/// An AniList entry as NFO metadata.
#[must_use]
pub fn anime_info(media: &Media, naming: Naming) -> Info {
    let titles = anime_titles(media, naming);
    let year = media
        .season_year
        .or_else(|| media.start_date.as_ref().and_then(|date| date.year));
    Info {
        titles,
        plot: media.description.as_deref().map(text::plain),
        genres: strings(media.genres.as_deref()),
        tags: Vec::new(),
        studios: media
            .studios
            .as_ref()
            .and_then(|studios| studios.nodes.as_ref())
            .into_iter()
            .flatten()
            .flatten()
            .map(|studio| studio.name.trim().to_owned())
            .filter(|name| !name.is_empty())
            .collect(),
        year,
        premiered: premiered(media.start_date.as_ref(), year),
        status: media.status.and_then(anilist_status).map(str::to_owned),
        rating: media
            .average_score
            .filter(|score| *score > 0)
            .map(|score| f64::from(score) / 10.0),
    }
}

/// The three AniList titles with the configured choice applied.
#[must_use]
pub fn anime_titles(media: &Media, naming: Naming) -> Titles {
    let title = media.title.as_ref();
    Titles::anime(
        naming,
        title
            .and_then(|title| title.romaji.as_deref())
            .unwrap_or(""),
        title
            .and_then(|title| title.english.as_deref())
            .unwrap_or(""),
        title
            .and_then(|title| title.native.as_deref())
            .unwrap_or(""),
    )
}

/// The tracker ids of an AniList entry, with the crosswalk's other ids.
#[must_use]
pub fn anime_ids(media: &Media, crosswalk: Option<&CrosswalkEntry>) -> UniqueIds {
    // A film's crosswalk may name a TMDB movie; an episodic entry names a
    // show. The movie id wins when the entry is a film.
    let tmdb = crosswalk.and_then(|entry| {
        if media.format == Some(MediaFormat::Movie) {
            entry.tmdb_movies.first().copied().or(entry.tmdb_tv)
        } else {
            entry.tmdb_tv.or(entry.tmdb_movies.first().copied())
        }
    });
    UniqueIds {
        tmdb: tmdb.and_then(|id| i64::try_from(id).ok()),
        tvdb: crosswalk
            .and_then(|entry| entry.tvdb_id)
            .and_then(|id| i64::try_from(id).ok()),
        imdb: crosswalk.and_then(|entry| entry.imdb_ids.first()).cloned(),
        anidb: crosswalk
            .and_then(|entry| entry.anidb_id)
            .and_then(|id| i64::try_from(id).ok()),
        mal: media
            .id_mal
            .or_else(|| {
                crosswalk
                    .and_then(|entry| entry.mal_id)
                    .and_then(|id| i32::try_from(id).ok())
            })
            .map(i64::from),
        anilist: Some(i64::from(media.id)),
    }
}

/// A TMDB film as NFO metadata.
#[must_use]
pub fn movie_info(payload: &MoviePayload, naming: Naming) -> Info {
    let year = payload.release_date.map(time::Date::year);
    Info {
        titles: Titles::tmdb(naming, &payload.title, &payload.original_title),
        plot: Some(payload.overview.clone()).filter(|plot| !plot.trim().is_empty()),
        genres: payload.genres.clone(),
        tags: Vec::new(),
        studios: Vec::new(),
        year,
        premiered: payload.release_date.or_else(|| january(year)),
        status: Some(payload.status.clone()).filter(|status| !status.trim().is_empty()),
        rating: rating(payload.vote_average, payload.vote_count),
    }
}

/// The ids of a TMDB film.
#[must_use]
pub fn movie_ids(payload: &MoviePayload) -> UniqueIds {
    UniqueIds {
        tmdb: i64::try_from(payload.id).ok(),
        imdb: payload.imdb_id.clone(),
        ..UniqueIds::default()
    }
}

/// A TMDB show as NFO metadata.
#[must_use]
pub fn show_info(payload: &ShowPayload, naming: Naming) -> Info {
    let year = payload.first_air_date.map(time::Date::year);
    Info {
        titles: Titles::tmdb(naming, &payload.name, &payload.original_name),
        plot: Some(payload.overview.clone()).filter(|plot| !plot.trim().is_empty()),
        genres: payload.genres.clone(),
        tags: Vec::new(),
        studios: Vec::new(),
        year,
        premiered: payload.first_air_date.or_else(|| january(year)),
        status: Some(payload.status.clone()).filter(|status| !status.trim().is_empty()),
        rating: rating(payload.vote_average, payload.vote_count),
    }
}

/// The ids of a TMDB show.
#[must_use]
pub fn show_ids(payload: &ShowPayload) -> UniqueIds {
    UniqueIds {
        tmdb: i64::try_from(payload.id).ok(),
        tvdb: payload.tvdb_id.and_then(|id| i64::try_from(id).ok()),
        imdb: payload.imdb_id.clone(),
        ..UniqueIds::default()
    }
}

/// The artwork of a TMDB film, with an AniList anime's images taking priority.
#[must_use]
pub fn anime_movie_artwork(media: &Media, tmdb: Option<&MoviePayload>) -> artwork::Artwork {
    let tmdb = tmdb.map(artwork::movie);
    artwork::anime(media).fill_from(tmdb.unwrap_or_default())
}

/// The artwork of a grouped anime show: AniList poster and banner, TMDB
/// backdrop and poster as fallbacks.
#[must_use]
pub fn grouped_anime_artwork(media: &Media, show: &ShowPayload) -> artwork::Artwork {
    artwork::anime(media).fill_from(artwork::show(show))
}

/// An AniList fuzzy date as a full day, when all three parts are known.
#[must_use]
pub fn date(value: Option<&FuzzyDate>) -> Option<Date> {
    let value = value?;
    Date::from_calendar_date(
        value.year?,
        month(value.month?)?,
        u8::try_from(value.day?).ok()?,
    )
    .ok()
}

fn premiered(value: Option<&FuzzyDate>, year: Option<i32>) -> Option<Date> {
    date(value).or_else(|| january(year))
}

fn january(year: Option<i32>) -> Option<Date> {
    Date::from_calendar_date(year?, Month::January, 1).ok()
}

fn month(value: i32) -> Option<Month> {
    Some(match value {
        1 => Month::January,
        2 => Month::February,
        3 => Month::March,
        4 => Month::April,
        5 => Month::May,
        6 => Month::June,
        7 => Month::July,
        8 => Month::August,
        9 => Month::September,
        10 => Month::October,
        11 => Month::November,
        12 => Month::December,
        _ => return None,
    })
}

fn strings(values: Option<&[Option<String>]>) -> Vec<String> {
    values
        .into_iter()
        .flatten()
        .flatten()
        .map(|value| value.trim().to_owned())
        .filter(|value| !value.is_empty())
        .collect()
}

/// A TMDB rating, only when someone voted.
fn rating(value: f64, votes: u32) -> Option<f64> {
    (votes > 0 && value.is_finite() && value > 0.0).then_some(value)
}

/// AniList's status as the NFO's series status text.
fn anilist_status(status: MediaStatus) -> Option<&'static str> {
    match status {
        MediaStatus::Finished => Some("Finished"),
        MediaStatus::Releasing => Some("Releasing"),
        MediaStatus::NotYetReleased => Some("Not Yet Released"),
        MediaStatus::Cancelled => Some("Cancelled"),
        MediaStatus::Hiatus => Some("Hiatus"),
        MediaStatus::Unrecognized => None,
    }
}
