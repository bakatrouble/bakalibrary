//! Output naming choices.

use serde::{Deserialize, Serialize};

/// Title used as the display name of an anime entry.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Deserialize, Serialize)]
#[serde(rename_all = "lowercase")]
pub enum AnimeTitle {
    /// AniList `title.romaji`.
    Romaji,
    /// AniList `title.english`.
    English,
    /// AniList `title.native`.
    Native,
}

/// Title written to an anime entry's `<originaltitle>`.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Deserialize, Serialize)]
#[serde(rename_all = "lowercase")]
pub enum AnimeAltTitle {
    /// AniList `title.english`.
    English,
    /// AniList `title.native`.
    Native,
}

/// Title used for TMDB movies and shows.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Deserialize, Serialize)]
#[serde(rename_all = "lowercase")]
pub enum TmdbTitle {
    /// TMDB `original_title` / `original_name`.
    Original,
    /// The `en-US` title.
    English,
}

/// Naming settings; see PLAN section 5.6.
#[derive(Debug, Clone, Deserialize, Serialize)]
#[serde(default)]
pub struct NamingConfig {
    /// Anime display title.
    pub anime_title: AnimeTitle,
    /// Anime `<originaltitle>`.
    pub anime_alt_title: AnimeAltTitle,
    /// TMDB display title; the other title becomes `<originaltitle>`.
    pub tmdb_title: TmdbTitle,
    /// Language for plots, episode titles and taglines.
    pub metadata_language: String,
    /// Release sources, best first, for duplicate picking.
    pub release_rank: Vec<String>,
    /// Subtitle languages in default-flag preference order.
    pub default_sub_langs: Vec<String>,
}

impl Default for NamingConfig {
    fn default() -> Self {
        Self {
            anime_title: AnimeTitle::Romaji,
            anime_alt_title: AnimeAltTitle::English,
            tmdb_title: TmdbTitle::Original,
            metadata_language: "en-US".to_owned(),
            release_rank: ["bdrip", "web-dl", "webrip", "hdtv", "dvdrip"]
                .map(str::to_owned)
                .to_vec(),
            default_sub_langs: ["rus", "eng"].map(str::to_owned).to_vec(),
        }
    }
}
