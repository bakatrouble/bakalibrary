//! Where one episode sits in a show.

use std::fmt;
use std::str::FromStr;

use serde::{Deserialize, Serialize};

/// A season and an episode number.
///
/// [`Display`] renders the `s01e02` text form that inspect uses and that
/// `file.episode_key` stores; [`FromStr`] reads the same form back, which is
/// what an override's TOML file carries. The derived (de)serialization is
/// separate and splits the key into its `season` and `episode` fields
/// instead, for the JSON payload and the API.
///
/// Season 0 is Jellyfin's specials season; the episode mapping numbers the
/// specials of a release in order. Episode numbers are whole numbers here:
/// parsed half numbers and episode 0 are specials and get a fresh number.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, PartialOrd, Ord, Serialize, Deserialize)]
pub struct EpisodeKey {
    /// The season, 0 for specials.
    pub season: u32,
    /// The episode inside the season, from 1.
    pub episode: u32,
}

impl EpisodeKey {
    /// A key from its parts.
    #[must_use]
    pub const fn new(season: u32, episode: u32) -> Self {
        Self { season, episode }
    }

    /// A key in the specials season.
    #[must_use]
    pub const fn special(episode: u32) -> Self {
        Self::new(0, episode)
    }

    /// True for the specials season.
    #[must_use]
    pub const fn is_special(&self) -> bool {
        self.season == 0
    }
}

impl fmt::Display for EpisodeKey {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(formatter, "s{:02}e{:02}", self.season, self.episode)
    }
}

impl FromStr for EpisodeKey {
    type Err = InvalidEpisodeKey;

    fn from_str(value: &str) -> Result<Self, Self::Err> {
        let rest = value.strip_prefix('s').ok_or_else(|| invalid(value))?;
        let (season, episode) = rest.split_once('e').ok_or_else(|| invalid(value))?;
        let season: u32 = season.parse().map_err(|_| invalid(value))?;
        let episode: u32 = episode.parse().map_err(|_| invalid(value))?;
        Ok(Self::new(season, episode))
    }
}

/// A text form that is not `s<season>e<episode>` with decimal numbers.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct InvalidEpisodeKey {
    /// The rejected text.
    pub text: String,
}

fn invalid(text: &str) -> InvalidEpisodeKey {
    InvalidEpisodeKey {
        text: text.to_owned(),
    }
}

impl fmt::Display for InvalidEpisodeKey {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(
            formatter,
            "{:?} is not an episode key (want s01e02)",
            self.text
        )
    }
}

impl std::error::Error for InvalidEpisodeKey {}
