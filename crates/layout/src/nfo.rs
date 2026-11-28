//! The NFO documents Jellyfin reads in an NFO-only library.
//!
//! PLAN section 5.6 and decision 4: bakalibrary writes every field, so no
//! remote fetcher and no NFO saver is enabled. The documents carry
//!
//! * `<title>`, `<originaltitle>` (the alternative title) and `<sorttitle>`;
//! * plot, genres, tags, studios, year, `<premiered>`, status and rating;
//! * one `<uniqueid type="...">` per known tracker id, with the AniList type
//!   spelled `AniList` because Jellyfin stores the string verbatim;
//! * for an episode, title, plot, `<aired>`, season, episode and thumbnail.
//!
//! `<lockdata>` is never written: an item that reads a locked NFO freezes and
//! would stop seeing our rewrites. `<premiered>` and `<aired>` are always
//! written when a date is known, because Jellyfin otherwise falls back to the
//! video file's mtime.

use quick_xml::se::Serializer;
use serde::Serialize;
use time::Date;

use crate::LayoutError;
use crate::titles::Titles;

/// The metadata shared by a film and a show NFO.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Info {
    /// Display, alternative and extra titles.
    pub titles: Titles,
    /// Plot summary, plain text.
    pub plot: Option<String>,
    /// Genre names.
    pub genres: Vec<String>,
    /// Extra tags, such as an anime's third title.
    pub tags: Vec<String>,
    /// Studios.
    pub studios: Vec<String>,
    /// Release or first-air year.
    pub year: Option<i32>,
    /// Release or first-air date.
    pub premiered: Option<Date>,
    /// Provider status text.
    pub status: Option<String>,
    /// Rating on Jellyfin's 0-10 scale.
    pub rating: Option<f64>,
}

/// The tracker ids written as `<uniqueid>` elements.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct UniqueIds {
    /// TMDB movie or show id.
    pub tmdb: Option<i64>,
    /// TheTVDB series id.
    pub tvdb: Option<i64>,
    /// IMDb id, with its `tt` prefix.
    pub imdb: Option<String>,
    /// AniDB anime id.
    pub anidb: Option<i64>,
    /// MyAnimeList anime id.
    pub mal: Option<i64>,
    /// AniList entry id; the type keeps its exact `AniList` spelling.
    pub anilist: Option<i64>,
}

impl UniqueIds {
    /// Every id that is known, in a stable order.
    #[must_use]
    pub fn entries(&self) -> Vec<UniqueId> {
        let mut entries = Vec::new();
        let mut push = |kind: &'static str, value: Option<String>| {
            if let Some(value) = value {
                entries.push(UniqueId { kind, value });
            }
        };
        push("tmdb", self.tmdb.map(|id| id.to_string()));
        push("tvdb", self.tvdb.map(|id| id.to_string()));
        push("imdb", self.imdb.clone());
        push("AniDB", self.anidb.map(|id| id.to_string()));
        push("MAL", self.mal.map(|id| id.to_string()));
        push("AniList", self.anilist.map(|id| id.to_string()));
        entries
    }
}

/// One season's NFO.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct SeasonInfo {
    /// `season_number`.
    pub number: u32,
    /// Season name, when TMDB has one.
    pub name: Option<String>,
    /// Season plot.
    pub plot: Option<String>,
    /// Season air date.
    pub premiered: Option<Date>,
}

/// One episode's NFO.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct EpisodeInfo {
    /// Episode title.
    pub title: Option<String>,
    /// Episode plot.
    pub plot: Option<String>,
    /// Original air date.
    pub aired: Option<Date>,
    /// Season number.
    pub season: u32,
    /// Episode number.
    pub episode: u32,
    /// The local `<video stem>-thumb.jpg`, when one is downloaded.
    pub thumb: Option<String>,
}

/// A film's `movie.nfo`.
///
/// # Errors
///
/// The document cannot be serialised (a value quick-xml rejects).
pub fn movie(info: &Info, ids: &UniqueIds) -> Result<String, LayoutError> {
    finish("movie", &ItemDoc::new(info, ids))
}

/// A show's `tvshow.nfo`.
///
/// # Errors
///
/// The document cannot be serialised.
pub fn show(info: &Info, ids: &UniqueIds) -> Result<String, LayoutError> {
    finish("tvshow", &ItemDoc::new(info, ids))
}

/// A season folder's `season.nfo`.
///
/// # Errors
///
/// The document cannot be serialised.
pub fn season(info: &SeasonInfo) -> Result<String, LayoutError> {
    finish(
        "season",
        &SeasonDoc {
            seasonnumber: info.number,
            title: info.name.as_deref(),
            plot: info.plot.as_deref(),
            premiered: info.premiered.map(format_date),
        },
    )
}

