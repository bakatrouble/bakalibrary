//! Output naming choices.

use bakalibrary_matcher::duplicates::Ranking;
use serde::{Deserialize, Serialize};

use super::ConfigError;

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

impl NamingConfig {
    /// The duplicate ranking the matcher uses.
    ///
    /// The matcher crate takes a plain best-first list so it does not depend
    /// on the binary's config; this is the one place
    /// `naming.release_rank` becomes a [`Ranking`].
    #[must_use]
    pub fn ranking(&self) -> Ranking {
        Ranking::new(self.release_rank.clone())
    }

    /// Check the duplicate ranking: at least one source, no blank entry, and
    /// no two spellings of the same source.
    ///
    /// # Errors
    ///
    /// [`ConfigError::Invalid`] naming `naming.release_rank`.
    pub fn validate(&self) -> Result<(), ConfigError> {
        if self.release_rank.is_empty() {
            return Err(ConfigError::Invalid {
                key: "naming.release_rank",
                reason: "must list at least one source".to_owned(),
            });
        }
        let mut seen: Vec<String> = Vec::new();
        for source in &self.release_rank {
            let canonical = bakalibrary_matcher::duplicates::canonical_source(source);
            if canonical.is_empty() {
                return Err(ConfigError::Invalid {
                    key: "naming.release_rank",
                    reason: format!("{source:?} is not a source name"),
                });
            }
            if seen.contains(&canonical) {
                return Err(ConfigError::Invalid {
                    key: "naming.release_rank",
                    reason: format!("{source:?} repeats an earlier entry"),
                });
            }
            seen.push(canonical);
        }
        Ok(())
    }
}
