//! Library folders, item folders, season folders and file stems.
//!
//! PLAN section 5.6 fixes the tree: four Jellyfin libraries, an item folder
//! named `<title> (<year>) [<provider>id-<id>]`, `Season 02` folders inside a
//! show, and media files named after the show or film. The provider tag picks
//! the entry Jellyfin can resolve on its own: `[tmdbid-N]` for a TMDB item and
//! a crosswalk-grouped anime show, `[anilistid-N]` for an AniList entry that
//! has no TMDB show.
//!
//! Every component goes through [`sanitize`]: a name may not carry `/`, may
//! not be all dots, and may not end in a dot or a space on a portable
//! filesystem. Titles keep their spaces, punctuation and non-Latin script.

use bakalibrary_schema::EpisodeKey;
use sanitize_filename::{Options, sanitize_with_options};

/// One Jellyfin library under the output root.
///
/// The anime libraries are separate from the TMDB ones (PLAN decisions 2 and
/// 6). `Anime` is the show-shaped anime library even though the folder does
/// not say "Shows"; Jellyfin does not care about the folder name.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum Library {
    /// Anime series and specials, grouped through the crosswalk.
    Anime,
    /// Animated films, a Jellyfin movie library.
    AnimeMovies,
    /// Live-action films.
    Movies,
    /// Live-action and western animated shows.
    Shows,
}

impl Library {
    /// The folder name under the output root.
    #[must_use]
    pub const fn folder(self) -> &'static str {
        match self {
            Self::Anime => "Anime (bakalibrary)",
            Self::AnimeMovies => "Anime Movies",
            Self::Movies => "Movies",
            Self::Shows => "Shows",
        }
    }
}

/// The provider tag in an item folder name.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum FolderTag {
    /// A TMDB tv or movie id: `[tmdbid-N]`.
    Tmdb(i64),
    /// An AniList id: `[anilistid-N]`.
    AniList(i64),
}

impl FolderTag {
    /// The bracketed tag text.
    #[must_use]
    pub fn text(self) -> String {
        match self {
            Self::Tmdb(id) => format!("[tmdbid-{id}]"),
            Self::AniList(id) => format!("[anilistid-{id}]"),
        }
    }
}

/// `Title (Year) [tag]`, the item folder inside a library.
#[must_use]
pub fn item_folder(title: &str, year: Option<i32>, tag: FolderTag) -> String {
    format!("{} {}", titled(title, year), tag.text())
}

/// `Title (Year)`, or just the title when the year is unknown.
#[must_use]
pub fn titled(title: &str, year: Option<i32>) -> String {
    let title = sanitize(title);
    match year {
        Some(year) => format!("{title} ({year})"),
        None => title,
    }
}

/// `Season 02`, including Jellyfin's `Season 00` for specials.
#[must_use]
pub fn season_folder(season: u32) -> String {
    format!("Season {season:02}")
}

/// The library stem of one episode: `Show S02E01`.
#[must_use]
pub fn episode_stem(show_title: &str, key: EpisodeKey) -> String {
    format!(
        "{} S{:02}E{:02}",
        sanitize(show_title),
        key.season,
        key.episode
    )
}

/// The library stem of a film file: `Title (1990)`.
#[must_use]
pub fn movie_stem(title: &str, year: Option<i32>) -> String {
    titled(title, year)
}

/// A name that is safe to use as one path component on any Jellyfin host.
///
/// Illegal characters become spaces and runs of spaces collapse, so
/// `Kaguya-sama: Love Is War` becomes `Kaguya-sama Love Is War`.
#[must_use]
pub fn sanitize(name: &str) -> String {
    let options = Options {
        windows: true,
        truncate: true,
        replacement: " ",
    };
    let cleaned = sanitize_with_options(name.trim(), options);
    let collapsed = cleaned.split_whitespace().collect::<Vec<_>>().join(" ");
    if collapsed.is_empty() {
        "Unknown".to_owned()
    } else {
        collapsed
    }
}

/// Join a folder and a file without touching either.
#[must_use]
pub fn join(folder: &str, name: &str) -> String {
    format!("{}/{name}", folder.trim_end_matches('/'))
}

/// The file name of an extra: its own stem, kept readable.
#[must_use]
pub fn extra_name(stem: &str, extension: &str) -> String {
    format!("{}.{}", sanitize(stem), extension.to_ascii_lowercase())
}