/// An episode's `<video stem>.nfo`.
///
/// # Errors
///
/// The document cannot be serialised.
pub fn episode(info: &EpisodeInfo) -> Result<String, LayoutError> {
    finish(
        "episodedetails",
        &EpisodeDoc {
            title: info.title.as_deref(),
            plot: info.plot.as_deref(),
            aired: info.aired.map(format_date),
            season: info.season,
            episode: info.episode,
            thumb: info.thumb.as_deref(),
        },
    )
}

fn finish<T: Serialize>(root: &str, value: &T) -> Result<String, LayoutError> {
    let mut xml = String::from("<?xml version=\"1.0\" encoding=\"utf-8\"?>\n");
    let mut serialiser = Serializer::with_root(&mut xml, Some(root)).map_err(LayoutError::Xml)?;
    serialiser.indent(' ', 2);
    value.serialize(serialiser).map_err(LayoutError::Xml)?;
    xml.push('\n');
    Ok(xml)
}

fn format_date(date: Date) -> String {
    date.to_string()
}

fn non_empty(values: &[String]) -> Vec<&str> {
    values
        .iter()
        .map(String::as_str)
        .map(str::trim)
        .filter(|value| !value.is_empty())
        .collect()
}

/// A film or show NFO; the root tag decides which.
#[derive(Serialize)]
struct ItemDoc<'a> {
    #[serde(rename = "title")]
    title: &'a str,
    #[serde(rename = "originaltitle", skip_serializing_if = "Option::is_none")]
    original: Option<&'a str>,
    #[serde(rename = "sorttitle")]
    sort_title: String,
    #[serde(skip_serializing_if = "Option::is_none")]
    plot: Option<&'a str>,
    #[serde(rename = "genre", skip_serializing_if = "Vec::is_empty")]
    genres: Vec<&'a str>,
    #[serde(rename = "tag", skip_serializing_if = "Vec::is_empty")]
    tags: Vec<&'a str>,
    #[serde(rename = "studio", skip_serializing_if = "Vec::is_empty")]
    studios: Vec<&'a str>,
    #[serde(skip_serializing_if = "Option::is_none")]
    year: Option<i32>,
    #[serde(skip_serializing_if = "Option::is_none")]
    premiered: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    status: Option<&'a str>,
    #[serde(skip_serializing_if = "Option::is_none")]
    rating: Option<String>,
    #[serde(rename = "uniqueid", skip_serializing_if = "Vec::is_empty")]
    uniqueids: Vec<UniqueId>,
}

impl<'a> ItemDoc<'a> {
    fn new(info: &'a Info, ids: &UniqueIds) -> Self {
        Self {
            title: &info.titles.title,
            original: info
                .titles
                .original
                .as_deref()
                .map(str::trim)
                .filter(|original| !original.is_empty() && *original != info.titles.title.trim()),
            sort_title: info.titles.sort(),
            plot: info
                .plot
                .as_deref()
                .map(str::trim)
                .filter(|p| !p.is_empty()),
            genres: non_empty(&info.genres),
            tags: unique(&info.titles.tags, &info.tags),
            studios: non_empty(&info.studios),
            year: info.year,
            premiered: info.premiered.map(format_date),
            status: info.status.as_deref(),
            rating: info
                .rating
                .filter(|rating| rating.is_finite())
                .map(|rating| format!("{rating:.1}")),
            uniqueids: ids.entries(),
        }
    }
}

/// Flatten the title tags and the metadata tags, dropping blanks and repeats.
fn unique<'a>(first: &'a [String], second: &'a [String]) -> Vec<&'a str> {
    let mut tags: Vec<&str> = Vec::new();
    for value in first.iter().chain(second.iter()) {
        let value = value.trim();
        if value.is_empty() || tags.iter().any(|tag| tag.eq_ignore_ascii_case(value)) {
            continue;
        }
        tags.push(value);
    }
    tags
}

/// One `<uniqueid type="...">value</uniqueid>`.
#[derive(Serialize)]
pub struct UniqueId {
    #[serde(rename = "@type")]
    kind: &'static str,
    #[serde(rename = "$text")]
    value: String,
}

#[derive(Serialize)]
struct SeasonDoc<'a> {
    seasonnumber: u32,
    #[serde(skip_serializing_if = "Option::is_none")]
    title: Option<&'a str>,
    #[serde(skip_serializing_if = "Option::is_none")]
    plot: Option<&'a str>,
    #[serde(skip_serializing_if = "Option::is_none")]
    premiered: Option<String>,
}

#[derive(Serialize)]
struct EpisodeDoc<'a> {
    #[serde(skip_serializing_if = "Option::is_none")]
    title: Option<&'a str>,
    #[serde(skip_serializing_if = "Option::is_none")]
    plot: Option<&'a str>,
    #[serde(skip_serializing_if = "Option::is_none")]
    aired: Option<String>,
    season: u32,
    episode: u32,
    #[serde(skip_serializing_if = "Option::is_none")]
    thumb: Option<&'a str>,
}
