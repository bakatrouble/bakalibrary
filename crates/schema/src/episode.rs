//! Where one episode sits in a show.

use std::fmt;

use serde::{Deserialize, Serialize};

/// A season and an episode number.
///
/// [`Display`] renders the `s01e02` text form that inspect uses and that
/// `file.episode_key` is meant to store; the derived (de)serialization is
/// separate and splits the key into its `season` and `episode` fields
/// instead, for the API.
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
